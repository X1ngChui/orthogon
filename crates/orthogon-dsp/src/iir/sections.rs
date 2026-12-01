//! Linkwitz–Riley sections and the zero-latency engine's focus profile (design document,
//! lemma "Linkwitz–Riley in-phase identities", theorem "Quadrature with a Linkwitz–Riley focus"
//! and decision "The infrasonic guard").
//!
//! All filters are cascades of first- and second-order sections obtained with the bilinear
//! transform (prewarped at the edge): products are never expanded into higher-order
//! polynomials, which is ill-conditioned at low frequencies.

use crate::design::{FocusSlope, FocusSpec};
use realfft::num_complex::Complex;
use std::f64::consts::{PI, SQRT_2};

/// A biquad `(b0 + b1 z⁻¹ + b2 z⁻²) / (1 + a1 z⁻¹ + a2 z⁻²)`; first-order sections have
/// `b2 = a2 = 0`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Biquad {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl Biquad {
    /// `H(z) = 1`.
    pub const IDENTITY: Biquad = Biquad {
        b0: 1.0,
        b1: 0.0,
        b2: 0.0,
        a1: 0.0,
        a2: 0.0,
    };

    fn butter2(fc: f64, fs: f64) -> (f64, f64, f64) {
        let k = (PI * fc / fs).tan();
        let norm = 1.0 / (1.0 + SQRT_2 * k + k * k);
        (
            k,
            2.0 * (k * k - 1.0) * norm,
            (1.0 - SQRT_2 * k + k * k) * norm,
        )
    }

    /// Second-order Butterworth low-pass at `fc`. The numerator gain is taken from the rounded
    /// denominator, `b0 = (1 + a1 + a2)/4`, so the DC gain is exactly 1: at low `fc/fs`,
    /// `1 + a1 + a2 ≈ 4·tan²(π·fc/fs)` is tiny and the textbook `b0` would leave a DC gain error
    /// of order `ε_mach·(fs/fc)²` (1e-9 at 15 Hz, 192 kHz), which breaks `LP + HP = P` by as
    /// much.
    pub fn butter2_lowpass(fc: f64, fs: f64) -> Self {
        let (_, a1, a2) = Self::butter2(fc, fs);
        let b0 = ((1.0 + a1) + a2) / 4.0;
        Self {
            b0,
            b1: 2.0 * b0,
            b2: b0,
            a1,
            a2,
        }
    }

    /// Second-order Butterworth high-pass at `fc`.
    pub fn butter2_highpass(fc: f64, fs: f64) -> Self {
        let (k, a1, a2) = Self::butter2(fc, fs);
        let b0 = 1.0 / (1.0 + SQRT_2 * k + k * k);
        Self {
            b0,
            b1: -2.0 * b0,
            b2: b0,
            a1,
            a2,
        }
    }

    /// The all-pass `Ξ(−s)/Ξ(s)` of the fourth-order Linkwitz–Riley pair at `fc` (numerator =
    /// reversed Butterworth denominator).
    pub fn allpass2(fc: f64, fs: f64) -> Self {
        let (_, a1, a2) = Self::butter2(fc, fs);
        Self {
            b0: a2,
            b1: a1,
            b2: 1.0,
            a1,
            a2,
        }
    }

    /// First-order Butterworth low-pass at `fc`, with exact unit DC gain (`b0 = (1 + a1)/2`,
    /// as for [`Biquad::butter2_lowpass`]).
    pub fn butter1_lowpass(fc: f64, fs: f64) -> Self {
        let k = (PI * fc / fs).tan();
        let a1 = (k - 1.0) / (k + 1.0);
        let b0 = (1.0 + a1) / 2.0;
        Self {
            b0,
            b1: b0,
            b2: 0.0,
            a1,
            a2: 0.0,
        }
    }

    /// First-order Butterworth high-pass at `fc`.
    pub fn butter1_highpass(fc: f64, fs: f64) -> Self {
        let k = (PI * fc / fs).tan();
        Self {
            b0: 1.0 / (1.0 + k),
            b1: -1.0 / (1.0 + k),
            b2: 0.0,
            a1: (k - 1.0) / (k + 1.0),
            a2: 0.0,
        }
    }

    /// The first-order all-pass `(1 − s)/(1 + s)` of the second-order Linkwitz–Riley pair.
    pub fn allpass1(fc: f64, fs: f64) -> Self {
        let k = (PI * fc / fs).tan();
        let a1 = (k - 1.0) / (k + 1.0);
        Self {
            b0: a1,
            b1: 1.0,
            b2: 0.0,
            a1,
            a2: 0.0,
        }
    }

    /// The section with its numerator scaled by `g`.
    pub fn scaled(self, g: f64) -> Self {
        Self {
            b0: g * self.b0,
            b1: g * self.b1,
            b2: g * self.b2,
            ..self
        }
    }

    /// Frequency response at normalised angular frequency `w` (radians/sample).
    ///
    /// Evaluated as an expansion about `z = 1`: with `d = e^{−jw} − 1 = −2·sin²(w/2) − j·sin w`,
    /// `c0 + c1 z⁻¹ + c2 z⁻² = (c0 + c1 + c2) + d·((c1 + 2c2) + c2·d)`. For low-frequency
    /// sections (`a1 ≈ −2`, `a2 ≈ 1`) the sums are exact or nearly so, and the response keeps full
    /// relative precision near DC, where the direct polynomial form cancels.
    pub fn response(&self, w: f64) -> Complex<f64> {
        let h = (0.5 * w).sin();
        let d = Complex::new(-2.0 * h * h, -w.sin());
        let poly = |c0: f64, c1: f64, c2: f64| d * ((c1 + 2.0 * c2) + d * c2) + ((c0 + c1) + c2);
        poly(self.b0, self.b1, self.b2) / poly(1.0, self.a1, self.a2)
    }

    /// Largest pole radius.
    pub fn pole_radius(&self) -> f64 {
        let disc = self.a1 * self.a1 - 4.0 * self.a2;
        if disc < 0.0 {
            self.a2.sqrt()
        } else {
            let r = disc.sqrt();
            ((-self.a1 + r) / 2.0)
                .abs()
                .max(((-self.a1 - r) / 2.0).abs())
        }
    }

    /// Coefficients as `[b0, b1, b2, a1, a2]`.
    pub fn coeffs(&self) -> [f64; 5] {
        [self.b0, self.b1, self.b2, self.a1, self.a2]
    }
}

