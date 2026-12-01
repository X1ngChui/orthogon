//! Test-matrix row 2: zero inter-channel level difference of the linear-phase engine
//! (FIR exactness theorem (i)).
//!
//! Criterion: `|ILD(ω)| ≤ 1e-4 dB` at every frequency, for every parameter combination with
//! φ0 = 0 (the theorem's hypothesis). The per-frequency ILD of the (static, LTI) processor is
//! measured from its left/right impulse responses, which characterise it at every frequency.

mod common;

use common::verify::Row;
use common::*;
use orthogon_dsp::design::FirTolerance;
use orthogon_dsp::simd::Kernels;
use orthogon_dsp::{Monitor, Source};

#[test]
fn row02_fir_ild() {
    let mut row = Row::new(
        2,
        "row02_fir_ild",
        "FIR",
        "FIR exactness (i)",
        "φ0 = 0; θ ∈ {0, 30, 60, 90}°, λ ∈ {0, ½, 1}, σ = ±1, focus off / LR4 / LR2 / low-only / \
         high-only, tolerance 0.1 and 0.01 dB, fe = 20 Hz; ILD from the FFT of the L/R impulse \
         responses (all bins in (0, fs/2))",
        "max_ω |ILD(ω)| ≤ 1e-4 dB",
        "dB",
    );
    let simd = Kernels::detect();
    for tol in [FirTolerance::Db0p1, FirTolerance::Db0p01] {
        for (fname, focus) in focus_cases() {
            let set = kernel_set(FS, 20.0, tol, focus);
            let len = set.latency() + set.hilbert.n + B;
            let nfft = (4 * len).next_power_of_two();
            let mut imp = vec![0.0; len];
            imp[0] = 1.0;
            for theta_deg in [0.0f64, 30.0, 60.0, 90.0] {
                for lambda in [0.0, 0.5, 1.0] {
                    for sigma in [-1.0, 1.0] {
                        let g = Trajectories::constant(
                            len,
                            theta_deg.to_radians(),
                            lambda,
                            0.0,
                            sigma,
                            0.0,
                        );
                        let (l, r) = run_engine(
                            set.clone(),
                            simd,
                            Source::Mid,
                            Monitor::Stereo,
                            &imp,
                            &imp,
                            &g,
                        );
                        let (sl, sr) = (spectrum(&l, nfft), spectrum(&r, nfft));
                        let worst = (1..nfft / 2)
                            .map(|k| (20.0 * (sl[k].norm() / sr[k].norm()).log10()).abs())
                            .fold(0.0f64, f64::max);
                        row.case(
                            format!(
                                "tol {} dB, {fname}, θ = {theta_deg}°, λ = {lambda}, σ = {sigma}",
                                tol.db()
                            ),
                            worst,
                            1e-4,
                        );
                    }
                }
            }
        }
    }
    row.finish();
}
