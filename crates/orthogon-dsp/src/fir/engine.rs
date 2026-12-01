//! The linear-phase (FIR) engine: uniformly partitioned overlap-save convolution with shared
//! frequency-domain delay lines, an exact delay-line mid path, and lazily evaluated kernels.
//!
//! Signal model (focus on; `a`, `b`, `h` the kernels, `x` the source, `S_in` the input side,
//! all convolution outputs delayed by the block length `B`, the delay line by `D + B`):
//!
//! ```text
//! M = c·(x_d + (gM−1)·a∗x) + s·(h∗x + (gM−1)·b∗x)
//! S = σgS·(c·b∗x − s·a∗x) + κ·(c·S_d + s·h∗S_in)
//! ```
//!
//! With focus off, `a = δ[n−D]` and `b = h`, which gives
//! `M = gM·(c·x_d + s·h∗x)` and `S = σgS·(c·h∗x − s·x_d) + κ·(c·S_d + s·h∗S_in)`.
//!
//! Storage: the frequency-domain delay lines (FDLs) hold the spectra of the input mid and the
//! input side, one row per block, sized for the longest kernel allowed at this sample rate.
//! A source of `Left` (`M + S`) or `Right` (`M − S`) is formed inside the multiply-accumulate,
//! by linearity. Each convolution output for the current block is computed on first use; the
//! FDLs only change at block boundaries, so deferring the evaluation is exact. A kernel whose
//! gain is zero throughout a block is never evaluated.

use super::kernels::FirKernelSet;
use super::spectra::{BlockFft, SplitRows};
use crate::params::{Monitor, Source};
use crate::simd::Kernels;

/// Static sizing of an engine.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FirEngineConfig {
    /// Block length `B` (power of two).
    pub block_size: usize,
    /// Longest kernel that will ever be installed (sizes the FDLs and the delay line).
    pub max_kernel_len: usize,
}

/// Per-sample gains for one chunk (all slices of the chunk length).
#[derive(Clone, Copy, Debug)]
pub struct Gains<'a> {
    /// `gM = cos^λ(θ/2)`.
    pub gm: &'a [f64],
    /// `σ·gS` with `gS = gM·tan(θ/2)` (σ smoothed through zero on orientation changes).
    pub sgs: &'a [f64],
    /// `cos φ0`.
    pub c: &'a [f64],
    /// `sin φ0`.
    pub s: &'a [f64],
    /// Keep-input-side gain `κ ∈ [0, 1]`.
    pub kappa: &'a [f64],
}

/// Convolution input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Input {
    Mid = 0,
    Left = 1,
    Right = 2,
    Side = 3,
}

/// Kernel selector.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    A = 0,
    B = 1,
    H = 2,
}

const SLOTS: usize = 2;
const INPUTS: usize = 4;
const KINDS: usize = 3;
const CACHE_ENTRIES: usize = SLOTS * INPUTS * KINDS;

/// The linear-phase engine. All buffers are allocated in [`FirEngine::new`]; nothing on the
/// processing path allocates.
#[derive(Debug)]
pub struct FirEngine {
    b: usize,
    cap: usize,
    fft: BlockFft,
    simd: Kernels,
    fdl_m: SplitRows,
    fdl_s: SplitRows,
    newest: usize,
    win_m: Vec<f64>,
    win_s: Vec<f64>,
    pos: usize,
    hcap: usize,
    hist_l: Vec<f64>,
    hist_r: Vec<f64>,
    hw: usize,
    acc_re: Vec<f64>,
    acc_im: Vec<f64>,
    cache: Vec<f64>,
    valid: [bool; CACHE_ENTRIES],
    zeros: Vec<f64>,
    slots: [Option<Box<FirKernelSet>>; SLOTS],
}

impl FirEngine {
    /// Allocates an engine. Call off the audio thread.
    pub fn new(cfg: FirEngineConfig, simd: Kernels) -> Self {
        let b = cfg.block_size;
        let fft = BlockFft::new(b);
        let stride = fft.stride();
        let cap = cfg.max_kernel_len.div_ceil(b).max(1);
        // Longest delay is (max_len − 1)/2 + B; one more block of room for the current chunk.
        let hcap = (cfg.max_kernel_len - 1) / 2 + 2 * b;
        Self {
            b,
            cap,
            fft,
            simd,
            fdl_m: SplitRows::zeros(cap, stride),
            fdl_s: SplitRows::zeros(cap, stride),
            newest: 0,
            win_m: vec![0.0; 2 * b],
            win_s: vec![0.0; 2 * b],
            pos: 0,
            hcap,
            hist_l: vec![0.0; 2 * hcap],
            hist_r: vec![0.0; 2 * hcap],
            hw: 0,
            acc_re: vec![0.0; stride],
            acc_im: vec![0.0; stride],
            cache: vec![0.0; CACHE_ENTRIES * b],
            valid: [false; CACHE_ENTRIES],
            zeros: vec![0.0; b],
            slots: [None, None],
        }
    }

    /// Block length `B`.
    pub fn block_size(&self) -> usize {
        self.b
    }

