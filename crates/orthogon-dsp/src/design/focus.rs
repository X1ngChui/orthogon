//! Focus profile: Linkwitz–Riley magnitude shape `W(ω)`, its closed-form peak and its
//! normalisation, plus the zero-phase FIR focus kernels `a` and `b` of the linear-phase engine.

use super::kaiser::kaiser_window;
use realfft::RealFftPlanner;
use realfft::num_complex::Complex;
use std::f64::consts::PI;

/// Focus slope.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FocusSlope {
    /// 12 dB/oct: second-order Linkwitz–Riley (`p = 1`).
    Db12,
    /// 24 dB/oct: fourth-order Linkwitz–Riley (`p = 2`, default).
    Db24,
}

impl FocusSlope {
    /// Order parameter `p` of `W = Ω^{2p}/(1+Ω^{2p}) · 1/(1+Ω^{2p})`.
    pub fn p(self) -> i32 {
        match self {
            Self::Db12 => 1,
            Self::Db24 => 2,
        }
    }
}

/// Smallest allowed ratio `f_H / f_L` when both edges are on. Bands narrower than one octave
/// would need a normalisation gain above `(1 + 2^{-p})^2` and amplify the FIR kernels' design
/// error by the same factor; the design clamps `f_H` up to `MIN_EDGE_RATIO · f_L`.
pub const MIN_EDGE_RATIO: f64 = 2.0;

/// Focus band specification. `None` disables an edge; both `None` means focus off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FocusSpec {
    /// Low edge `f_L` in Hz (Linkwitz–Riley high-pass), or `None`.
    pub low_hz: Option<f64>,
    /// High edge `f_H` in Hz (Linkwitz–Riley low-pass), or `None`.
    pub high_hz: Option<f64>,
    /// Slope of both edges.
    pub slope: FocusSlope,
}

/// Peak of the (unnormalised) focus shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FocusPeak {
    /// Frequency of the maximum in Hz (`0` or `fs/2` when only one edge is on).
    pub freq_hz: f64,
    /// Maximum value `W_max ∈ (0, 1]` (its supremum when only one edge is on).
    pub value: f64,
}

/// Bilinear-warped frequency `tan(π f / fs)`.
#[inline]
fn warp(f: f64, fs: f64) -> f64 {
    (PI * f / fs).tan()
}

impl FocusSpec {
    /// Focus disabled.
    pub const OFF: FocusSpec = FocusSpec {
        low_hz: None,
        high_hz: None,
        slope: FocusSlope::Db24,
    };

    /// Whether any edge is on.
    pub fn is_on(&self) -> bool {
        self.low_hz.is_some() || self.high_hz.is_some()
    }

    /// The edges actually used by the design: `f_H` is raised to at least `MIN_EDGE_RATIO·f_L`.
    pub fn effective(&self) -> FocusSpec {
        match (self.low_hz, self.high_hz) {
            (Some(l), Some(h)) if h < MIN_EDGE_RATIO * l => FocusSpec {
                high_hz: Some(MIN_EDGE_RATIO * l),
                ..*self
            },
            _ => *self,
        }
    }

    /// Unnormalised shape `W(f) = W_L(f)·W_H(f)` with
    /// `W_L = Ω_L^{2p}/(1+Ω_L^{2p})`, `W_H = 1/(1+Ω_H^{2p})`, `Ω_• = tan(πf/fs)/tan(πf_•/fs)`.
    /// Uses the edges as given (call [`FocusSpec::effective`] first for the design edges).
    pub fn shape(&self, f: f64, fs: f64) -> f64 {
        let p = self.slope.p();
        let t = warp(f.clamp(0.0, fs / 2.0), fs);
        let mut w = 1.0;
        if let Some(fl) = self.low_hz {
            let o = (t / warp(fl, fs)).powi(2 * p);
            w *= if o.is_finite() { o / (1.0 + o) } else { 1.0 };
        }
        if let Some(fh) = self.high_hz {
            let o = (t / warp(fh, fs)).powi(2 * p);
            w *= if o.is_finite() { 1.0 / (1.0 + o) } else { 0.0 };
        }
        w
    }

