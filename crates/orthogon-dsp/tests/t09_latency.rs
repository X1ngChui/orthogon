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

#[test]
fn row09_iir_latency() {
    let mut row = Row::new(
        9,
        "row09_iir_latency",
        "IIR",
        "Latency",
        "impulse at n = 0 through the processor (Mono monitor = mid path U·P), θ = 90°, φ0 = 0, \
         λ = 0, focus off / LR4 / LR2 / low-only / high-only, fe ∈ {5, 10, 20, 60} Hz, automatic \
         order and n = 6; reported latency and the first output sample against the product of \
         the mid path's leading coefficients ∏ c_U · ∏ b0(P)",
        "reported latency = 0 and |y[0] − ∏| ≤ 1e-12·|∏|, ∏ ≠ 0",
        "relative",
    );
    for fe in [5.0, 10.0, 20.0, 60.0] {
        for order in [
            orthogon_dsp::IirOrder::Auto,
            orthogon_dsp::IirOrder::Fixed(6),
        ] {
            for (fname, focus) in focus_cases().into_iter().take(5) {
                let set = iir_set(FS, fe, order, focus);
                let lead: f64 = set.pair.u.iter().product::<f64>()
                    * set.profile.p.iter().map(|s| s.b0).product::<f64>();
                // λ = 0, so the mono fold-down is the mid path at unit gain (gM = 1).
                let mut p = Processor::new(
                    ProcessorConfig::new(FS),
                    set.clone(),
                    AutoParams {
                        level_law: 0.0,
                        ..AutoParams::default()
                    },
                    Source::Mid,
                    Monitor::Mono,
                );
                let mut imp = vec![0.0; 64];
                imp[0] = 1.0;
                let (mut ol, mut or) = (vec![0.0; 64], vec![0.0; 64]);
                p.process(&imp, &imp, &mut ol, &mut or);
                assert!(lead != 0.0);
                let err = ((ol[0] - lead) / lead).abs() + p.latency_samples() as f64;
                row.case(
                    format!(
                        "fe = {fe} Hz, n = {} ({order:?}), {fname}: y[0] = {:.6e}",
                        set.order(),
                        ol[0]
                    ),
                    err,
                    1e-12,
                );
            }
        }
    }
    row.finish();
}
