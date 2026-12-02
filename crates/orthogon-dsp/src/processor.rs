//! The complete processor: both engines, parameter smoothing, gains, source/monitor selection,
//! output gain, and structural changes with crossfades. Real-time safe: after
//! [`Processor::new`] nothing allocates, locks or plans an FFT.
//!
//! Structural changes (new design, source, monitor, engine) are applied as *fades*:
//! * equal latency → a 20 ms equal-gain crossfade between the old and the new configuration;
//! * different latency → fade out over 20 ms, swap and report the new latency, fade in over
//!   20 ms.
//!
//! The linear-phase engine's delay lines and frequency-domain history are shared by its kernel
//! sets and kept up to date even while the zero-latency engine is active, so a new FIR design
//! produces valid output immediately. A new zero-latency coefficient set starts with its
//! filters at rest; it first runs alongside the active configuration for its warm-up time
//! ([`IirSet::warmup`]) and is then faded in. A newer design arriving during a warm-up replaces
//! it.
//!
//! Retired designs are parked in a small fixed-capacity list; the host wrapper collects them
//! with [`Processor::take_retired`] and drops them off the audio thread.

use crate::fir::{FirDesignSpec, FirEngine, FirEngineConfig, FirKernelSet, Gains};
use crate::iir::{IirEngine, IirSet, IirSpec};
use crate::law;
use crate::params::{AutoParams, Engine, Monitor, SMOOTHING_SECONDS, Source};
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

/// A designed configuration of either engine. Moving it moves a pointer (no allocation).
#[derive(Debug)]
pub enum Design {
    /// Linear-phase kernel set.
    Fir(Box<FirKernelSet>),
    /// Zero-latency coefficient set.
    Iir(Box<IirSet>),
}

impl Design {
    /// Engine this design belongs to.
    pub fn engine(&self) -> Engine {
        match self {
            Self::Fir(_) => Engine::LinearPhase,
            Self::Iir(_) => Engine::ZeroLatency,
        }
    }

    /// Latency in samples.
    pub fn latency(&self) -> usize {
        match self {
            Self::Fir(s) => s.latency(),
            Self::Iir(s) => s.latency(),
        }
    }

    /// Tail length in samples.
    pub fn tail(&self) -> usize {
        match self {
            Self::Fir(s) => s.tail(),
            Self::Iir(s) => s.tail(),
        }
    }
}

impl From<Box<FirKernelSet>> for Design {
    fn from(s: Box<FirKernelSet>) -> Self {
        Self::Fir(s)
    }
}

impl From<Box<IirSet>> for Design {
    fn from(s: Box<IirSet>) -> Self {
        Self::Iir(s)
    }
}

/// Structural parameters of a [`Design`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DesignSpec {
    /// Linear-phase engine.
    Fir(FirDesignSpec),
    /// Zero-latency engine.
    Iir(IirSpec),
}

impl DesignSpec {
    /// Designs it. Allocates and plans FFTs: call off the audio thread.
    pub fn design(&self) -> Design {
        match self {
            Self::Fir(s) => Design::Fir(Box::new(FirKernelSet::design(s))),
            Self::Iir(s) => Design::Iir(Box::new(IirSet::design(s))),
        }
    }
}

