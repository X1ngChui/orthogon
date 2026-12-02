//! Test-matrix row 1: exact mono fold-down of the linear-phase engine under arbitrary automation
//! (FIR exactness theorem (ii) and mono invariance under automation).
//!
//! Criterion: with λ = 0 and φ0 = 0, `max_n |½(L[n] + R[n]) − x[n − D_tot]| ≤ 2^-22 · max|x|`
//! on the single-precision output path, for random width/orientation trajectories, focus on/off.

mod common;

use common::verify::Row;
use common::*;
use orthogon_dsp::design::FirTolerance;
use orthogon_dsp::simd::Kernels;
use orthogon_dsp::{AutoParams, Monitor, Orientation, Processor, ProcessorConfig, Source};
use std::f64::consts::FRAC_PI_2;

const LIMIT: f64 = 1.0 / (1u64 << 22) as f64;

fn signals(n: usize) -> Vec<(&'static str, Vec<f64>)> {
    vec![
        ("white noise", white_noise(n, 11, 0.9)),
        (
            "band noise 30-250 Hz",
            band_noise(n, FS, 30.0, 250.0, 12, 0.9),
        ),
        ("sweep 5-2000 Hz", log_sweep(n, FS, 5.0, 2000.0, 0.9)),
        ("two-tone 40+55 Hz", two_tone(n, FS)),
    ]
}

/// Mono error of f32-rounded outputs against the delayed source, relative to max|x|.
fn mono_error(l: &[f64], r: &[f64], x: &[f64], d_tot: usize) -> f64 {
    let mut worst = 0.0f64;
    for n in d_tot..l.len() {
        let (l32, r32) = (f64::from(l[n] as f32), f64::from(r[n] as f32));
        worst = worst.max((0.5 * (l32 + r32) - x[n - d_tot]).abs());
    }
    worst / max_abs(x)
}

#[test]
fn row01_fir_mono_exact() {
    let mut row = Row::new(
        1,
        "row01_fir_mono_exact",
        "FIR",
        "FIR exactness (ii); mono invariance under automation",
        "λ = 0, φ0 = 0, random θ[n] and σ[n] per sample (engine level) and random sub-block \
         automation of width, orientation and keep-side (processor, f32 path); focus off / LR4 / \
         LR2; dual-mono and stereo inputs; compare ½(L+R) with x[n − D_tot]",
        "max|½(L+R) − x[n−D_tot]| ≤ 2^-22 · max|x| (f32 output)",
        "relative",
    );
    let n = 72_000;
    let simd = Kernels::detect();
    for (fname, focus) in focus_cases().into_iter().take(3) {
        let set = kernel_set(FS, 20.0, FirTolerance::Db0p1, focus);
        let d_tot = set.latency();
        for (sname, sig) in signals(n) {
            // Dual mono: L = R = x on the f32 grid.
            let x = to_f32_grid(&sig);
            // Stereo: an independent second channel; the source is the input mid.
            let other = to_f32_grid(&white_noise(n, 99, 0.7));
            let mid: Vec<f64> = x.iter().zip(&other).map(|(a, b)| 0.5 * (a + b)).collect();
            for (input, l_in, r_in, src_ref) in
                [("dual mono", &x, &x, &x), ("stereo", &x, &other, &mid)]
            {
                let mut rng = Rand::new(7);
                let mut g = Trajectories::constant(n, 0.0, 0.0, 0.0, 1.0, 0.0);
                for i in 0..n {
                    let theta = rng.range(0.0, FRAC_PI_2);
                    let sigma = rng.range(-1.0, 1.0);
                    g.sgs[i] = sigma * (0.5 * theta).tan();
                    g.kappa[i] = rng.uniform();
                }
                let (l, r) = run_engine(
                    set.clone(),
                    simd,
                    Source::Mid,
                    Monitor::Stereo,
                    l_in,
                    r_in,
                    &g,
                );
                let e = mono_error(&l, &r, src_ref, d_tot);
                row.case(
                    format!("engine, {fname}, {sname}, {input}, per-sample random θ, σ, κ"),
                    e,
                    LIMIT,
                );
            }
        }

        // Processor level: realistic automation through the smoothers, f32 in-place path.
        let x = to_f32_grid(&white_noise(n, 5, 0.9));
        // λ = 0 from the first sample (the theorem's hypothesis; the default is ½).
        let mut p = Processor::new(
            ProcessorConfig::new(FS),
            set.clone(),
            AutoParams {
                level_law: 0.0,
                ..AutoParams::default()
            },
            Source::Mid,
            Monitor::Stereo,
        );
        let (mut l32, mut r32): (Vec<f32>, Vec<f32>) = (
            x.iter().map(|&v| v as f32).collect(),
            x.iter().map(|&v| v as f32).collect(),
        );
        let mut rng = Rand::new(3);
        let mut i = 0;
        while i < n {
            let len = (1 + rng.below(700)).min(n - i);
            p.set_params(AutoParams {
                width: rng.uniform(),
                level_law: 0.0,
                mono_phase_deg: 0.0,
                orientation: if rng.uniform() < 0.5 {
                    Orientation::LeftLeads
                } else {
                    Orientation::RightLeads
                },
                keep_input_side: rng.uniform() < 0.5,
                output_gain_db: 0.0,
            });
            p.process_f32_in_place(&mut l32[i..i + len], &mut r32[i..i + len]);
            i += len;
        }
        let l: Vec<f64> = l32.iter().map(|&v| f64::from(v)).collect();
        let r: Vec<f64> = r32.iter().map(|&v| f64::from(v)).collect();
        assert_eq!(p.latency_samples(), d_tot);
        let e = mono_error(&l, &r, &x, d_tot);
        row.case(
            format!("processor f32, {fname}, white noise, random sub-block automation"),
            e,
            LIMIT,
        );
    }
    row.finish();
}
