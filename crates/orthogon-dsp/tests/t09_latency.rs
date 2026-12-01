//! Test-matrix row 9: latency. For the linear-phase engine the mid path's impulse response
//! peaks exactly at the reported latency `D_tot = D + B`.

mod common;

use common::verify::Row;
use common::*;
use orthogon_dsp::design::FirTolerance;
use orthogon_dsp::{AutoParams, Monitor, Processor, ProcessorConfig, Source};

#[test]
fn row09_fir_latency() {
    let mut row = Row::new(
        9,
        "row09_fir_latency",
        "FIR",
        "Latency",
        "impulse at n = 0 through the processor (Mono monitor = mid path), θ = 90°, φ0 = 0, \
         λ ∈ {0, ½, 1}, focus off / LR4 / LR2, tolerance 1 / 0.1 / 0.01 dB, fe ∈ {10, 20, 60} Hz; \
         reported latency must equal D + B",
        "|argmax|M| − D_tot| = 0 and reported latency = D_tot",
        "samples",
    );
    for tol in [FirTolerance::Db1, FirTolerance::Db0p1, FirTolerance::Db0p01] {
        for fe in [10.0, 20.0, 60.0] {
            for (fname, focus) in focus_cases().into_iter().take(3) {
                let set = kernel_set(FS, fe, tol, focus);
                let d_tot = set.latency();
                let expect = set.hilbert.d + B;
                for lambda in [0.0, 0.5, 1.0] {
                    let params = AutoParams {
                        level_law: lambda,
                        ..AutoParams::default()
                    };
                    let mut p = Processor::new(
                        ProcessorConfig::new(FS),
                        set.clone(),
                        params,
                        Source::Mid,
                        Monitor::Mono,
                    );
                    let len = d_tot + set.hilbert.n + B;
                    let mut imp = vec![0.0; len];
                    imp[0] = 1.0;
                    let (mut ol, mut or) = (vec![0.0; len], vec![0.0; len]);
                    p.process(&imp, &imp, &mut ol, &mut or);
                    let peak = (0..len)
                        .max_by(|&a, &b| ol[a].abs().total_cmp(&ol[b].abs()))
                        .unwrap();
                    let err = (peak as f64 - expect as f64).abs()
                        + (p.latency_samples() as f64 - expect as f64).abs();
                    row.case(
                        format!("tol {} dB, fe = {fe} Hz, {fname}, λ = {lambda}", tol.db()),
                        err,
                        0.0,
                    );
                }
            }
        }
    }
    row.finish();
}
