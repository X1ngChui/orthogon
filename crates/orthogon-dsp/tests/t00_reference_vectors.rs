//! Design code against the reference vectors generated from the original specification's
//! Python scripts (`tools/vectors/gen_vectors.py`), and the FIR length rule against its
//! tolerance on random, off-grid accuracy edges.

mod common;

use common::Rand;
use orthogon_dsp::design::{
    FirTolerance, FocusSlope, FocusSpec, HilbertDesign, antisymmetric_amplitude, focus_kernels,
    kaiser_window, max_amplitude_error,
};
use serde_json::Value;
use std::f64::consts::PI;

fn vectors() -> Value {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/vectors/spec_reference.json"
    ))
    .expect("reference vectors");
    serde_json::from_str(&text).expect("valid JSON")
}

fn f64s(v: &Value) -> Vec<f64> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_f64().unwrap())
        .collect()
}

fn usizes(v: &Value) -> Vec<usize> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_u64().unwrap() as usize)
        .collect()
}

#[test]
fn kaiser_matches_numpy() {
    for case in vectors()["kaiser"].as_array().unwrap() {
        let n = case["n"].as_u64().unwrap() as usize;
        let w = kaiser_window(n, case["beta"].as_f64().unwrap());
        for (i, wr) in usizes(&case["idx"]).into_iter().zip(f64s(&case["w"])) {
            assert!(
                (w[i] - wr).abs() <= 1e-14,
                "n = {n}, i = {i}: {} vs {wr}",
                w[i]
            );
        }
    }
}

#[test]
fn table1_reproduced() {
    for case in vectors()["table1"].as_array().unwrap() {
        let db = case["tol_db"].as_f64().unwrap();
        let tol = FirTolerance::ALL
            .into_iter()
            .find(|t| t.db() == db)
            .unwrap();
        assert!(
            (tol.beta() - case["beta"].as_f64().unwrap()).abs() < 1e-12,
            "β at {db} dB"
        );
        assert!(
            case["ok_at_n"].as_bool().unwrap(),
            "reference N meets its tolerance"
        );
        // Our own worst-case evaluation agrees that the reference length meets the tolerance.
        let n = case["n"].as_u64().unwrap() as usize;
        let h = HilbertDesign::with_length(n, tol.beta()).taps();
        let (err, _) = max_amplitude_error(&h, 48_000.0, 20.0);
        assert!(err <= tol.linear(), "{db} dB: {err} > {}", tol.linear());
    }
}

#[test]
fn hilbert_kernel_matches_reference() {
    let v = &vectors()["hilbert"];
    let n = v["n"].as_u64().unwrap() as usize;
    let h = HilbertDesign::with_length(n, v["beta"].as_f64().unwrap()).taps();
    for (i, hr) in usizes(&v["idx"]).into_iter().zip(f64s(&v["taps"])) {
        assert!((h[i] - hr).abs() <= 1e-15, "tap {i}: {} vs {hr}", h[i]);
    }
    for (f, ar) in f64s(&v["freqs"]).into_iter().zip(f64s(&v["amplitude"])) {
        let a = antisymmetric_amplitude(&h, 2.0 * PI * f / 48_000.0);
        assert!((a - ar).abs() <= 1e-12, "A({f} Hz): {a} vs {ar}");
    }
}

#[test]
fn focus_shape_and_kernels_match_reference() {
    let v = &vectors()["focus"];
    let spec = FocusSpec {
        low_hz: Some(v["f_low"].as_f64().unwrap()),
        high_hz: Some(v["f_high"].as_f64().unwrap()),
        slope: FocusSlope::Db24,
    };
    // The reference evaluates W through scipy's cascaded biquad responses (real(HP/AP)), whose
    // Linkwitz–Riley identities hold only to ~1e-11 in double precision; ours is the exact
    // bilinear form tan(πf/fs)/tan(πf_c/fs). Agreement is therefore checked to 1e-10.
    for (f, wr) in f64s(&v["freqs"]).into_iter().zip(f64s(&v["w"])) {
        let w = spec.shape(f, 48_000.0);
        assert!((w - wr).abs() <= 1e-10, "W({f} Hz): {w} vs {wr}");
    }
    // The reference kernels are unnormalised; ours are divided by the peak W_max.
    let n = v["n"].as_u64().unwrap() as usize;
    let k = focus_kernels(&spec, 48_000.0, n, v["beta"].as_f64().unwrap());
    let scale = k.peak.value;
    for ((i, ar), br) in usizes(&v["idx"])
        .into_iter()
        .zip(f64s(&v["a"]))
        .zip(f64s(&v["b"]))
    {
        assert!(
            (k.a[i] * scale - ar).abs() <= 1e-12,
            "a[{i}]: {} vs {ar}",
            k.a[i] * scale
        );
        assert!(
            (k.b[i] * scale - br).abs() <= 1e-12,
            "b[{i}]: {} vs {br}",
            k.b[i] * scale
        );
    }
}

/// The calibrated length rule meets the tolerance (no margin) at random accuracy edges and
/// sample rates that are not on the calibration grid.
#[test]
fn fir_length_rule_meets_tolerance() {
    let mut rng = Rand::new(2026);
    for tol in FirTolerance::ALL {
        for _ in 0..6 {
            let fs = [44_100.0, 48_000.0, 88_200.0, 96_000.0, 176_400.0, 192_000.0][rng.below(6)];
            let fe = rng.range(5.0, 60.0);
            let des = HilbertDesign::new(fs, fe, tol);
            let (err, f) = max_amplitude_error(&des.taps(), fs, fe);
            assert!(
                err <= tol.linear(),
                "{} dB at fs = {fs}, fe = {fe:.3}: |A−1| = {err:.3e} > {:.3e} at {f:.3} Hz",
                tol.db(),
                tol.linear()
            );
        }
    }
}