    /// Kernel set in `slot`, if any.
    pub fn kernel_set(&self, slot: usize) -> Option<&FirKernelSet> {
        self.slots[slot].as_deref()
    }

    /// Installs a kernel set in `slot` and returns the previous occupant (to be dropped off the
    /// audio thread). Moving a `Box` does not allocate.
    pub fn install(&mut self, slot: usize, set: Box<FirKernelSet>) -> Option<Box<FirKernelSet>> {
        assert_eq!(
            set.spec.block_size, self.b,
            "kernel set designed for a different block size"
        );
        assert!(
            set.partitions() <= self.cap,
            "kernel longer than the engine was sized for"
        );
        assert!(
            set.latency() + self.b <= self.hcap,
            "delay exceeds the history buffer"
        );
        self.invalidate_slot(slot);
        self.slots[slot].replace(set)
    }

    /// Removes and returns the kernel set in `slot`.
    pub fn take(&mut self, slot: usize) -> Option<Box<FirKernelSet>> {
        self.invalidate_slot(slot);
        self.slots[slot].take()
    }

    /// Samples that can be ingested before the next block boundary.
    pub fn room(&self) -> usize {
        self.b - self.pos
    }

    /// Clears all signal state (history, FDLs, caches); kernel sets are kept.
    pub fn reset(&mut self) {
        self.fdl_m.clear();
        self.fdl_s.clear();
        self.win_m.fill(0.0);
        self.win_s.fill(0.0);
        self.hist_l.fill(0.0);
        self.hist_r.fill(0.0);
        self.pos = 0;
        self.hw = 0;
        self.valid = [false; CACHE_ENTRIES];
    }

    /// Appends one chunk of input (`len ≤ room()`). Non-finite samples are replaced by zero so
    /// that a single NaN cannot poison the delay lines.
    pub fn ingest(&mut self, l: &[f64], r: &[f64]) {
        let len = l.len();
        assert!(len == r.len() && len <= self.room());
        let base = self.b + self.pos;
        for i in 0..len {
            let (xl, xr) = (sanitize(l[i]), sanitize(r[i]));
            self.win_m[base + i] = 0.5 * (xl + xr);
            self.win_s[base + i] = 0.5 * (xl - xr);
            let w = self.hw;
            self.hist_l[w] = xl;
            self.hist_l[w + self.hcap] = xl;
            self.hist_r[w] = xr;
            self.hist_r[w + self.hcap] = xr;
            self.hw = if w + 1 == self.hcap { 0 } else { w + 1 };
        }
    }

    /// Moves the block position by `len` (the chunk just ingested and rendered) and runs the
    /// block transform at a block boundary.
    pub fn advance(&mut self, len: usize) {
        self.pos += len;
        debug_assert!(self.pos <= self.b);
        if self.pos == self.b {
            self.boundary();
        }
    }

    /// The last `len` ingested samples of each input channel, delayed by `delay` samples.
    fn delayed(&self, delay: usize, len: usize) -> (&[f64], &[f64]) {
        let start = (self.hw + 2 * self.hcap - len - delay) % self.hcap;
        (
            &self.hist_l[start..start + len],
            &self.hist_r[start..start + len],
        )
    }

    fn boundary(&mut self) {
        self.newest = (self.newest + 1) % self.cap;
        let (re, im) = self.fdl_m.row_mut(self.newest);
        self.fft.forward(&self.win_m, 1.0, re, im);
        let (re, im) = self.fdl_s.row_mut(self.newest);
        self.fft.forward(&self.win_s, 1.0, re, im);
        let b = self.b;
        self.win_m.copy_within(b..2 * b, 0);
        self.win_s.copy_within(b..2 * b, 0);
        self.pos = 0;
        self.valid = [false; CACHE_ENTRIES];
    }

    fn invalidate_slot(&mut self, slot: usize) {
        for e in 0..INPUTS * KINDS {
            self.valid[slot * INPUTS * KINDS + e] = false;
        }
    }

    #[inline]
    fn entry(slot: usize, input: Input, kind: Kind) -> usize {
        (slot * INPUTS + input as usize) * KINDS + kind as usize
    }

