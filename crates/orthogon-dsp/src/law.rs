//! The quadrature widening law: gains, effective width and the closed-form read-outs.

use std::f64::consts::FRAC_PI_2;

/// Width angle `θ = (π/2)·w` for a width `w ∈ [0, 1]`.
#[inline]
pub fn width_angle(width: f64) -> f64 {
    FRAC_PI_2 * width
}

/// Gains `(gM, gS)` with `gM = cos^λ(θ/2)` and `gS = gM·tan(θ/2)`.
///
/// For `λ = 0` this returns `gM = 1.0` exactly, which the exact mono fold-down relies on.
#[inline]
pub fn gains(theta: f64, lambda: f64) -> (f64, f64) {
    let half = 0.5 * theta;
    let gm = half.cos().powf(lambda);
    (gm, gm * half.tan())
}

/// Effective width `Θ(W)` for a focus weight `W ∈ [0, 1]`:
/// `tan(Θ/2) = gS·W / (1 + (gM − 1)·W)`.
pub fn effective_width(theta: f64, lambda: f64, w: f64) -> f64 {
    let (gm, gs) = gains(theta, lambda);
    2.0 * (gs * w / (1.0 + (gm - 1.0) * w)).atan()
}

/// Theoretical correlation `cos Θ` at focus weight `W` (`cos θ` for `W = 1`).
pub fn theoretical_correlation(theta: f64, lambda: f64, w: f64) -> f64 {
    effective_width(theta, lambda, w).cos()
}

/// Mono gain in dB where `W = 1`: `λ·20·log10 cos(θ/2)`.
pub fn mono_gain_db(theta: f64, lambda: f64) -> f64 {
    lambda * 20.0 * (0.5 * theta).cos().log10()
}

/// Stereo power gain in dB where `W = 1`: `−(1 − λ)·20·log10 cos(θ/2)`.
pub fn stereo_gain_db(theta: f64, lambda: f64) -> f64 {
    -(1.0 - lambda) * 20.0 * (0.5 * theta).cos().log10()
}

/// Mono and stereo power gains (dB) when the side path has amplitude `A_s(ω)` (e.g. the FIR
/// Hilbert amplitude) and the mid path amplitude `A_m(ω)` relative to the ideal law:
/// `|M| = A_m`, `|S| = gS·A_s` (focus off: `A_m = gM`). Used by the corrected verification.
pub fn realised_gains_db(mid_amplitude: f64, side_amplitude: f64) -> (f64, f64) {
    let m2 = mid_amplitude * mid_amplitude;
    let s2 = side_amplitude * side_amplitude;
    (10.0 * m2.log10(), 10.0 * (m2 + s2).log10())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn law_table_values() {
        let th = width_angle(1.0);
        assert_eq!(gains(th, 0.0).0, 1.0);
        assert!((mono_gain_db(th, 1.0) + 3.0103).abs() < 1e-4);
        assert!((stereo_gain_db(th, 0.0) - 3.0103).abs() < 1e-4);
        assert!((mono_gain_db(th, 0.5) + 1.5051).abs() < 1e-4);
        // Conservation: mono − stereo = 20 log cos(θ/2) for every λ.
        for lam in [0.0, 0.3, 0.5, 1.0] {
            let d = mono_gain_db(th, lam) - stereo_gain_db(th, lam);
            assert!((d - 20.0 * (0.5 * th).cos().log10()).abs() < 1e-12);
        }
        assert!(theoretical_correlation(th, 0.0, 1.0).abs() < 1e-15);
    }
}