/// Fourth-order Linkwitz–Riley responses `(LP, HP, P)` at `fc` from the cascaded sections.
pub fn lr4_response(fc: f64, fs: f64, w: f64) -> [Complex<f64>; 3] {
    let lp = Biquad::butter2_lowpass(fc, fs).response(w);
    let hp = Biquad::butter2_highpass(fc, fs).response(w);
    [lp * lp, hp * hp, Biquad::allpass2(fc, fs).response(w)]
}

/// Second-order Linkwitz–Riley responses `(LP, HP, P)` at `fc` from the cascaded sections.
pub fn lr2_response(fc: f64, fs: f64, w: f64) -> [Complex<f64>; 3] {
    let lp = Biquad::butter1_lowpass(fc, fs).response(w);
    let hp = Biquad::butter1_highpass(fc, fs).response(w);
    [lp * lp, hp * hp, Biquad::allpass1(fc, fs).response(w)]
}

/// Sections of the focus filter `Q` (high-pass at the low edge, low-pass at the high edge,
/// guard high-pass at `fe`; unused ones are identities).
pub const Q_SECTIONS: usize = 6;
/// Sections of the matching all-pass `P_f = P_L·P_H·P_guard`.
pub const P_SECTIONS: usize = 3;

/// The zero-latency engine's focus profile `W̃ = W_guard·W_L·W_H / W_max`, realised as
/// `Q = W̃·P_f` (in phase with the all-pass `P_f`; Linkwitz-Riley identities).
#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    /// Focus filter sections (the first carries the sign `s_p` and the factor `1/W_max`).
    pub q: [Biquad; Q_SECTIONS],
    /// All-pass sections.
    pub p: [Biquad; P_SECTIONS],
    /// Peak of the unnormalised profile.
    pub w_max: f64,
    /// Frequency of the peak in Hz, `None` when the profile rises towards Nyquist (no high edge).
    pub peak_hz: Option<f64>,
    /// The focus band actually used (edges after the `f_H ≥ 2 f_L` rule).
    pub focus: FocusSpec,
    /// Guard edge in Hz (the accuracy edge `fe`).
    pub guard_hz: f64,
}