    /// Closed-form peak of [`FocusSpec::shape`]. With both edges on, `ln W` is a sum of two
    /// concave functions of `u = ln tan(πf/fs)`; it is maximal where `W_L = W_H`, i.e. at
    /// `tan(πf*/fs) = sqrt(tan(πf_L/fs)·tan(πf_H/fs))`, with `W_max = (R^p/(1+R^p))²`,
    /// `R = tan(πf_H/fs)/tan(πf_L/fs)`.
    pub fn peak(&self, fs: f64) -> FocusPeak {
        let p = self.slope.p();
        match (self.low_hz, self.high_hz) {
            (Some(fl), Some(fh)) => {
                let (tl, th) = (warp(fl, fs), warp(fh, fs));
                let r = (th / tl).powi(p);
                let v = r / (1.0 + r);
                FocusPeak {
                    freq_hz: fs / PI * (tl * th).sqrt().atan(),
                    value: v * v,
                }
            }
            (Some(_), None) => FocusPeak {
                freq_hz: fs / 2.0,
                value: 1.0,
            },
            (None, Some(_)) => FocusPeak {
                freq_hz: 0.0,
                value: 1.0,
            },
            (None, None) => FocusPeak {
                freq_hz: 0.0,
                value: 1.0,
            },
        }
    }

    /// Normalised profile `W̃ = W / W_max ∈ [0, 1]` of the effective edges: exactly 1 at the
    /// peak, so full width reaches exactly 90° there.
    pub fn normalised(&self, f: f64, fs: f64) -> f64 {
        let e = self.effective();
        e.shape(f, fs) / e.peak(fs).value
    }
}

/// Zero-phase focus kernels of the linear-phase engine.
#[derive(Clone, Debug)]
pub struct FocusKernels {
    /// Symmetric kernel approximating `W̃` (amplitude `α_a ≈ W̃`).
    pub a: Vec<f64>,
    /// Antisymmetric kernel approximating `𝓗·W̃` (amplitude `A_b ≈ W̃`).
    pub b: Vec<f64>,
    /// Peak of the unnormalised shape used for the normalisation.
    pub peak: FocusPeak,
}

