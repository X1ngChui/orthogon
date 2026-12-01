//! Test-matrix row 6: level-difference bound of the zero-latency engine with a Linkwitz–Riley
//! focus profile (proposition "Level-difference bound", theorem "Quadrature with a
//! Linkwitz–Riley focus"; criterion restated on `[fe, fs/2 − fe]`, decisions.md T3).
//!
//! The processor with constant gains is LTI; its per-frequency ILD is measured from the FFT of
//! its left/right impulse responses (length: the reported tail, after which the response has
//! decayed by 120 dB). Values below `fe` are recorded in the case description, not failed.

mod common;

use common::verify::Row;
use common::*;
use orthogon_dsp::simd::Kernels;
use orthogon_dsp::{IirOrder, Monitor, Source};

/// ILD in dB at every FFT bin of the impulse responses.
fn ild_db(l: &[f64], r: &[f64], nfft: usize) -> Vec<f64> {
    let (sl, sr) = (spectrum(l, nfft), spectrum(r, nfft));
    (0..=nfft / 2)
        .map(|k| 20.0 * (sl[k].norm() / sr[k].norm()).log10())
        .collect()
}

#[test]
fn row06_iir_ild() {
    let mut row = Row::new(
        6,
        "row06_iir_ild",
        "IIR",
        "Level-difference bound with a Linkwitz–Riley focus",
        "θ = 90°, φ0 = 0, σ = −1, λ ∈ {0, 1}; focus off (guard only), LR4/LR2 30–250 Hz, \
         low-only, high-only; automatic order and n = 12; fe ∈ {5, 10, 20, 30} Hz at 48 kHz, \
         fe ∈ {10, 20} Hz at 44.1, 96 and 192 kHz; ILD from the FFT of the L/R impulse responses \
         on [fe, fs/2 − fe]",
        "max |ILD| ≤ bound(ε) + 1e-3 dB",
        "dB",
    );
    let simd = Kernels::detect();
    let mut grid: Vec<(f64, f64)> = [5.0, 10.0, 20.0, 30.0]
        .iter()
        .map(|&fe| (48_000.0, fe))
        .collect();
    for fs in [44_100.0, 96_000.0, 192_000.0] {
        grid.push((fs, 10.0));
        grid.push((fs, 20.0));
    }
    for (fs, fe) in grid {
        for order in [IirOrder::Auto, IirOrder::Fixed(12)] {
            for (fname, focus) in focus_cases() {
                let set = iir_set(fs, fe, order, focus);
                let len = set.tail();
                let nfft = (2 * len).next_power_of_two();
                let bound = set.pair.ild_bound_db();
                let mut imp = vec![0.0; len];
                imp[0] = 1.0;
                for lambda in [0.0, 1.0] {
                    let g = Trajectories::constant(
                        len,
                        std::f64::consts::FRAC_PI_2,
                        lambda,
                        0.0,
                        -1.0,
                        0.0,
                    );
                    let (l, r) = run_iir(
                        set.clone(),
                        simd,
                        Source::Mid,
                        Monitor::Stereo,
                        &imp,
                        &imp,
                        &g,
                    );
                    let ild = ild_db(&l, &r, nfft);
                    // Bins inside [fe, fs/2 − fe] only (edges rounded inwards).
                    let pos = |f: f64| f * nfft as f64 / fs;
                    let (lo, hi) = (pos(fe).ceil() as usize, pos(fs / 2.0 - fe).floor() as usize);
                    let worst = ild[lo..=hi].iter().fold(0.0f64, |m, v| m.max(v.abs()));
                    let below = ild[1..lo].iter().fold(0.0f64, |m, v| m.max(v.abs()));
                    row.case(
                        format!(
                            "{} kHz, fe {fe} Hz, n {} ({order:?}), {fname}, λ = {lambda}: bound \
                             {bound:.4} dB; below fe {below:.3} dB (recorded)",
                            fs / 1000.0,
                            set.order()
                        ),
                        worst,
                        bound + 1e-3,
                    );
                }
            }
        }
    }
    row.finish();
}
