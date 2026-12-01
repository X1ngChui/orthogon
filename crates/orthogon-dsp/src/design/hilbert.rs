//! Kaiser-windowed Type-III Hilbert FIR: kernel, length rule and amplitude evaluation.

use super::kaiser::{kaiser_beta, kaiser_window};
use std::f64::consts::PI;

/// Amplitude tolerance of the FIR Hilbert transformer over `[fe, fs/2 − fe]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FirTolerance {
    /// 1 dB.
    Db1,
    /// 0.5 dB.
    Db0p5,
    /// 0.1 dB (default).
    Db0p1,
    /// 0.01 dB.
    Db0p01,
}

impl FirTolerance {
    /// All tolerances, coarsest first.
    pub const ALL: [FirTolerance; 4] = [Self::Db1, Self::Db0p5, Self::Db0p1, Self::Db0p01];

    /// Tolerance in dB.
    pub fn db(self) -> f64 {
        match self {
            Self::Db1 => 1.0,
            Self::Db0p5 => 0.5,
            Self::Db0p1 => 0.1,
            Self::Db0p01 => 0.01,
        }
    }

    /// Linear amplitude tolerance `δ_lin = 1 − 10^(−δ/20)`: the design target is `|A − 1| ≤ δ_lin`.
    pub fn linear(self) -> f64 {
        1.0 - 10f64.powf(-self.db() / 20.0)
    }

    /// Kaiser window parameter from Kaiser's rule with `A_δ = −20·log10(δ_lin)`.
    pub fn beta(self) -> f64 {
        kaiser_beta(-20.0 * self.linear().log10())
    }

    /// Calibrated length constant `c_δ` of the rule `D = ⌈c_δ·fs/fe⌉`.
    ///
    /// Each value is the smallest constant on a 1e-4 grid (starting from the value implied by
    /// the reference design at 48 kHz / 20 Hz) for which every design on the calibration grid
    /// (fs ∈ {44.1, 48, 88.2, 96, 176.4, 192} kHz × fe ∈ {5, 5.5, …, 60} Hz) meets the tolerance
    /// with a 0.5 % margin: `max|A − 1| ≤ 0.995·δ_lin`. Reproduce with
    /// `cargo run --release -p orthogon-tools -- calibrate-fir`; the test
    /// `fir_length_rule_meets_tolerance` re-checks random off-grid edges without the margin.
    pub fn length_constant(self) -> f64 {
        match self {
            Self::Db1 => 0.6510,
            Self::Db0p5 => 1.1012,
            Self::Db0p1 => 1.2241,
            Self::Db0p01 => 1.8125,
        }
    }
}

/// Parameters of one FIR Hilbert design.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HilbertDesign {
    /// Kernel length `N = 2D + 1`.
    pub n: usize,
    /// Centre tap / pure delay `D` in samples.
    pub d: usize,
    /// Kaiser window parameter.
    pub beta: f64,
}

impl HilbertDesign {
    /// Design for sample rate `fs`, accuracy edge `fe` and tolerance `tol` using the calibrated
    /// length rule `D = ⌈c_δ·fs/fe⌉`.
    pub fn new(fs: f64, fe: f64, tol: FirTolerance) -> Self {
        Self::with_constant(fs, fe, tol, tol.length_constant())
    }

    /// Same as [`HilbertDesign::new`] with an explicit length constant (used by calibration).
    pub fn with_constant(fs: f64, fe: f64, tol: FirTolerance, c: f64) -> Self {
        assert!(fs > 0.0 && fe > 0.0 && fe < fs / 4.0);
        let d = (c * fs / fe).ceil() as usize;
        Self {
            n: 2 * d + 1,
            d,
            beta: tol.beta(),
        }
    }

    /// Design with an explicit length.
    pub fn with_length(n: usize, beta: f64) -> Self {
        assert!(n % 2 == 1, "Type-III kernels have odd length");
        Self {
            n,
            d: (n - 1) / 2,
            beta,
        }
    }

    /// Kernel taps `h_N[n] = w_β[n]·h[n − D]` with `h[k] = 2/(πk)` for odd `k`, 0 otherwise.
    ///
    /// The result is exactly antisymmetric about `D`: `h[D+k] == −h[D−k]` bit for bit.
    pub fn taps(&self) -> Vec<f64> {
        let w = kaiser_window(self.n, self.beta);
        let d = self.d as isize;
        (0..self.n as isize)
            .map(|i| {
                let k = i - d;
                if k % 2 == 0 {
                    0.0
                } else {
                    w[i as usize] * (2.0 / (PI * k as f64))
                }
            })
            .collect()
    }
}

