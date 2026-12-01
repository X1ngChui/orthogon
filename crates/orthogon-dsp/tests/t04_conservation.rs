//! Test-matrix rows 4 and 10: mono/stereo level conservation and per-channel peak level
//! (conservation theorem; peaks proposition (i)).
//!
//! Criteria (±0.01 dB):
//! * row 4: in-band sine, mono gain and stereo power gain against the formula;
//! * row 10: in-band sine amplitude of each channel against the formula.
//!
//! "Formula" follows the design document: for the linear-phase engine the side path's realised
//! amplitude is the Hilbert/focus kernel amplitude `A(ω)` (allowed to deviate from 1 by the
//! design tolerance), so the reference is the law evaluated with the measured kernel
//! amplitudes `|M| = |1 + (gM−1)·α_a(ω)|`, `|S| = gS·|A(ω)|` (A = A_h, or A_b with focus).
//! At tolerance 0.01 dB the ideal formula (`A ≡ 1`, `W = 1`) is also checked directly.

mod common;

use common::verify::Row;
use common::*;
use orthogon_dsp::design::{FirTolerance, FocusSpec, antisymmetric_amplitude, symmetric_amplitude};
use orthogon_dsp::law::{gains, mono_gain_db, stereo_gain_db};
use orthogon_dsp::simd::Kernels;
use orthogon_dsp::{FirKernelSet, Monitor, Source};
use std::f64::consts::PI;

const AMP: f64 = 0.5;
const FREQS: [f64; 8] = [30.0, 40.0, 50.0, 60.0, 80.0, 100.0, 150.0, 200.0];

struct Measured {
    mono_db: f64,
    stereo_db: f64,
    left_db: f64,
    right_db: f64,
}

fn measure(set: &FirKernelSet, f0: f64, theta: f64, lambda: f64, sigma: f64) -> Measured {
    let skip = set.latency() + set.hilbert.n;
    let n = skip + FS as usize;
    let x = sine(n, FS, f0, AMP, 0.1);
    let g = Trajectories::constant(n, theta, lambda, 0.0, sigma, 0.0);
    let (l, r) = run_engine(
        Box::new(set.clone()),
        Kernels::detect(),
        Source::Mid,
        Monitor::Stereo,
        &x,
        &x,
        &g,
    );
    let m: Vec<f64> = l.iter().zip(&r).map(|(a, b)| 0.5 * (a + b)).collect();
    let (al, ar, am) = (
        sine_amplitude(&l[skip..], FS, f0),
        sine_amplitude(&r[skip..], FS, f0),
        sine_amplitude(&m[skip..], FS, f0),
    );
    Measured {
        mono_db: db(am / AMP),
        stereo_db: 10.0 * (0.5 * (al * al + ar * ar) / (AMP * AMP)).log10(),
        left_db: db(al / AMP),
        right_db: db(ar / AMP),
    }
}

/// Reference `(mono dB, stereo dB, channel dB)` from the law with realised kernel amplitudes.
fn realised(set: &FirKernelSet, f0: f64, theta: f64, lambda: f64) -> (f64, f64, f64) {
    let w = 2.0 * PI * f0 / FS;
    let (gm, gs) = gains(theta, lambda);
    let (m, s) = match &set.taps_focus {
        None => (gm, gs * antisymmetric_amplitude(&set.taps_h, w)),
        Some((a, b)) => (
            (1.0 + (gm - 1.0) * symmetric_amplitude(a, w)).abs(),
            gs * antisymmetric_amplitude(b, w).abs(),
        ),
    };
    let p = m * m + s * s;
    (db(m), 10.0 * p.log10(), 10.0 * p.log10())
}

#[test]
fn rows04_10_fir_levels() {
    let mut r4 = Row::new(
        4,
        "row04_fir_conservation",
        "FIR",
        "Conservation theorem",
        "in-band sine 30–200 Hz (8 frequencies), θ ∈ {30, 60, 90}°, λ ∈ {0, ½, 1}; tolerance \
         0.1 dB against the law with realised kernel amplitudes (focus off, LR4, LR2 30–250 Hz); \
         tolerance 0.01 dB against the ideal formula (focus off); mono and stereo power gains",
        "|Δ| ≤ 0.01 dB for both the mono and the stereo power gain",
        "dB",
    );
    let mut r10 = Row::new(
        10,
        "row10_fir_peaks",
        "FIR",
        "Peaks proposition (i)",
        "as row 4; amplitude of each output channel",
        "|Δ| ≤ 0.01 dB per channel against A·gM/cos(θ/2) (realised: A·√(|M|²+|S|²))",
        "dB",
    );
    let fcases = focus_cases();
    let configs = [
        (
            "tol 0.1 dB, focus off, realised formula",
            FirTolerance::Db0p1,
            fcases[0].1,
            false,
        ),
        (
            "tol 0.1 dB, LR4 30-250, realised formula",
            FirTolerance::Db0p1,
            fcases[1].1,
            false,
        ),
        (
            "tol 0.1 dB, LR2 30-250, realised formula",
            FirTolerance::Db0p1,
            fcases[2].1,
            false,
        ),
        (
            "tol 0.01 dB, focus off, ideal formula",
            FirTolerance::Db0p01,
            FocusSpec::OFF,
            true,
        ),
    ];
    for (cname, tol, focus, ideal) in configs {
        let set = kernel_set(FS, 20.0, tol, focus);
        for f0 in FREQS {
            for theta_deg in [30.0f64, 60.0, 90.0] {
                for lambda in [0.0, 0.5, 1.0] {
                    let th = theta_deg.to_radians();
                    let m = measure(&set, f0, th, lambda, -1.0);
                    let (mono_ref, stereo_ref, chan_ref) = if ideal {
                        let ch = db(gains(th, lambda).0 / (0.5 * th).cos());
                        (mono_gain_db(th, lambda), stereo_gain_db(th, lambda), ch)
                    } else {
                        realised(&set, f0, th, lambda)
                    };
                    let cfg = format!("{cname}, f = {f0} Hz, θ = {theta_deg}°, λ = {lambda}");
                    let d4 = (m.mono_db - mono_ref)
                        .abs()
                        .max((m.stereo_db - stereo_ref).abs());
                    r4.case(cfg.clone(), d4, 0.01);
                    let d10 = (m.left_db - chan_ref)
                        .abs()
                        .max((m.right_db - chan_ref).abs());
                    r10.case(cfg, d10, 0.01);
                }
            }
        }
    }
    r4.finish();
    r10.finish();
}