impl Profile {
    /// Designs the profile for a focus band and the infrasonic guard at `guard_hz`.
    pub fn design(focus: &FocusSpec, guard_hz: f64, fs: f64) -> Self {
        let focus = focus.effective();
        let mut q = [Biquad::IDENTITY; Q_SECTIONS];
        let mut p = [Biquad::IDENTITY; P_SECTIONS];
        let mut sign = 1.0;
        if let Some(fl) = focus.low_hz {
            match focus.slope {
                FocusSlope::Db24 => {
                    q[0] = Biquad::butter2_highpass(fl, fs);
                    q[1] = q[0];
                    p[0] = Biquad::allpass2(fl, fs);
                }
                FocusSlope::Db12 => {
                    // The in-phase second-order high-pass is −HP (Linkwitz-Riley identities).
                    q[0] = Biquad::butter1_highpass(fl, fs);
                    q[1] = q[0];
                    p[0] = Biquad::allpass1(fl, fs);
                    sign = -1.0;
                }
            }
        }
        if let Some(fh) = focus.high_hz {
            match focus.slope {
                FocusSlope::Db24 => {
                    q[2] = Biquad::butter2_lowpass(fh, fs);
                    q[3] = q[2];
                    p[1] = Biquad::allpass2(fh, fs);
                }
                FocusSlope::Db12 => {
                    q[2] = Biquad::butter1_lowpass(fh, fs);
                    q[3] = q[2];
                    p[1] = Biquad::allpass1(fh, fs);
                }
            }
        }
        q[4] = Biquad::butter2_highpass(guard_hz, fs);
        q[5] = q[4];
        p[2] = Biquad::allpass2(guard_hz, fs);

        let (w_max, peak_hz) = Self::peak(&focus, guard_hz, fs);
        q[0] = q[0].scaled(sign / w_max);
        Self {
            q,
            p,
            w_max,
            peak_hz,
            focus,
            guard_hz,
        }
    }

    /// Unnormalised profile `W_guard·W_L·W_H` at `f`.
    pub fn shape(focus: &FocusSpec, guard_hz: f64, f: f64, fs: f64) -> f64 {
        let guard = FocusSpec {
            low_hz: Some(guard_hz),
            high_hz: None,
            slope: FocusSlope::Db24,
        };
        guard.shape(f, fs) * focus.shape(f, fs)
    }

    /// Normalised profile `W̃` at `f` (1 at the peak).
    pub fn normalised(&self, f: f64, fs: f64) -> f64 {
        Self::shape(&self.focus, self.guard_hz, f, fs) / self.w_max
    }

    /// Peak of the profile. Without a high edge it rises towards Nyquist (supremum 1). With a
    /// high edge, `ln W` is a sum of concave functions of `u = ln tan(πf/fs)`, so the profile is
    /// unimodal and golden-section search on `u` finds the maximum.
    fn peak(focus: &FocusSpec, guard_hz: f64, fs: f64) -> (f64, Option<f64>) {
        if focus.high_hz.is_none() {
            return (1.0, None);
        }
        let f_of = |u: f64| fs / PI * u.exp().atan();
        let w_of = |u: f64| Self::shape(focus, guard_hz, f_of(u), fs);
        let (mut a, mut b) = ((PI * 1e-3 / fs).tan().ln(), (PI * 0.499).tan().ln());
        let g = (5f64.sqrt() - 1.0) / 2.0;
        let (mut x1, mut x2) = (b - g * (b - a), a + g * (b - a));
        let (mut f1, mut f2) = (w_of(x1), w_of(x2));
        while b - a > 1e-12 {
            if f1 < f2 {
                a = x1;
                x1 = x2;
                f1 = f2;
                x2 = a + g * (b - a);
                f2 = w_of(x2);
            } else {
                b = x2;
                x2 = x1;
                f2 = f1;
                x1 = b - g * (b - a);
                f1 = w_of(x1);
            }
        }
        let u = 0.5 * (a + b);
        (w_of(u), Some(f_of(u)))
    }

    /// Largest pole radius of all sections.
    pub fn max_pole_radius(&self) -> f64 {
        self.q
            .iter()
            .chain(&self.p)
            .fold(0.0f64, |m, s| m.max(s.pole_radius()))
    }
}
