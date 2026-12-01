//! The zero-latency (IIR) engine.
//!
//! Signal model (design document, chapter "The zero-latency engine"; `P` the all-pass
//! `P_L·P_H·P_guard`, `Q = W̃·P` the focus filter, `U`, `V ≈ H·U` the quadrature pair, `x` the
//! source, `S_in` the input side):
//!
//! ```text
//! M = c·(U·P·x + (gM−1)·U·Q·x) + s·(V·P·x + (gM−1)·V·Q·x)
//! S = σgS·(c·V·Q·x − s·U·Q·x) + κ·(c·U·P·S_in + s·V·P·S_in)
//! ```
//!
//! — the same structure as the linear-phase engine, with `U·P` in place of the delay, `U·Q`, `V·Q`
//! in place of the focus kernels and `V·P` in place of the Hilbert kernel. All filters are LTI,
//! so the gains act on their outputs and every source (mid, left = mid + side, right =
//! mid − side) and monitor mode is formed from eight filtered signals by linearity: the input mid
//! and side through `P` and `Q` (four lanes), then each lane through `U` and through `V`. The
//! lanes run side by side in SIMD (`fearless_simd`, see [`crate::simd`]).
//!
//! Every installed coefficient set processes every sample, including one that is warming up
//! before a crossfade, so its state is always current. Decaying recursions carry an alternating
//! `±1e-30` dither and never reach subnormal values.

use super::pair::MAX_ORDER;
use super::sections::Q_SECTIONS;
use super::set::IirSet;
use crate::fir::Gains;
use crate::params::{Monitor, Source};
use crate::simd::Kernels;

/// Dither added to every section output, alternating in sign from sample to sample.
pub const DITHER: f64 = 1e-30;
const GROUP: usize = MAX_ORDER.div_ceil(2);
const SLOTS: usize = 2;

/// Filter state of one coefficient set.
#[derive(Clone, Copy, Debug)]
struct ChainState {
    profile: [[[f64; 4]; 2]; Q_SECTIONS],
    u: [[[f64; 4]; 4]; GROUP],
    v: [[[f64; 4]; 4]; GROUP],
    /// The `z⁻¹` of `V`.
    z: [f64; 4],
}

impl ChainState {
    const REST: ChainState = ChainState {
        profile: [[[0.0; 4]; 2]; Q_SECTIONS],
        u: [[[0.0; 4]; 4]; GROUP],
        v: [[[0.0; 4]; 4]; GROUP],
        z: [0.0; 4],
    };
}

/// The zero-latency engine. All buffers are allocated in [`IirEngine::new`].
#[derive(Debug)]
pub struct IirEngine {
    simd: Kernels,
    max_chunk: usize,
    mid: Vec<f64>,
    side: Vec<f64>,
    len: usize,
    /// Dither at the first sample of the current chunk (`±DITHER` by sample parity).
    dither: f64,
    slots: [Option<Box<IirSet>>; SLOTS],
    state: [ChainState; SLOTS],
    /// Interleaved lanes `[U·P·mid, U·Q·mid, U·P·side, U·Q·side]` for the current chunk.
    u_out: [Vec<f64>; SLOTS],
    /// The same lanes through `V`.
    v_out: [Vec<f64>; SLOTS],
    valid: [bool; SLOTS],
}

impl IirEngine {
    /// Allocates an engine for chunks of up to `max_chunk` samples. Call off the audio thread.
    pub fn new(max_chunk: usize, simd: Kernels) -> Self {
        let lanes = || vec![0.0; 4 * max_chunk];
        Self {
            simd,
            max_chunk,
            mid: vec![0.0; max_chunk],
            side: vec![0.0; max_chunk],
            len: 0,
            dither: DITHER,
            slots: [None, None],
            state: [ChainState::REST; SLOTS],
            u_out: [lanes(), lanes()],
            v_out: [lanes(), lanes()],
            valid: [false; SLOTS],
        }
    }

    /// Coefficient set in `slot`, if any.
    pub fn set(&self, slot: usize) -> Option<&IirSet> {
        self.slots[slot].as_deref()
    }

