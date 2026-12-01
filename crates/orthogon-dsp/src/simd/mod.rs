//! Hand-written SIMD kernels for the hot loops, with runtime CPU-feature dispatch.
//!
//! Dispatch uses `std::arch` with `is_x86_feature_detected!`: the instruction set is chosen once,
//! when a [`Kernels`] table is constructed (at initialisation, off the audio thread), and the
//! hot path only calls through a function pointer. There is a scalar reference implementation of
//! every kernel; the SIMD variants are tested against it on random inputs.
//!
//! Data layout: complex spectra are stored split ("structure of arrays": separate real and
//! imaginary arrays), padded to a multiple of [`PAD`] bins, so every kernel runs whole vectors
//! without a scalar tail and with no shuffles.

pub mod scalar;
#[cfg(target_arch = "x86_64")]
mod x86;

/// Padding granularity in `f64` lanes (one AVX-512 vector). Every split spectrum handed to a
/// kernel has a length that is a multiple of this.
pub const PAD: usize = 8;

/// Round `n` up to a multiple of [`PAD`].
pub const fn padded(n: usize) -> usize {
    n.div_ceil(PAD) * PAD
}

/// Instruction-set variant of the kernels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Isa {
    /// Portable scalar reference.
    Scalar,
    /// SSE2 (baseline on x86-64), 2 lanes, separate multiply and add.
    Sse2,
    /// AVX2 + FMA, 4 lanes.
    Avx2Fma,
    /// AVX-512F, 8 lanes.
    Avx512,
}

impl Isa {
    /// All variants, slowest first.
    pub const ALL: [Isa; 4] = [Isa::Scalar, Isa::Sse2, Isa::Avx2Fma, Isa::Avx512];

    /// Whether the running CPU supports this variant.
    pub fn is_supported(self) -> bool {
        match self {
            Isa::Scalar => true,
            #[cfg(target_arch = "x86_64")]
            Isa::Sse2 => true,
            #[cfg(target_arch = "x86_64")]
            Isa::Avx2Fma => is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma"),
            #[cfg(target_arch = "x86_64")]
            Isa::Avx512 => is_x86_feature_detected!("avx512f"),
            #[cfg(not(target_arch = "x86_64"))]
            _ => false,
        }
    }

    /// Variant used by default: the fastest supported one according to the benchmarks
    /// (`cargo bench -p orthogon-dsp -- cmac`). AVX-512 is preferred over AVX2 only where it
    /// measured faster on the reference machine; see `docs/theory` (SIMD chapter).
    pub fn preferred() -> Isa {
        [Isa::Avx512, Isa::Avx2Fma, Isa::Sse2]
            .into_iter()
            .find(|i| i.is_supported() && PREFER.contains(i))
            .unwrap_or(Isa::Scalar)
    }
}

/// Variants eligible for automatic selection (measured, see [`Isa::preferred`]).
const PREFER: &[Isa] = &[Isa::Avx512, Isa::Avx2Fma, Isa::Sse2];

/// `acc += x · h` over `n` complex bins in split layout.
pub type CmacFn = unsafe fn(
    n: usize,
    acc_re: *mut f64,
    acc_im: *mut f64,
    x_re: *const f64,
    x_im: *const f64,
    h_re: *const f64,
    h_im: *const f64,
);

/// `acc += (x1 + sign·x2) · h` over `n` complex bins in split layout.
pub type Cmac2Fn = unsafe fn(
    n: usize,
    acc_re: *mut f64,
    acc_im: *mut f64,
    x1_re: *const f64,
    x1_im: *const f64,
    x2_re: *const f64,
    x2_im: *const f64,
    sign: f64,
    h_re: *const f64,
    h_im: *const f64,
);

/// A table of kernels for one instruction set. Constructing it checks CPU support, which is
/// what makes the safe wrappers sound.
#[derive(Clone, Copy, Debug)]
pub struct Kernels {
    isa: Isa,
    cmac: CmacFn,
    cmac2: Cmac2Fn,
}

impl PartialEq for Kernels {
    fn eq(&self, other: &Self) -> bool {
        self.isa == other.isa
    }
}