/// The design currently producing the output.
#[derive(Clone, Copy, Debug)]
pub enum ActiveSet<'a> {
    /// Linear-phase kernel set.
    Fir(&'a FirKernelSet),
    /// Zero-latency coefficient set.
    Iir(&'a IirSet),
}

impl ActiveSet<'_> {
    /// An owned copy (allocates; not for the audio thread).
    pub fn to_design(&self) -> Design {
        match self {
            Self::Fir(s) => Design::Fir(Box::new((*s).clone())),
            Self::Iir(s) => Design::Iir(Box::new((*s).clone())),
        }
    }

    /// Latency in samples.
    pub fn latency(&self) -> usize {
        match self {
            Self::Fir(s) => s.latency(),
            Self::Iir(s) => s.latency(),
        }
    }

    /// The specification the set was designed from.
    pub fn spec(&self) -> DesignSpec {
        match self {
            Self::Fir(s) => DesignSpec::Fir(s.spec),
            Self::Iir(s) => DesignSpec::Iir(s.spec),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Voice {
    engine: Engine,
    slot: usize,
    source: Source,
    monitor: Monitor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fade {
    None,
    /// A new zero-latency set runs alongside the active voice for `left` more samples.
    Warm {
        to: Voice,
        left: usize,
    },
    Cross {
        to: Voice,
        pos: usize,
    },
    Out {
        to: Voice,
        pos: usize,
    },
    In {
        pos: usize,
    },
}

const RETIRED_CAP: usize = 4;

/// The processor. See the module documentation.
#[derive(Debug)]
pub struct Processor {
    fs: f64,
    fir: FirEngine,
    iir: IirEngine,
    fade_len: usize,
    active: Voice,
    fade: Fade,
    pending_design: Option<Design>,
    pending_source: Option<Source>,
    pending_monitor: Option<Monitor>,
    retired: [Option<Design>; RETIRED_CAP],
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
    /// Creates a processor with an initial design (FIR kernel sets designed with the same block
    /// size). Allocates: call off the audio thread.
    pub fn new(
        cfg: ProcessorConfig,
        initial: impl Into<Design>,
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
        let mut iir = IirEngine::new(cfg.block_size, cfg.simd);
        let initial = initial.into();
        let engine = initial.engine();
        match initial {
            Design::Fir(set) => {
                fir.install(0, set);
            }
            Design::Iir(set) => {
                iir.install(0, set);
            }
        }
        let len = (SMOOTHING_SECONDS * cfg.sample_rate).round().max(1.0) as u32;
        let p = params.clamped();
        Self {
            fs: cfg.sample_rate,
            fir,
            iir,
            fade_len: len as usize,
            active: Voice {
                engine,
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

    /// Hands over a newly designed configuration (either engine). Does not allocate. A design
    /// still waiting from an earlier call is retired.
    pub fn submit(&mut self, design: impl Into<Design>) {
        if let Some(old) = self.pending_design.replace(design.into()) {
            self.retire(old);
        }
    }

    /// Takes one retired design, to be dropped off the audio thread.
    pub fn take_retired(&mut self) -> Option<Design> {
        self.retired.iter_mut().find_map(Option::take)
    }

    /// Latency to report to the host, in samples. Changes only at the silent midpoint of a
    /// fade-out/fade-in.
    pub fn latency_samples(&self) -> usize {
        self.active_set().latency()
    }

    /// Tail length in samples to report to the host: the longest tail of the designs installed
    /// or pending. Linear phase: once the input has been zero for this many samples the output
    /// is exactly zero. Zero latency: the slowest mode has decayed by 120 dB.
    pub fn tail_samples(&self) -> usize {
        let fir = (0..2)
            .filter_map(|s| self.fir.kernel_set(s))
            .map(FirKernelSet::tail);
        let iir = (0..2).filter_map(|s| self.iir.set(s)).map(IirSet::tail);
        fir.chain(iir)
            .chain(self.pending_design.as_ref().map(Design::tail))
            .max()
            .unwrap_or(0)
    }

    /// The design currently producing the output.
    pub fn active_set(&self) -> ActiveSet<'_> {
        let slot = self.active.slot;
        match self.active.engine {
            Engine::LinearPhase => ActiveSet::Fir(
                self.fir
                    .kernel_set(slot)
                    .expect("active slot holds a design"),
            ),
            Engine::ZeroLatency => {
                ActiveSet::Iir(self.iir.set(slot).expect("active slot holds a design"))
            }
        }
    }

    /// Engine currently producing the output.
    pub fn engine(&self) -> Engine {
        self.active.engine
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
    /// A warming zero-latency set is switched to at once: with every filter at rest it is
    /// exactly as current as the active one.
    pub fn reset(&mut self) {
        self.fir.reset();
        self.iir.reset();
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
        // A newer design replaces one that is still warming up.
        if let Fade::Warm { to, .. } = self.fade
            && self.pending_design.is_some()
        {
            if let Some(set) = self.iir.take(to.slot) {
                self.retire(Design::Iir(set));
            }
            self.fade = Fade::None;
        }
        if self.fade == Fade::None {
            self.start_pending_fade();
        }
        let mut len = remaining.min(self.fir.room());
        match self.fade {
            Fade::Cross { pos, .. } | Fade::Out { pos, .. } | Fade::In { pos } => {
                len = len.min(self.fade_len - pos)
            }
            Fade::Warm { left, .. } => len = len.min(left),
            Fade::None => {}
        }
        len
    }

    /// Ingests, renders and advances one chunk; the output is left in `buf.a_l/a_r`.
    fn process_chunk(&mut self, in_l: &[f64], in_r: &[f64], len: usize) {
        self.fir.ingest(in_l, in_r);
        self.iir.ingest(in_l, in_r);
        self.compute_gains(len);
        let b = &mut self.buf;
        let g = Gains {
            gm: &b.gm[..len],
            sgs: &b.sgs[..len],
            c: &b.c[..len],
            s: &b.s[..len],
            kappa: &b.kappa[..len],
        };
        let (fir, iir) = (&mut self.fir, &mut self.iir);
        render(
            fir,
            iir,
            self.active,
            &g,
            &mut b.a_l[..len],
            &mut b.a_r[..len],
        );
        let fl = self.fade_len as f64;
        match self.fade {
            Fade::None | Fade::Warm { .. } => {}
            Fade::Cross { to, pos } => {
                render(fir, iir, to, &g, &mut b.b_l[..len], &mut b.b_r[..len]);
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
        self.iir.advance();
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
            Fade::Cross { to, .. } | Fade::Out { to, .. } | Fade::Warm { to, .. } => {
                self.pending_source.unwrap_or(to.source)
            }
            _ => self.pending_source.unwrap_or(self.active.source),
        }
    }

    fn target_voice_monitor(&self) -> Monitor {
        match self.fade {
            Fade::Cross { to, .. } | Fade::Out { to, .. } | Fade::Warm { to, .. } => {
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
        let mut warmup = 0;
        if let Some(design) = self.pending_design.take() {
            to.engine = design.engine();
            to.slot = if to.engine == self.active.engine {
                1 - self.active.slot
            } else {
                0
            };
            let old = match design {
                Design::Fir(set) => self.fir.install(to.slot, set).map(Design::Fir),
                Design::Iir(set) => {
                    warmup = set.warmup().max(1);
                    self.iir.install(to.slot, set).map(Design::Iir)
                }
            };
            if let Some(old) = old {
                self.retire(old);
            }
        }
        if to == self.active {
            return;
        }
        self.fade = if warmup > 0 {
            Fade::Warm { to, left: warmup }
        } else {
            self.fade_to(to)
        };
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
        match v.engine {
            Engine::LinearPhase => self.fir.kernel_set(v.slot).map(FirKernelSet::latency),
            Engine::ZeroLatency => self.iir.set(v.slot).map(IirSet::latency),
        }
    }

    fn advance_fade(&mut self, len: usize) {
        let fl = self.fade_len;
        self.fade = match self.fade {
            Fade::None => Fade::None,
            Fade::Warm { to, left } if left > len => Fade::Warm {
                to,
                left: left - len,
            },
            Fade::Warm { mut to, .. } => {
                // Source and monitor changes requested during the warm-up join this fade.
                if let Some(src) = self.pending_source.take() {
                    to.source = src;
                }
                if let Some(mon) = self.pending_monitor.take() {
                    to.monitor = mon;
                }
                self.fade_to(to)
            }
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
        if to.engine != a.engine || to.slot != a.slot {
            let old = match a.engine {
                Engine::LinearPhase => self.fir.take(a.slot).map(Design::Fir),
                Engine::ZeroLatency => self.iir.take(a.slot).map(Design::Iir),
            };
            if let Some(old) = old {
                self.retire(old);
            }
        }
        self.active = to;
    }

    fn finish_fade_now(&mut self) {
        match self.fade {
            Fade::Cross { to, .. } | Fade::Out { to, .. } | Fade::Warm { to, .. } => {
                self.switch_to(to)
            }
            _ => {}
        }
        self.fade = Fade::None;
    }

    fn retire(&mut self, set: Design) {
        if let Some(slot) = self.retired.iter_mut().find(|s| s.is_none()) {
            *slot = Some(set);
        } else {
            // Only reachable if the host wrapper stops collecting retired sets. Dropping here is
            // memory-safe but deallocates on the audio thread.
            drop(set);
        }
    }
}

/// Renders one voice with the engine it belongs to.
fn render(
    fir: &mut FirEngine,
    iir: &mut IirEngine,
    v: Voice,
    g: &Gains<'_>,
    out_l: &mut [f64],
    out_r: &mut [f64],
) {
    match v.engine {
        Engine::LinearPhase => fir.render(v.slot, v.source, v.monitor, g, out_l, out_r),
        Engine::ZeroLatency => iir.render(v.slot, v.source, v.monitor, g, out_l, out_r),
    }
}

/// Output samples below this magnitude (−400 dBFS) are set to zero: the zero-latency engine's
/// `±1e-30` anti-denormal dither must not reach the host, where it could appear as subnormal
/// `f32` values; silent input then gives exactly zero output after the tail for both engines.
pub const OUTPUT_FLUSH: f64 = 1e-20;

#[inline]
fn flush(x: f64) -> f64 {
    if x.abs() < OUTPUT_FLUSH { 0.0 } else { x }
}

#[inline]
fn db_to_gain(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}
