//! Test-matrix row 3: correlation `ρ = cos θ` and the spectrum-independent meter reading
//! (quadrature-law theorem (c), (f)).
//!
//! Criterion: Pearson `|r − cos θ| ≤ 0.005` for in-band noise. The theorem's hypothesis is
//! `W = 1` on the support of the input, so the focus band is off and the noise is band-limited
//! to 30–250 Hz, above the accuracy edge (fe = 20 Hz).

mod common;

use common::verify::Row;
use common::*;
use orthogon_dsp::design::{FirTolerance, FocusSpec};
use orthogon_dsp::simd::Kernels;
use orthogon_dsp::{Monitor, Source};

#[test]
fn row03_fir_correlation() {
    let mut row = Row::new(
        3,
        "row03_fir_correlation",
        "FIR",
        "Quadrature law (c), (f)",
        "focus off, fe = 20 Hz, tolerance 0.1 dB; 10 s of noise band-limited to 30–250 Hz \
         (three seeds); θ ∈ {0, 30, 60, 90}°, λ ∈ {0, ½, 1}, σ = ±1; Pearson r of L and R after \
         the start-up transient",
        "|r − cos θ| ≤ 0.005",
        "abs",
    );
    let simd = Kernels::detect();
    let set = kernel_set(FS, 20.0, FirTolerance::Db0p1, FocusSpec::OFF);
    let skip = set.latency() + set.hilbert.n;
    let n = 10 * FS as usize + skip;
    for seed in [1u64, 2, 3] {
        let x = band_noise(n, FS, 30.0, 250.0, seed, 0.9);
        for theta_deg in [0.0f64, 30.0, 60.0, 90.0] {
            for lambda in [0.0, 0.5, 1.0] {
                for sigma in [-1.0, 1.0] {
                    let th = theta_deg.to_radians();
                    let g = Trajectories::constant(n, th, lambda, 0.0, sigma, 0.0);
                    let (l, r) =
                        run_engine(set.clone(), simd, Source::Mid, Monitor::Stereo, &x, &x, &g);
                    let rho = pearson(&l[skip..], &r[skip..]);
                    row.case(
                        format!("seed {seed}, θ = {theta_deg}°, λ = {lambda}, σ = {sigma}"),
                        (rho - th.cos()).abs(),
                        0.005,
                    );
                }
            }
        }
    }
    row.finish();
}

#[test]
fn row03_iir_correlation() {
    let mut row = Row::new(
        3,
        "row03_iir_correlation",
        "IIR",
        "Quadrature law (c), (f)",
        "focus off (profile = infrasonic guard), fe = 10 Hz, automatic order; 10 s of noise \
         band-limited to 100–1000 Hz, where the guard's profile is within 1e-6 of 1 (three \
         seeds); θ ∈ {0, 30, 60, 90}°, λ ∈ {0, ½, 1}, σ = ±1; Pearson r of L and R after the \
         start-up transient",
        "|r − cos θ| ≤ 0.005",
        "abs",
    );
    let simd = Kernels::detect();
    let set = iir_set(FS, 10.0, orthogon_dsp::IirOrder::Auto, FocusSpec::OFF);
    let skip = set.tail();
    let n = 10 * FS as usize + skip;
    for seed in [1u64, 2, 3] {
        let x = band_noise(n, FS, 100.0, 1000.0, seed, 0.9);
        for theta_deg in [0.0f64, 30.0, 60.0, 90.0] {
            for lambda in [0.0, 0.5, 1.0] {
                for sigma in [-1.0, 1.0] {
                    let th = theta_deg.to_radians();
                    let g = Trajectories::constant(n, th, lambda, 0.0, sigma, 0.0);
                    let (l, r) =
                        run_iir(set.clone(), simd, Source::Mid, Monitor::Stereo, &x, &x, &g);
                    let rho = pearson(&l[skip..], &r[skip..]);
                    row.case(
                        format!("seed {seed}, θ = {theta_deg}°, λ = {lambda}, σ = {sigma}"),
                        (rho - th.cos()).abs(),
                        0.005,
                    );
                }
            }
        }
    }
    row.finish();
}