/// Real amplitude `A(ω)` of an antisymmetric kernel about `D`, defined by
/// `H(ω) = −j·e^{−jωD}·A(ω)`: `A(ω) = 2·Σ_{k=1..D} h[D+k]·sin(ωk)`.
pub fn antisymmetric_amplitude(h: &[f64], omega: f64) -> f64 {
    let d = (h.len() - 1) / 2;
    2.0 * (1..=d)
        .map(|k| h[d + k] * (omega * k as f64).sin())
        .sum::<f64>()
}

/// Real amplitude `α(ω)` of a symmetric kernel about `D`, defined by `H(ω) = e^{−jωD}·α(ω)`:
/// `α(ω) = h[D] + 2·Σ_{k=1..D} h[D+k]·cos(ωk)`.
pub fn symmetric_amplitude(h: &[f64], omega: f64) -> f64 {
    let d = (h.len() - 1) / 2;
    h[d] + 2.0
        * (1..=d)
            .map(|k| h[d + k] * (omega * k as f64).cos())
            .sum::<f64>()
}

/// Worst amplitude error `max |A(ω) − 1|` of an antisymmetric kernel over `[fe, fs/2 − fe]`,
/// with the frequency where it occurs.
///
/// `A` is first evaluated on an FFT grid with at least 32 points per ripple period
/// (`L ≥ 32N`); every local maximum of `|A − 1|` above half the grid maximum is then refined by
/// direct summation on a 64-point sub-grid spanning ±1 bin, so peaks between grid points are
/// not missed. Only `[fe, fs/4]` is scanned: a Type-III kernel has zero even taps, so
/// `A(π − ω) = A(ω)`. Design-time only (allocates and plans an FFT).
pub fn max_amplitude_error(h: &[f64], fs: f64, fe: f64) -> (f64, f64) {
    let n = h.len();
    let d = (n - 1) / 2;
    let l = (32 * n).next_power_of_two().max(1 << 20);
    let mut planner = realfft::RealFftPlanner::<f64>::new();
    let fft = planner.plan_fft_forward(l);
    let mut buf = vec![0.0; l];
    buf[..n].copy_from_slice(h);
    let mut spec = fft.make_output_vec();
    fft.process(&mut buf, &mut spec).expect("FFT");
    let df = fs / l as f64;
    let k0 = (fe / df).ceil() as usize;
    let k1 = l / 4;
    // A(ω) = Re(j·H(ω)·e^{jωD}).
    let amp = |k: usize| {
        let w = 2.0 * PI * k as f64 / l as f64;
        let (s, c) = (w * d as f64).sin_cos();
        let z = spec[k];
        // j·(re + j im)·(c + j s) → real part = −(re·s + im·c)
        -(z.re * s + z.im * c)
    };
    let err: Vec<f64> = (k0..=k1).map(|k| (amp(k) - 1.0).abs()).collect();
    let grid_max = err.iter().cloned().fold(0.0, f64::max);
    let mut best = (0.0f64, fe);
    for i in 0..err.len() {
        let left = if i > 0 { err[i - 1] } else { 0.0 };
        let right = if i + 1 < err.len() { err[i + 1] } else { 0.0 };
        if err[i] < 0.5 * grid_max || err[i] < left || err[i] < right {
            continue;
        }
        let kc = (k0 + i) as f64;
        for j in 0..=64 {
            let k = kc - 1.0 + 2.0 * j as f64 / 64.0;
            let f = (k * df).max(fe);
            let e = (antisymmetric_amplitude(h, 2.0 * PI * f / fs) - 1.0).abs();
            if e > best.0 {
                best = (e, f);
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kernel_is_exactly_antisymmetric_with_zero_even_taps() {
        let des = HilbertDesign::with_length(5871, FirTolerance::Db0p1.beta());
        let h = des.taps();
        let d = des.d;
        assert_eq!(h[d], 0.0);
        for k in 1..=d {
            assert!(h[d + k] == -h[d - k], "tap {k}");
            if k % 2 == 0 {
                assert_eq!(h[d + k], 0.0);
            }
        }
    }

    #[test]
    fn reference_design_point_reproduces_table1() {
        // Table 1 of the original specification: fs = 48 kHz, fe = 20 Hz.
        for (tol, n) in [
            (FirTolerance::Db1, 3123),
            (FirTolerance::Db0p5, 5279),
            (FirTolerance::Db0p1, 5871),
            (FirTolerance::Db0p01, 8695),
        ] {
            let des = HilbertDesign::new(48_000.0, 20.0, tol);
            // The calibrated constant (with its 0.5 % margin) lengthens the reference kernel by
            // a few taps; it never shortens it.
            assert!(des.n >= n, "{tol:?}: {} < {n}", des.n);
            assert!(des.n <= n + 10, "{tol:?}: {} ≫ {n}", des.n);
        }
    }
}