/// Levels of the zero-latency engine for a sine at `f0`.
fn measure_iir(
    set: &orthogon_dsp::IirSet,
    f0: f64,
    theta: f64,
    lambda: f64,
    sigma: f64,
) -> Measured {
    let skip = set.tail();
    let n = skip + FS as usize;
    let x = sine(n, FS, f0, AMP, 0.1);
    let g = Trajectories::constant(n, theta, lambda, 0.0, sigma, 0.0);
    let (l, r) = run_iir(
        Box::new(set.clone()),
        Kernels::detect(),
        Source::Mid,
        Monitor::Stereo,
        &x,
        &x,
        &g,
    );
    let m: Vec<f64> = l.iter().zip(&r).map(|(a, b)| 0.5 * (a + b)).collect();
    let (al, ar, am) = (
        sine_amplitude(&l[skip..], FS, f0),
        sine_amplitude(&r[skip..], FS, f0),
        sine_amplitude(&m[skip..], FS, f0),
    );
    Measured {
        mono_db: db(am / AMP),
        stereo_db: 10.0 * (0.5 * (al * al + ar * ar) / (AMP * AMP)).log10(),
        left_db: db(al / AMP),
        right_db: db(ar / AMP),
    }
}

#[test]
fn rows04_10_iir_levels() {
    let mut r4 = Row::new(
        4,
        "row04_iir_conservation",
        "IIR",
        "Conservation theorem",
        "automatic order (ε ≤ 0.1°), fe ∈ {10, 20} Hz; sine where the profile is 1: focus off \
         (guard only) at 200, 500, 1000, 3000 Hz, and at the profile peak for LR4 and LR2 \
         30–250 Hz and LR4 high-only 120 Hz; θ ∈ {30, 60, 90}°, λ ∈ {0, ½, 1}, σ = ±1; mono and \
         stereo power gains against the ideal formula",
        "|Δ| ≤ 0.01 dB for both the mono and the stereo power gain",
        "dB",
    );
    let mut r10 = Row::new(
        10,
        "row10_iir_peaks",
        "IIR",
        "Peaks proposition (i)",
        "as row 4; amplitude of each output channel",
        "|Δ| ≤ 0.01 dB per channel against A·gM/cos(θ/2)",
        "dB",
    );
    let fcases = focus_cases();
    for fe in [10.0, 20.0] {
        let mut configs: Vec<(String, orthogon_dsp::IirSet, Vec<f64>)> = Vec::new();
        let off = *iir_set(FS, fe, orthogon_dsp::IirOrder::Auto, FocusSpec::OFF);
        configs.push(("focus off".into(), off, vec![200.0, 500.0, 1000.0, 3000.0]));
        for (name, focus) in [&fcases[1], &fcases[2], &fcases[4]] {
            let set = *iir_set(FS, fe, orthogon_dsp::IirOrder::Auto, *focus);
            let peak = set.profile.peak_hz.expect("interior peak");
            configs.push((format!("{name} (peak {peak:.2} Hz)"), set, vec![peak]));
        }
        for (cname, set, freqs) in &configs {
            for &f0 in freqs {
                for theta_deg in [30.0f64, 60.0, 90.0] {
                    for lambda in [0.0, 0.5, 1.0] {
                        for sigma in [-1.0, 1.0] {
                            let th = theta_deg.to_radians();
                            let m = measure_iir(set, f0, th, lambda, sigma);
                            let ch = db(gains(th, lambda).0 / (0.5 * th).cos());
                            let cfg = format!(
                                "fe {fe} Hz, n {}, {cname}, f = {f0:.2} Hz, θ = {theta_deg}°, \
                                 λ = {lambda}, σ = {sigma}",
                                set.order()
                            );
                            let d4 = (m.mono_db - mono_gain_db(th, lambda))
                                .abs()
                                .max((m.stereo_db - stereo_gain_db(th, lambda)).abs());
                            r4.case(cfg.clone(), d4, 0.01);
                            let d10 = (m.left_db - ch).abs().max((m.right_db - ch).abs());
                            r10.case(cfg, d10, 0.01);
                        }
                    }
                }
            }
        }
    }
    r4.finish();
    r10.finish();
}