/// Designs `a` and `b` of length `n` (odd) by frequency sampling: sample `W̃` on an FFT grid of
/// size `L_f = 2^⌈log2(8n)⌉`, inverse-transform `W̃` and `−j·sgn(ω)·W̃`, centre circularly at
/// `D`, and apply the Kaiser window `w_β`. The window is exactly symmetric, and the centred
/// IDFTs are symmetric / antisymmetric up to rounding; the taps are then symmetrised exactly so
/// that the engine's exactness theorem holds bit for bit.
pub fn focus_kernels(spec: &FocusSpec, fs: f64, n: usize, beta: f64) -> FocusKernels {
    assert!(n % 2 == 1 && spec.is_on());
    let spec = spec.effective();
    let peak = spec.peak(fs);
    let d = (n - 1) / 2;
    let lf = (8 * n).next_power_of_two();
    let half = lf / 2;
    let mut planner = RealFftPlanner::<f64>::new();
    let inv = planner.plan_fft_inverse(lf);

    let w_tilde: Vec<f64> = (0..=half)
        .map(|k| {
            let f = k as f64 * fs / lf as f64;
            spec.shape(f, fs) / peak.value
        })
        .collect();

    let mut spec_a: Vec<Complex<f64>> = w_tilde.iter().map(|&w| Complex::new(w, 0.0)).collect();
    if spec.low_hz.is_some() {
        spec_a[0] = Complex::new(0.0, 0.0);
    }
    let mut spec_b: Vec<Complex<f64>> = w_tilde.iter().map(|&w| Complex::new(0.0, -w)).collect();
    spec_b[0] = Complex::new(0.0, 0.0);
    spec_b[half] = Complex::new(0.0, 0.0);
    spec_a[half].im = 0.0;

    let mut ta = vec![0.0; lf];
    let mut tb = vec![0.0; lf];
    let mut scratch = inv.make_scratch_vec();
    inv.process_with_scratch(&mut spec_a, &mut ta, &mut scratch)
        .expect("inverse FFT (a)");
    inv.process_with_scratch(&mut spec_b, &mut tb, &mut scratch)
        .expect("inverse FFT (b)");

    let win = kaiser_window(n, beta);
    let scale = 1.0 / lf as f64;
    let mut a = vec![0.0; n];
    let mut b = vec![0.0; n];
    for i in 0..n {
        let idx = (i + lf - d) % lf;
        a[i] = ta[idx] * scale * win[i];
        b[i] = tb[idx] * scale * win[i];
    }
    // Exact (anti)symmetrisation: averages pairs, which only removes O(ε) rounding asymmetry.
    for k in 1..=d {
        let s = 0.5 * (a[d + k] + a[d - k]);
        a[d + k] = s;
        a[d - k] = s;
        let t = 0.5 * (b[d + k] - b[d - k]);
        b[d + k] = t;
        b[d - k] = -t;
    }
    b[d] = 0.0;
    FocusKernels { a, b, peak }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::design::hilbert::{antisymmetric_amplitude, symmetric_amplitude};

    const FS: f64 = 48_000.0;

    fn spec(slope: FocusSlope) -> FocusSpec {
        FocusSpec {
            low_hz: Some(30.0),
            high_hz: Some(250.0),
            slope,
        }
    }

    #[test]
    fn closed_form_peak_matches_dense_search() {
        for slope in [FocusSlope::Db12, FocusSlope::Db24] {
            let s = spec(slope);
            let pk = s.peak(FS);
            let mut best = (0.0, 0.0);
            let mut f = 1.0;
            while f < 2000.0 {
                let w = s.shape(f, FS);
                if w > best.1 {
                    best = (f, w);
                }
                f *= 1.0001;
            }
            assert!((pk.value - best.1).abs() < 1e-9, "{slope:?}");
            assert!((pk.freq_hz / best.0 - 1.0).abs() < 2e-4, "{slope:?}");
        }
        // Values quoted in the planning review: 0.9718 (LR4) and 0.7972 (LR2).
        assert!((spec(FocusSlope::Db24).peak(FS).value - 0.9718).abs() < 1e-4);
        assert!((spec(FocusSlope::Db12).peak(FS).value - 0.7972).abs() < 1e-4);
    }

    #[test]
    fn normalised_profile_reaches_one_at_peak() {
        let s = spec(FocusSlope::Db12);
        let pk = s.peak(FS);
        assert!((s.normalised(pk.freq_hz, FS) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn focus_kernels_are_exactly_symmetric_and_accurate() {
        let n = 5871;
        let beta = 3.255;
        let k = focus_kernels(&spec(FocusSlope::Db24), FS, n, beta);
        let d = (n - 1) / 2;
        for j in 1..=d {
            assert_eq!(k.a[d + j].to_bits(), k.a[d - j].to_bits());
            assert_eq!(k.b[d + j].to_bits(), (-k.b[d - j]).to_bits());
        }
        // Accuracy against the normalised target, cf. the spec's 0.022 (unnormalised).
        let mut worst: f64 = 0.0;
        let mut f = 10.0;
        while f < 1000.0 {
            let w = 2.0 * PI * f / FS;
            let target = spec(FocusSlope::Db24).normalised(f, FS);
            worst = worst.max((symmetric_amplitude(&k.a, w) - target).abs());
            worst = worst.max((antisymmetric_amplitude(&k.b, w) - target).abs());
            f *= 1.01;
        }
        assert!(worst < 0.022 / 0.9718 + 1e-3, "worst |A − W̃| = {worst}");
    }
}
