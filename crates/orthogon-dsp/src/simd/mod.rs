//! SIMD kernels for the hot loops, written once against the portable vector types of
//! [`fearless_simd`]. The library detects the CPU once ([`Level::new`]) and dispatches each call
//! to the best supported instruction set (SSE2 … AVX-512 on x86-64, NEON on ARM); there is no
//! per-ISA code in this crate. A plain scalar version of every kernel ([`scalar`]) is the
//! correctness reference in the tests.
//!
//! Data layout: complex spectra are stored split (separate real and imaginary arrays) and padded
//! to a multiple of [`PAD`] bins, so every kernel runs whole vectors with no remainder loop and no
//! lane shuffles, whatever the native vector width (2, 4 or 8 lanes of `f64`).
//!
//! The recursive filters of the zero-latency engine cannot be vectorised in time; instead four
//! independent chains run side by side in the lanes of an `f64x4` (signals interleaved
//! frame by frame), and each section processes a whole chunk before the next, so its state
//! stays in registers.

pub mod scalar;

use fearless_simd::prelude::*;
use fearless_simd::{Level, dispatch};

/// Padding granularity in `f64` lanes: the widest native vector (8 lanes, AVX-512).
pub const PAD: usize = 8;

/// Round `n` up to a multiple of [`PAD`].
pub const fn padded(n: usize) -> usize {
    n.div_ceil(PAD) * PAD
}

/// The SIMD level used by the kernels (a thin wrapper around [`fearless_simd::Level`]).
#[derive(Clone, Copy, Debug)]
pub struct Kernels {
    level: Level,
}

impl PartialEq for Kernels {
    fn eq(&self, other: &Self) -> bool {
        format!("{:?}", self.level) == format!("{:?}", other.level)
    }
}

impl Kernels {
    /// The best level supported by the running CPU, as chosen by the library. Detection is
    /// cached by the library; construct this once (off the audio thread) and pass it around.
    pub fn detect() -> Self {
        Self {
            level: Level::new(),
        }
    }

    /// The baseline level of the target (SSE2 on x86-64), for tests and comparisons.
    pub fn baseline() -> Self {
        Self {
            level: Level::baseline(),
        }
    }

    /// An explicit level.
    pub fn with_level(level: Level) -> Self {
        Self { level }
    }

    /// The level in use.
    pub fn level(&self) -> Level {
        self.level
    }

    /// `acc += x · h` over split complex slices of equal length (a multiple of [`PAD`]).
    #[inline]
    pub fn cmac(
        &self,
        acc_re: &mut [f64],
        acc_im: &mut [f64],
        x_re: &[f64],
        x_im: &[f64],
        h_re: &[f64],
        h_im: &[f64],
    ) {
        let n = acc_re.len();
        assert!(n.is_multiple_of(PAD) && acc_im.len() == n && x_re.len() == n && x_im.len() == n);
        assert!(h_re.len() == n && h_im.len() == n);
        dispatch!(self.level, simd => cmac_impl(simd, acc_re, acc_im, x_re, x_im, h_re, h_im));
    }

    /// `acc += (x1 + sign·x2) · h` (same contract as [`Kernels::cmac`]).
    #[inline]
    pub fn cmac2(
        &self,
        acc_re: &mut [f64],
        acc_im: &mut [f64],
        x1_re: &[f64],
        x1_im: &[f64],
        x2_re: &[f64],
        x2_im: &[f64],
        sign: f64,
        h_re: &[f64],
        h_im: &[f64],
    ) {
        let n = acc_re.len();
        assert!(n.is_multiple_of(PAD) && acc_im.len() == n && x1_re.len() == n && x1_im.len() == n);
        assert!(x2_re.len() == n && x2_im.len() == n && h_re.len() == n && h_im.len() == n);
        dispatch!(self.level, simd => cmac2_impl(simd, acc_re, acc_im, x1_re, x1_im, x2_re, x2_im, sign, h_re, h_im));
    }
}

#[inline(always)]
fn cmac_impl<S: Simd>(
    simd: S,
    acc_re: &mut [f64],
    acc_im: &mut [f64],
    x_re: &[f64],
    x_im: &[f64],
    h_re: &[f64],
    h_im: &[f64],
) {
    let w = S::f64s::LEN;
    let chunks = acc_re
        .chunks_exact_mut(w)
        .zip(acc_im.chunks_exact_mut(w))
        .zip(x_re.chunks_exact(w).zip(x_im.chunks_exact(w)))
        .zip(h_re.chunks_exact(w).zip(h_im.chunks_exact(w)));
    for (((ar, ai), (xr, xi)), (hr, hi)) in chunks {
        let (xr, xi) = (S::f64s::from_slice(simd, xr), S::f64s::from_slice(simd, xi));
        let (hr, hi) = (S::f64s::from_slice(simd, hr), S::f64s::from_slice(simd, hi));
        let re = xr.mul_add(hr, S::f64s::from_slice(simd, ar)) - xi * hi;
        let im = xr.mul_add(hi, xi.mul_add(hr, S::f64s::from_slice(simd, ai)));
        re.store_slice(ar);
        im.store_slice(ai);
    }
}