    /// Computes the convolution output of `kind` on `input` for the current block, if not yet
    /// computed.
    fn ensure(&mut self, slot: usize, input: Input, kind: Kind) {
        let e = Self::entry(slot, input, kind);
        if self.valid[e] {
            return;
        }
        let set = self.slots[slot].as_deref().expect("kernel slot is empty");
        let kern = match kind {
            Kind::A => set.a.as_ref().expect("focus kernel a"),
            Kind::B => set.b.as_ref().expect("focus kernel b"),
            Kind::H => &set.h,
        };
        self.acc_re.fill(0.0);
        self.acc_im.fill(0.0);
        for p in 0..set.partitions {
            let row = (self.newest + self.cap - p) % self.cap;
            let (hr, hi) = kern.row(p);
            let (mr, mi) = self.fdl_m.row(row);
            let (sr, si) = self.fdl_s.row(row);
            match input {
                Input::Mid => self
                    .simd
                    .cmac(&mut self.acc_re, &mut self.acc_im, mr, mi, hr, hi),
                Input::Side => self
                    .simd
                    .cmac(&mut self.acc_re, &mut self.acc_im, sr, si, hr, hi),
                Input::Left => self.simd.cmac2(
                    &mut self.acc_re,
                    &mut self.acc_im,
                    mr,
                    mi,
                    sr,
                    si,
                    1.0,
                    hr,
                    hi,
                ),
                Input::Right => self.simd.cmac2(
                    &mut self.acc_re,
                    &mut self.acc_im,
                    mr,
                    mi,
                    sr,
                    si,
                    -1.0,
                    hr,
                    hi,
                ),
            }
        }
        let out = &mut self.cache[e * self.b..(e + 1) * self.b];
        self.fft.inverse_tail(&self.acc_re, &self.acc_im, out);
        self.valid[e] = true;
    }

    /// Current-chunk view (`len` samples from the block position) of a convolution output, or
    /// of zeros when `needed` is false.
    fn conv(&self, slot: usize, input: Input, kind: Kind, needed: bool, len: usize) -> &[f64] {
        if !needed {
            return &self.zeros[..len];
        }
        let e = Self::entry(slot, input, kind);
        debug_assert!(self.valid[e]);
        let s = e * self.b + self.pos;
        &self.cache[s..s + len]
    }

    /// Renders the chunk just ingested (not yet advanced) for the kernel set in `slot`, with the
    /// given source, monitor mode and per-sample gains. Writes `out_l.len()` samples.
    pub fn render(
        &mut self,
        slot: usize,
        source: Source,
        monitor: Monitor,
        g: &Gains<'_>,
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) {
        let len = out_l.len();
        debug_assert!(len <= self.room() && out_r.len() == len && g.gm.len() == len);
        let set = self.slots[slot].as_deref().expect("kernel slot is empty");
        let delay = set.latency();
        let focus = set.focus_on();

        if monitor == Monitor::Reference {
            let (dl, dr) = self.delayed(delay, len);
            out_l.copy_from_slice(dl);
            out_r.copy_from_slice(dr);
            return;
        }

        let any = |f: &dyn Fn(usize) -> bool| (0..len).any(f);
        let (need_a, need_b, need_h) = if focus {
            (
                any(&|i| g.c[i] * (g.gm[i] - 1.0) != 0.0 || g.sgs[i] * g.s[i] != 0.0),
                any(&|i| g.s[i] * (g.gm[i] - 1.0) != 0.0 || g.sgs[i] * g.c[i] != 0.0),
                any(&|i| g.s[i] != 0.0),
            )
        } else {
            (
                false,
                false,
                any(&|i| g.gm[i] * g.s[i] != 0.0 || g.sgs[i] * g.c[i] != 0.0),
            )
        };
        let need_hs = any(&|i| g.kappa[i] * g.s[i] != 0.0);
        let x_in = match source {
            Source::Mid => Input::Mid,
            Source::Left => Input::Left,
            Source::Right => Input::Right,
        };
        if need_a {
            self.ensure(slot, x_in, Kind::A);
        }
        if need_b {
            self.ensure(slot, x_in, Kind::B);
        }
        if need_h {
            self.ensure(slot, x_in, Kind::H);
        }
        if need_hs {
            self.ensure(slot, Input::Side, Kind::H);
        }

        let (dl, dr) = self.delayed(delay, len);
        let ca = self.conv(slot, x_in, Kind::A, need_a, len);
        let cb = self.conv(slot, x_in, Kind::B, need_b, len);
        let ch = self.conv(slot, x_in, Kind::H, need_h, len);
        let chs = self.conv(slot, Input::Side, Kind::H, need_hs, len);

        for i in 0..len {
            let xd = match source {
                Source::Mid => 0.5 * (dl[i] + dr[i]),
                Source::Left => dl[i],
                Source::Right => dr[i],
            };
            let sd = 0.5 * (dl[i] - dr[i]);
            let (gm, sgs, c, s, k) = (g.gm[i], g.sgs[i], g.c[i], g.s[i], g.kappa[i]);
            let (m, side) = if focus {
                let gm1 = gm - 1.0;
                (
                    c * (xd + gm1 * ca[i]) + s * (ch[i] + gm1 * cb[i]),
                    sgs * (c * cb[i] - s * ca[i]) + k * (c * sd + s * chs[i]),
                )
            } else {
                (
                    gm * (c * xd + s * ch[i]),
                    sgs * (c * ch[i] - s * xd) + k * (c * sd + s * chs[i]),
                )
            };
            let (l, r) = match monitor {
                Monitor::Stereo => (m + side, m - side),
                Monitor::Mono => (m, m),
                Monitor::Side => (side, -side),
                Monitor::Reference => unreachable!(),
            };
            out_l[i] = l;
            out_r[i] = r;
        }
    }
}

#[inline]
fn sanitize(x: f64) -> f64 {
    if x.is_finite() { x } else { 0.0 }
}
