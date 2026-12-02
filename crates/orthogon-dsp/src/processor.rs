//! The complete processor: the linear-phase engine, parameter smoothing, gains, source/monitor
//! selection, output gain, and structural changes with crossfades. Real-time safe: after
//! [`Processor::new`] nothing allocates, locks or plans an FFT.
//!
//! Structural changes (new kernel set, source, monitor) are applied as *fades*:
//! * equal latency → a 20 ms equal-gain crossfade between the old and the new configuration;
//! * different latency → fade out over 20 ms, swap and report the new latency, fade in over
//!   20 ms.
//!
//! The engine's delay lines and frequency-domain history are shared by its kernel sets, so a new
//! design produces valid output immediately.
//!
//! Retired kernel sets are parked in a small fixed-capacity list; the host wrapper collects them
//! with [`Processor::take_retired`] and drops them off the audio thread.

use crate::fir::{FirEngine, FirEngineConfig, FirKernelSet, Gains};
use crate::law;
use crate::params::{AutoParams, Monitor, SMOOTHING_SECONDS, Source};
use crate::readout::ReadOuts;
use crate::simd::Kernels;
use crate::smoothing::LinearSmoother;

/// Static configuration of a processor instance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProcessorConfig {
    /// Sample rate in Hz.
    pub sample_rate: f64,
    /// Convolution block length `B`.
    pub block_size: usize,
    /// Longest FIR kernel that may be installed (see [`crate::max_fir_length`]).
    pub max_kernel_len: usize,
    /// SIMD kernels to use.
    pub simd: Kernels,
}