    /// Installs a coefficient set in `slot` with its filters at rest and returns the previous
    /// occupant (to be dropped off the audio thread).
    pub fn install(&mut self, slot: usize, set: Box<IirSet>) -> Option<Box<IirSet>> {
        self.state[slot] = ChainState::REST;
        self.valid[slot] = false;
        self.slots[slot].replace(set)
    }

    /// Removes and returns the coefficient set in `slot`.
    pub fn take(&mut self, slot: usize) -> Option<Box<IirSet>> {
        self.valid[slot] = false;
        self.slots[slot].take()
    }

    /// Puts every filter at rest; coefficient sets are kept.
    pub fn reset(&mut self) {
        self.state = [ChainState::REST; SLOTS];
        self.valid = [false; SLOTS];
        self.dither = DITHER;
    }

    /// Takes the input of the next chunk (`len ≤ max_chunk`). Non-finite samples become zero.
    pub fn ingest(&mut self, l: &[f64], r: &[f64]) {
        let len = l.len();
        assert!(len == r.len() && len <= self.max_chunk);
        for i in 0..len {
            let (xl, xr) = (sanitize(l[i]), sanitize(r[i]));
            self.mid[i] = 0.5 * (xl + xr);
            self.side[i] = 0.5 * (xl - xr);
        }
        self.len = len;
        self.valid = [false; SLOTS];
    }

    /// Runs every installed set over the current chunk (if not done yet) and moves on.
    pub fn advance(&mut self) {
        for slot in 0..SLOTS {
            self.ensure(slot);
        }
        if self.len % 2 == 1 {
            self.dither = -self.dither;
        }
        self.len = 0;
    }

    /// Filters the current chunk through the set in `slot`.
    fn ensure(&mut self, slot: usize) {
        if self.valid[slot] {
            return;
        }
        let Some(set) = self.slots[slot].as_deref() else {
            return;
        };
        let n = self.len;
        let st = &mut self.state[slot];
        let u = &mut self.u_out[slot][..4 * n];
        for i in 0..n {
            let (m, s) = (self.mid[i], self.side[i]);
            u[4 * i..4 * i + 4].copy_from_slice(&[m, m, s, s]);
        }
        self.simd
            .biquads4(&set.lanes, &mut st.profile, u, self.dither);
        let v = &mut self.v_out[slot][..4 * n];
        v.copy_from_slice(u);
        self.simd.allpass4(&set.pair.u, &mut st.u, u, self.dither);
        self.simd.allpass4(&set.pair.v, &mut st.v, v, self.dither);
        for frame in v.chunks_exact_mut(4) {
            for lane in 0..4 {
                let x = frame[lane];
                frame[lane] = st.z[lane];
                st.z[lane] = x;
            }
        }
        self.valid[slot] = true;
    }

    /// Renders the current chunk for the set in `slot`, with the given source, monitor mode and
    /// per-sample gains. Writes `out_l.len()` (= chunk length) samples.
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
        debug_assert!(len == self.len && out_r.len() == len && g.gm.len() == len);
        self.ensure(slot);
        let (u, v) = (&self.u_out[slot], &self.v_out[slot]);
        for i in 0..len {
            let (uf, vf) = (&u[4 * i..4 * i + 4], &v[4 * i..4 * i + 4]);
            if monitor == Monitor::Reference {
                out_l[i] = uf[0] + uf[2];
                out_r[i] = uf[0] - uf[2];
                continue;
            }
            let (up, uq, vp, vq) = match source {
                Source::Mid => (uf[0], uf[1], vf[0], vf[1]),
                Source::Left => (uf[0] + uf[2], uf[1] + uf[3], vf[0] + vf[2], vf[1] + vf[3]),
                Source::Right => (uf[0] - uf[2], uf[1] - uf[3], vf[0] - vf[2], vf[1] - vf[3]),
            };
            let (ups, vps) = (uf[2], vf[2]);
            let (gm1, sgs, c, s, k) = (g.gm[i] - 1.0, g.sgs[i], g.c[i], g.s[i], g.kappa[i]);
            let m = c * (up + gm1 * uq) + s * (vp + gm1 * vq);
            let side = sgs * (c * vq - s * uq) + k * (c * ups + s * vps);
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
