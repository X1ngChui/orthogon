//! Why the Hilbert tolerance is fixed at 0.1 dB (decision D51): for a given latency, which pair
//! of accuracy edge and tolerance gives the most low-end accuracy? Compared at three latencies
//! across the Low reach range (about 40, 66.5 and 125 ms at 48 kHz).
//!
//! For each tolerance, the edge on the calibration grid (5–60 Hz in 0.5 Hz steps) whose latency
//! `D + B` at 48 kHz is closest to the target is designed, and its realised amplitude `A(f)` is
//! measured on a fine FFT grid: the lowest frequency above which `A` stays within 0.1, 0.5 and
//! 1 dB of 1 (up to fs/4; a Type-III kernel is symmetric about fs/4), and the frequencies where
//! the widening has fallen by 1 and 3 dB.

use crate::calibrate::fe_grid;
use orthogon_dsp::design::{FirTolerance, HilbertDesign};
use orthogon_dsp::params::DEFAULT_BLOCK_SIZE;

const FS: f64 = 48_000.0;

/// Latency in milliseconds of the design for `fe` and `tol` at 48 kHz.
fn latency_ms(fe: f64, tol: FirTolerance) -> f64 {
    let d = HilbertDesign::new(FS, fe, tol).d;
    (d + DEFAULT_BLOCK_SIZE) as f64 / FS * 1000.0
}

/// Realised amplitude on the grid `k·fs/L`, `k = 0..=L/4`.
fn amplitude(h: &[f64]) -> (Vec<f64>, f64) {
    let n = h.len();
    let d = (n - 1) / 2;
    let l = (32 * n).next_power_of_two().max(1 << 20);
    let mut planner = realfft::RealFftPlanner::<f64>::new();
    let fft = planner.plan_fft_forward(l);
    let mut buf = vec![0.0; l];
    buf[..n].copy_from_slice(h);
    let mut spec = fft.make_output_vec();
    fft.process(&mut buf, &mut spec).expect("FFT");
    let a = (0..=l / 4)
        .map(|k| {
            // A(ω) = Re(j·H(ω)·e^{jωD}).
            let w = std::f64::consts::TAU * k as f64 / l as f64;
            let rot = realfft::num_complex::Complex::from_polar(1.0, w * d as f64);
            let v = spec[k] * rot;
            -v.im
        })
        .collect();
    (a, FS / l as f64)
}

/// Lowest frequency above which `|A − 1| ≤ tol_lin` up to fs/4.
fn accurate_from(a: &[f64], df: f64, db: f64) -> f64 {
    let tol = 1.0 - 10f64.powf(-db / 20.0);
    let mut k = a.len() - 1;
    while k > 0 && (a[k] - 1.0).abs() <= tol {
        k -= 1;
    }
    (k + 1) as f64 * df
}

/// Lowest frequency above which `A ≥ 10^(−db/20)` up to fs/4.
fn above(a: &[f64], df: f64, db: f64) -> f64 {
    let g = 10f64.powf(-db / 20.0);
    let mut k = a.len() - 1;
    while k > 0 && a[k] >= g {
        k -= 1;
    }
    (k + 1) as f64 * df
}

/// Prints the comparison for each target latency.
pub fn run() {
    for target in [40.0, 66.5, 125.0] {
        println!("target {target} ms at 48 kHz");
        println!(
            "  tolerance  edge Hz  latency ms  within 0.1 dB  within 0.5 dB  within 1 dB  −1 dB Hz  −3 dB Hz"
        );
        for tol in FirTolerance::ALL {
            let fe = fe_grid()
                .into_iter()
                .min_by(|&a, &b| {
                    let da = (latency_ms(a, tol) - target).abs();
                    let db = (latency_ms(b, tol) - target).abs();
                    da.total_cmp(&db)
                })
                .expect("grid");
            let des = HilbertDesign::new(FS, fe, tol);
            let (a, df) = amplitude(&des.taps());
            println!(
                "  {:>6} dB  {:>7.1}  {:>10.1}  {:>13.1}  {:>13.1}  {:>11.1}  {:>8.1}  {:>8.1}",
                tol.db(),
                fe,
                latency_ms(fe, tol),
                accurate_from(&a, df, 0.1),
                accurate_from(&a, df, 0.5),
                accurate_from(&a, df, 1.0),
                above(&a, df, 1.0),
                above(&a, df, 3.0),
            );
        }
    }
}