impl ProcessorConfig {
    /// Configuration for `sample_rate` with the default block size, the longest kernel allowed
    /// by the parameter ranges, and the preferred SIMD kernels.
    pub fn new(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            block_size: crate::params::DEFAULT_BLOCK_SIZE,
            max_kernel_len: crate::max_fir_length(sample_rate),
            simd: Kernels::detect(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Voice {
    slot: usize,
    source: Source,
    monitor: Monitor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fade {
    None,
    Cross { to: Voice, pos: usize },
    Out { to: Voice, pos: usize },
    In { pos: usize },
}

const RETIRED_CAP: usize = 4;

/// The processor. See the module documentation.
#[derive(Debug)]
pub struct Processor {
    fs: f64,
    fir: FirEngine,
    fade_len: usize,
    active: Voice,
    fade: Fade,
    pending_design: Option<Box<FirKernelSet>>,
    pending_source: Option<Source>,
    pending_monitor: Option<Monitor>,
    retired: [Option<Box<FirKernelSet>>; RETIRED_CAP],
    params: AutoParams,
    theta: LinearSmoother,
    lambda: LinearSmoother,
    phi: LinearSmoother,
    sigma: LinearSmoother,
    kappa: LinearSmoother,
    out_db: LinearSmoother,
    buf: Buffers,
}

/// Per-chunk scratch buffers, sized once for one block.
#[derive(Debug)]
struct Buffers {
    theta: Vec<f64>,
    lambda: Vec<f64>,
    phi: Vec<f64>,
    sigma: Vec<f64>,
    kappa: Vec<f64>,
    out_db: Vec<f64>,
    gm: Vec<f64>,
    sgs: Vec<f64>,
    c: Vec<f64>,
    s: Vec<f64>,
    og: Vec<f64>,
    in_l: Vec<f64>,
    in_r: Vec<f64>,
    a_l: Vec<f64>,
    a_r: Vec<f64>,
    b_l: Vec<f64>,
    b_r: Vec<f64>,
}

impl Buffers {
    fn new(n: usize) -> Self {
        let v = || vec![0.0; n];
        Self {
            theta: v(),
            lambda: v(),
            phi: v(),
            sigma: v(),
            kappa: v(),
            out_db: v(),
            gm: v(),
            sgs: v(),
            c: v(),
            s: v(),
            og: v(),
            in_l: v(),
            in_r: v(),
            a_l: v(),
            a_r: v(),
            b_l: v(),
            b_r: v(),
        }
    }
}

impl Processor {
    /// Creates a processor with an initial kernel set (designed with the same block size).
    /// Allocates: call off the audio thread.
    pub fn new(
        cfg: ProcessorConfig,
        initial: Box<FirKernelSet>,
        params: AutoParams,
        source: Source,
        monitor: Monitor,
    ) -> Self {
        let mut fir = FirEngine::new(
            FirEngineConfig {
                block_size: cfg.block_size,
                max_kernel_len: cfg.max_kernel_len,
            },
            cfg.simd,
        );
        fir.install(0, initial);
        let len = (SMOOTHING_SECONDS * cfg.sample_rate).round().max(1.0) as u32;
        let p = params.clamped();
        Self {
            fs: cfg.sample_rate,
            fir,
            fade_len: len as usize,
            active: Voice {
                slot: 0,
                source,
                monitor,
            },
            fade: Fade::None,
            pending_design: None,
            pending_source: None,
            pending_monitor: None,
            retired: [None, None, None, None],
            params: p,
            theta: LinearSmoother::new(law::width_angle(p.width), len),
            lambda: LinearSmoother::new(p.level_law, len),
            phi: LinearSmoother::new(p.mono_phase_deg.to_radians(), len),
            sigma: LinearSmoother::new(p.orientation.sigma(), len),
            kappa: LinearSmoother::new(if p.keep_input_side { 1.0 } else { 0.0 }, len),
            out_db: LinearSmoother::new(p.output_gain_db, len),
            buf: Buffers::new(cfg.block_size),
        }
    }

    /// Sample rate in Hz.
    pub fn sample_rate(&self) -> f64 {
        self.fs
    }

    /// Sets new targets for the automatable parameters (sample-accurate when called between
    /// sub-blocks).
    pub fn set_params(&mut self, params: AutoParams) {
        let p = params.clamped();
        self.params = p;
        self.theta.set_target(law::width_angle(p.width));
        self.lambda.set_target(p.level_law);
        self.phi.set_target(p.mono_phase_deg.to_radians());
        self.sigma.set_target(p.orientation.sigma());
        self.kappa
            .set_target(if p.keep_input_side { 1.0 } else { 0.0 });
        self.out_db.set_target(p.output_gain_db);
    }

    /// Current automatable parameter targets.
    pub fn params(&self) -> AutoParams {
        self.params
    }

    /// Requests a source change (applied with a crossfade).
    pub fn set_source(&mut self, source: Source) {
        if self.target_voice_source() != source {
            self.pending_source = Some(source);
        }
    }

    /// Requests a monitor change (applied with a crossfade).
    pub fn set_monitor(&mut self, monitor: Monitor) {
        if self.target_voice_monitor() != monitor {
            self.pending_monitor = Some(monitor);
        }
    }

    /// Hands over a newly designed kernel set. Does not allocate. A set still waiting from an
    /// earlier call is retired.
    pub fn submit(&mut self, design: Box<FirKernelSet>) {
        if let Some(old) = self.pending_design.replace(design) {
            self.retire(old);
        }
    }

    /// Takes one retired kernel set, to be dropped off the audio thread.
    pub fn take_retired(&mut self) -> Option<Box<FirKernelSet>> {
        self.retired.iter_mut().find_map(Option::take)
    }

    /// Latency to report to the host, in samples. Changes only at the silent midpoint of a
    /// fade-out/fade-in.
    pub fn latency_samples(&self) -> usize {
        self.active_set().latency()
    }

    /// Tail length in samples to report to the host: the longest tail of the kernel sets
    /// installed or pending. Once the input has been zero for this many samples the output is
    /// exactly zero.
    pub fn tail_samples(&self) -> usize {
        (0..2)
            .filter_map(|s| self.fir.kernel_set(s))
            .chain(self.pending_design.as_deref())
            .map(FirKernelSet::tail)
            .max()
            .unwrap_or(0)
    }

    /// The kernel set currently producing the output.
    pub fn active_set(&self) -> &FirKernelSet {
        self.fir
            .kernel_set(self.active.slot)
            .expect("active slot holds a kernel set")
    }

    /// Current source.
    pub fn source(&self) -> Source {
        self.active.source
    }

    /// Current monitor mode.
    pub fn monitor(&self) -> Monitor {
        self.active.monitor
    }

    /// Whether a structural fade is in progress or pending.
    pub fn is_transitioning(&self) -> bool {
        self.fade != Fade::None
            || self.pending_design.is_some()
            || self.pending_source.is_some()
            || self.pending_monitor.is_some()
    }

    /// Closed-form read-outs for the current parameter targets and kernel set.
    pub fn readouts(&self) -> ReadOuts {
        ReadOuts::compute(&self.params, self.active_set())
    }

    /// Clears all signal state and finishes any fade instantly (host reset / transport jump).
    pub fn reset(&mut self) {
        self.fir.reset();
        self.finish_fade_now();
        self.theta.reset(self.theta.target());
        self.lambda.reset(self.lambda.target());
        self.phi.reset(self.phi.target());
        self.sigma.reset(self.sigma.target());
        self.kappa.reset(self.kappa.target());
        self.out_db.reset(self.out_db.target());
    }

    /// Processes `f64` buffers (`out` may not alias `in`).
    pub fn process(&mut self, in_l: &[f64], in_r: &[f64], out_l: &mut [f64], out_r: &mut [f64]) {
        let n = in_l.len();
        assert!(in_r.len() == n && out_l.len() == n && out_r.len() == n);
        let mut done = 0;
        while done < n {
            let len = self.chunk_len(n - done);
            let r = done..done + len;
            self.process_chunk(&in_l[r.clone()], &in_r[r.clone()], len);
            out_l[r.clone()].copy_from_slice(&self.buf.a_l[..len]);
            out_r[r].copy_from_slice(&self.buf.a_r[..len]);
            done += len;
        }
    }

    /// Processes the host's single-precision buffers in place.
    pub fn process_f32_in_place(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len();
        assert_eq!(r.len(), n);
        let mut done = 0;
        while done < n {
            let len = self.chunk_len(n - done);
            for i in 0..len {
                self.buf.in_l[i] = f64::from(l[done + i]);
                self.buf.in_r[i] = f64::from(r[done + i]);
            }
            // Move the inputs out so `process_chunk` can borrow `self` mutably.
            let in_l = std::mem::take(&mut self.buf.in_l);
            let in_r = std::mem::take(&mut self.buf.in_r);
            self.process_chunk(&in_l[..len], &in_r[..len], len);
            self.buf.in_l = in_l;
            self.buf.in_r = in_r;
            for i in 0..len {
                l[done + i] = self.buf.a_l[i] as f32;
                r[done + i] = self.buf.a_r[i] as f32;
            }
            done += len;
        }
    }

    fn chunk_len(&mut self, remaining: usize) -> usize {
        if self.fade == Fade::None {
            self.start_pending_fade();
        }
        let mut len = remaining.min(self.fir.room());
        match self.fade {
            Fade::Cross { pos, .. } | Fade::Out { pos, .. } | Fade::In { pos } => {
                len = len.min(self.fade_len - pos)
            }
            Fade::None => {}
        }
        len
    }

    /// Ingests, renders and advances one chunk; the output is left in `buf.a_l/a_r`.
    fn process_chunk(&mut self, in_l: &[f64], in_r: &[f64], len: usize) {
        self.fir.ingest(in_l, in_r);
        self.compute_gains(len);
        let b = &mut self.buf;
        let g = Gains {
            gm: &b.gm[..len],
            sgs: &b.sgs[..len],
            c: &b.c[..len],
            s: &b.s[..len],
            kappa: &b.kappa[..len],
        };
        let fir = &mut self.fir;
        let v = self.active;
        fir.render(
            v.slot,
            v.source,
            v.monitor,
            &g,
            &mut b.a_l[..len],
            &mut b.a_r[..len],
        );
        let fl = self.fade_len as f64;
        match self.fade {
            Fade::None => {}
            Fade::Cross { to, pos } => {
                fir.render(
                    to.slot,
                    to.source,
                    to.monitor,
                    &g,
                    &mut b.b_l[..len],
                    &mut b.b_r[..len],
                );
                for i in 0..len {
                    let t = (pos + i + 1) as f64 / fl;
                    b.a_l[i] = (1.0 - t) * b.a_l[i] + t * b.b_l[i];
                    b.a_r[i] = (1.0 - t) * b.a_r[i] + t * b.b_r[i];
                }
            }
            Fade::Out { pos, .. } => {
                for i in 0..len {
                    let t = 1.0 - (pos + i + 1) as f64 / fl;
                    b.a_l[i] *= t;
                    b.a_r[i] *= t;
                }
            }
            Fade::In { pos } => {
                for i in 0..len {
                    let t = (pos + i + 1) as f64 / fl;
                    b.a_l[i] *= t;
                    b.a_r[i] *= t;
                }
            }
        }
        for i in 0..len {
            b.a_l[i] = flush(b.a_l[i] * b.og[i]);
            b.a_r[i] = flush(b.a_r[i] * b.og[i]);
        }
        self.fir.advance(len);
        self.advance_fade(len);
    }

    fn compute_gains(&mut self, len: usize) {
        let b = &mut self.buf;
        let settled = self.theta.is_settled()
            && self.lambda.is_settled()
            && self.phi.is_settled()
            && self.sigma.is_settled()
            && self.kappa.is_settled()
            && self.out_db.is_settled();
        if settled {
            let th = self.theta.value();
            let (gm, gs) = law::gains(th, self.lambda.value());
            let phi = self.phi.value();
            b.gm[..len].fill(gm);
            b.sgs[..len].fill(self.sigma.value() * gs);
            b.c[..len].fill(phi.cos());
            b.s[..len].fill(phi.sin());
            b.kappa[..len].fill(self.kappa.value());
            b.og[..len].fill(db_to_gain(self.out_db.value()));
            return;
        }
        self.theta.fill(&mut b.theta[..len]);
        self.lambda.fill(&mut b.lambda[..len]);
        self.phi.fill(&mut b.phi[..len]);
        self.sigma.fill(&mut b.sigma[..len]);
        self.kappa.fill(&mut b.kappa[..len]);
        self.out_db.fill(&mut b.out_db[..len]);
        for i in 0..len {
            let (gm, gs) = law::gains(b.theta[i], b.lambda[i]);
            b.gm[i] = gm;
            b.sgs[i] = b.sigma[i] * gs;
            b.c[i] = b.phi[i].cos();
            b.s[i] = b.phi[i].sin();
            b.og[i] = db_to_gain(b.out_db[i]);
        }
    }

    fn target_voice_source(&self) -> Source {
        match self.fade {
            Fade::Cross { to, .. } | Fade::Out { to, .. } => {
                self.pending_source.unwrap_or(to.source)
            }
            _ => self.pending_source.unwrap_or(self.active.source),
        }
    }

    fn target_voice_monitor(&self) -> Monitor {
        match self.fade {
            Fade::Cross { to, .. } | Fade::Out { to, .. } => {
                self.pending_monitor.unwrap_or(to.monitor)
            }
            _ => self.pending_monitor.unwrap_or(self.active.monitor),
        }
    }

    fn start_pending_fade(&mut self) {
        if self.pending_design.is_none()
            && self.pending_source.is_none()
            && self.pending_monitor.is_none()
        {
            return;
        }
        let mut to = self.active;
        if let Some(src) = self.pending_source.take() {
            to.source = src;
        }
        if let Some(mon) = self.pending_monitor.take() {
            to.monitor = mon;
        }
        if let Some(set) = self.pending_design.take() {
            to.slot = 1 - self.active.slot;
            if let Some(old) = self.fir.install(to.slot, set) {
                self.retire(old);
            }
        }
        if to == self.active {
            return;
        }
        self.fade = self.fade_to(to);
    }

    /// Crossfade if the latency stays the same, fade-out/fade-in otherwise.
    fn fade_to(&self, to: Voice) -> Fade {
        if self.voice_latency(to) == self.voice_latency(self.active) {
            Fade::Cross { to, pos: 0 }
        } else {
            Fade::Out { to, pos: 0 }
        }
    }

    fn voice_latency(&self, v: Voice) -> Option<usize> {
        self.fir.kernel_set(v.slot).map(FirKernelSet::latency)
    }

    fn advance_fade(&mut self, len: usize) {
        let fl = self.fade_len;
        self.fade = match self.fade {
            Fade::None => Fade::None,
            Fade::Cross { to, pos } if pos + len >= fl => {
                self.switch_to(to);
                Fade::None
            }
            Fade::Cross { to, pos } => Fade::Cross { to, pos: pos + len },
            Fade::Out { to, pos } if pos + len >= fl => {
                self.switch_to(to);
                Fade::In { pos: 0 }
            }
            Fade::Out { to, pos } => Fade::Out { to, pos: pos + len },
            Fade::In { pos } if pos + len >= fl => Fade::None,
            Fade::In { pos } => Fade::In { pos: pos + len },
        };
    }

    fn switch_to(&mut self, to: Voice) {
        let a = self.active;
        if to.slot != a.slot
            && let Some(old) = self.fir.take(a.slot)
        {
            self.retire(old);
        }
        self.active = to;
    }

    fn finish_fade_now(&mut self) {
        match self.fade {
            Fade::Cross { to, .. } | Fade::Out { to, .. } => self.switch_to(to),
            _ => {}
        }
        self.fade = Fade::None;
    }

    fn retire(&mut self, set: Box<FirKernelSet>) {
        if let Some(slot) = self.retired.iter_mut().find(|s| s.is_none()) {
            *slot = Some(set);
        } else {
            // Only reachable if the host wrapper stops collecting retired sets. Dropping here is
            // memory-safe but deallocates on the audio thread.
            drop(set);
        }
    }
}

/// Output samples below this magnitude (−400 dBFS) are set to zero, so no subnormal `f32` value
/// reaches the host.
pub const OUTPUT_FLUSH: f64 = 1e-20;

#[inline]
fn flush(x: f64) -> f64 {
    if x.abs() < OUTPUT_FLUSH { 0.0 } else { x }
}

#[inline]
fn db_to_gain(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}
