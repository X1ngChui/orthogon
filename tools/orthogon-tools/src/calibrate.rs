//! Calibration of the FIR length rule `D = ⌈c_δ·fs/fe⌉`.
//!
//! For each tolerance, start from the constant implied by the reference design of the original
//! specification (fs = 48 kHz, fe = 20 Hz: `c = D/2400`) and raise it in steps of 1e-4 until
//! every design on the grid meets `|A − 1| ≤ MARGIN·δ_lin` on `[fe, fs/2 − fe]`. The accuracy
//! edge is a continuous parameter, so the grid is dense (0.5 Hz steps over 5–60 Hz) and a
//! 0.5 % margin covers the variation between grid points; the test suite re-checks random
//! off-grid edges against the unmargined tolerance.

use orthogon_dsp::design::{FirTolerance, HilbertDesign, max_amplitude_error};

/// Calibration grid: sample rates.
pub const FS_GRID: [f64; 6] = [44_100.0, 48_000.0, 88_200.0, 96_000.0, 176_400.0, 192_000.0];
/// Required `max|A − 1| / δ_lin` on the grid.
pub const MARGIN: f64 = 0.995;

/// Calibration grid: accuracy edges 5, 5.5, …, 60 Hz.
pub fn fe_grid() -> Vec<f64> {
    (0..=110).map(|i| 5.0 + 0.5 * i as f64).collect()
}

fn start_constant(tol: FirTolerance) -> f64 {
    // Table 1 of the original specification: N at 48 kHz, fe = 20 Hz → D = (N−1)/2, c = D/2400.
    let n = match tol {
        FirTolerance::Db1 => 3123,
        FirTolerance::Db0p5 => 5279,
        FirTolerance::Db0p1 => 5871,
        FirTolerance::Db0p01 => 8695,
    };
    ((n - 1) / 2) as f64 / 2400.0
}

/// Worst `(ratio, fs, fe, f)` over the grid for constant `c`, computed in parallel per `fs`.
fn worst(tol: FirTolerance, c: f64) -> (f64, f64, f64, f64) {
    let grid = fe_grid();
    std::thread::scope(|s| {
        let handles: Vec<_> = FS_GRID
            .iter()
            .map(|&fs| {
                let grid = &grid;
                s.spawn(move || {
                    let mut w = (0.0, fs, 0.0, 0.0);
                    for &fe in grid {
                        let des = HilbertDesign::with_constant(fs, fe, tol, c);
                        let (e, f) = max_amplitude_error(&des.taps(), fs, fe);
                        let ratio = e / tol.linear();
                        if ratio > w.0 {
                            w = (ratio, fs, fe, f);
                        }
                    }
                    w
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("worker"))
            .fold((0.0, 0.0, 0.0, 0.0), |a, b| if b.0 > a.0 { b } else { a })
    })
}

pub fn run() {
    for tol in FirTolerance::ALL {
        let mut c = (start_constant(tol) * 1e4).ceil() / 1e4;
        loop {
            let (ratio, fs, fe, f) = worst(tol, c);
            println!(
                "{:>5} dB  c = {c:.4}  worst |A−1|/δ = {ratio:.4} at fs = {fs}, fe = {fe}, f = {f:.3} Hz",
                tol.db()
            );
            if ratio <= MARGIN {
                break;
            }
            c += 1e-4;
        }
        println!("=> {tol:?}: {c:.4}");
    }
}