#[inline(always)]
fn cmac2_impl<S: Simd>(
    simd: S,
    acc_re: &mut [f64],
    acc_im: &mut [f64],
    x1_re: &[f64],
    x1_im: &[f64],
    x2_re: &[f64],
    x2_im: &[f64],
    sign: f64,
    h_re: &[f64],
    h_im: &[f64],
) {
    let w = S::f64s::LEN;
    let sg = S::f64s::splat(simd, sign);
    let chunks = acc_re
        .chunks_exact_mut(w)
        .zip(acc_im.chunks_exact_mut(w))
        .zip(x1_re.chunks_exact(w).zip(x1_im.chunks_exact(w)))
        .zip(x2_re.chunks_exact(w).zip(x2_im.chunks_exact(w)))
        .zip(h_re.chunks_exact(w).zip(h_im.chunks_exact(w)));
    for ((((ar, ai), (r1, i1)), (r2, i2)), (hr, hi)) in chunks {
        let xr = sg.mul_add(S::f64s::from_slice(simd, r2), S::f64s::from_slice(simd, r1));
        let xi = sg.mul_add(S::f64s::from_slice(simd, i2), S::f64s::from_slice(simd, i1));
        let (hr, hi) = (S::f64s::from_slice(simd, hr), S::f64s::from_slice(simd, hi));
        let re = xr.mul_add(hr, S::f64s::from_slice(simd, ar)) - xi * hi;
        let im = xr.mul_add(hi, xi.mul_add(hr, S::f64s::from_slice(simd, ai)));
        re.store_slice(ar);
        im.store_slice(ai);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Deterministic pseudo-random values in [-1, 1) (SplitMix64).
    fn noise(seed: u64, n: usize) -> Vec<f64> {
        let mut s = seed;
        (0..n)
            .map(|_| {
                s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
                let mut z = s;
                z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
                z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
                z ^= z >> 31;
                (z >> 11) as f64 * (2.0 / (1u64 << 53) as f64) - 1.0
            })
            .collect()
    }

    /// The dispatched kernels (detected level and baseline) agree with the scalar reference.
    /// Stated tolerance: |Δ| ≤ 1e-14 per bin for inputs in [-1, 1) (|acc| ≤ 1 + 2 terms of
    /// magnitude ≤ 1, or ≤ 1 + 4 for `cmac2`), covering fused versus unfused rounding.
    #[test]
    fn simd_matches_scalar_reference() {
        let n = padded(257);
        for k in [Kernels::detect(), Kernels::baseline()] {
            for trial in 0..20u64 {
                let v = |o: u64| noise(trial * 10 + o, n);
                let (xr, xi, x2r, x2i, hr, hi, a0r, a0i) =
                    (v(1), v(2), v(3), v(4), v(5), v(6), v(7), v(8));
                let (mut ar, mut ai) = (a0r.clone(), a0i.clone());
                let (mut br, mut bi) = (a0r.clone(), a0i.clone());
                k.cmac(&mut ar, &mut ai, &xr, &xi, &hr, &hi);
                scalar::cmac(&mut br, &mut bi, &xr, &xi, &hr, &hi);
                let (mut cr, mut ci) = (a0r.clone(), a0i.clone());
                let (mut dr, mut di) = (a0r.clone(), a0i.clone());
                k.cmac2(&mut cr, &mut ci, &xr, &xi, &x2r, &x2i, -1.0, &hr, &hi);
                scalar::cmac2(&mut dr, &mut di, &xr, &xi, &x2r, &x2i, -1.0, &hr, &hi);
                for i in 0..n {
                    assert!(
                        (ar[i] - br[i]).abs() <= 1e-14 * 3.0,
                        "{:?} cmac re",
                        k.level()
                    );
                    assert!(
                        (ai[i] - bi[i]).abs() <= 1e-14 * 3.0,
                        "{:?} cmac im",
                        k.level()
                    );
                    assert!(
                        (cr[i] - dr[i]).abs() <= 1e-14 * 5.0,
                        "{:?} cmac2 re",
                        k.level()
                    );
                    assert!(
                        (ci[i] - di[i]).abs() <= 1e-14 * 5.0,
                        "{:?} cmac2 im",
                        k.level()
                    );
                }
            }
        }
    }
}