impl Kernels {
    /// Kernels for `isa`, or `None` if the CPU does not support it.
    pub fn new(isa: Isa) -> Option<Self> {
        if !isa.is_supported() {
            return None;
        }
        let (cmac, cmac2): (CmacFn, Cmac2Fn) = match isa {
            Isa::Scalar => (scalar::cmac, scalar::cmac2),
            #[cfg(target_arch = "x86_64")]
            Isa::Sse2 => (x86::cmac_sse2, x86::cmac2_sse2),
            #[cfg(target_arch = "x86_64")]
            Isa::Avx2Fma => (x86::cmac_avx2, x86::cmac2_avx2),
            #[cfg(target_arch = "x86_64")]
            Isa::Avx512 => (x86::cmac_avx512, x86::cmac2_avx512),
            #[cfg(not(target_arch = "x86_64"))]
            _ => return None,
        };
        Some(Self { isa, cmac, cmac2 })
    }

    /// Kernels for [`Isa::preferred`].
    pub fn preferred() -> Self {
        Self::new(Isa::preferred()).expect("preferred ISA is supported")
    }

    /// The instruction set of this table.
    pub fn isa(&self) -> Isa {
        self.isa
    }

    /// `acc += x · h` (split complex, all slices of equal length, a multiple of [`PAD`]).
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
        assert!(n % PAD == 0);
        assert!(acc_im.len() == n && x_re.len() == n && x_im.len() == n);
        assert!(h_re.len() == n && h_im.len() == n);
        // SAFETY: lengths checked above; `self.isa` was verified as supported in `new`; `acc`
        // is a unique borrow, so it cannot alias the shared inputs.
        unsafe {
            (self.cmac)(
                n,
                acc_re.as_mut_ptr(),
                acc_im.as_mut_ptr(),
                x_re.as_ptr(),
                x_im.as_ptr(),
                h_re.as_ptr(),
                h_im.as_ptr(),
            )
        }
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
        assert!(n % PAD == 0);
        assert!(acc_im.len() == n && x1_re.len() == n && x1_im.len() == n);
        assert!(x2_re.len() == n && x2_im.len() == n && h_re.len() == n && h_im.len() == n);
        // SAFETY: as in `cmac`.
        unsafe {
            (self.cmac2)(
                n,
                acc_re.as_mut_ptr(),
                acc_im.as_mut_ptr(),
                x1_re.as_ptr(),
                x1_im.as_ptr(),
                x2_re.as_ptr(),
                x2_im.as_ptr(),
                sign,
                h_re.as_ptr(),
                h_im.as_ptr(),
            )
        }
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

    /// Every SIMD variant agrees with the scalar reference to within a few ulp of the
    /// accumulated magnitude. Stated tolerance: |Δ| ≤ 1e-14 · (|acc| + Σ|x||h|) per bin, which
    /// covers FMA's single rounding versus scalar's two.
    #[test]
    fn simd_matches_scalar() {
        let n = padded(257);
        let reference = Kernels::new(Isa::Scalar).unwrap();
        for isa in Isa::ALL {
            let Some(k) = Kernels::new(isa) else { continue };
            for trial in 0..20u64 {
                let (xr, xi, x2r, x2i) =
                    (noise(trial, n), noise(trial + 100, n), noise(trial + 200, n), noise(trial + 300, n));
                let (hr, hi) = (noise(trial + 400, n), noise(trial + 500, n));
                let a0r = noise(trial + 600, n);
                let a0i = noise(trial + 700, n);
                let (mut ar, mut ai) = (a0r.clone(), a0i.clone());
                let (mut br, mut bi) = (a0r.clone(), a0i.clone());
                k.cmac(&mut ar, &mut ai, &xr, &xi, &hr, &hi);
                reference.cmac(&mut br, &mut bi, &xr, &xi, &hr, &hi);
                let (mut cr, mut ci) = (a0r.clone(), a0i.clone());
                let (mut dr, mut di) = (a0r.clone(), a0i.clone());
                k.cmac2(&mut cr, &mut ci, &xr, &xi, &x2r, &x2i, -1.0, &hr, &hi);
                reference.cmac2(&mut dr, &mut di, &xr, &xi, &x2r, &x2i, -1.0, &hr, &hi);
                for i in 0..n {
                    let scale = 1.0 + 4.0; // |acc| ≤ 1, |x·h| terms ≤ 1 each (x2 adds two more)
                    assert!((ar[i] - br[i]).abs() <= 1e-14 * scale, "{isa:?} cmac re");
                    assert!((ai[i] - bi[i]).abs() <= 1e-14 * scale, "{isa:?} cmac im");
                    assert!((cr[i] - dr[i]).abs() <= 1e-14 * scale * 2.0, "{isa:?} cmac2 re");
                    assert!((ci[i] - di[i]).abs() <= 1e-14 * scale * 2.0, "{isa:?} cmac2 im");
                }
            }
        }
    }
}
