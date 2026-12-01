//! Test-matrix row 5: the elliptic quadrature pair (proposition "Coefficients and quadrature
//! ripple").
//!
//! (a) The closed-form coefficients reproduce the reference vectors (the original
//! specification's Python design, scipy's elliptic integrals) to 1e-12, including the
//! specification's coefficient table (n = 12, fe = 10 Hz). (b) On a dense logarithmic grid over
//! `[fe, fs/2 − fe]` the pair's phase error `|arg(V/U) + 90°|` stays within `ε + 1e-6°`, where
//! `ε` is the closed-form ripple.

mod common;

use common::verify::Row;
use orthogon_dsp::iir::QuadraturePair;
use orthogon_dsp::iir::pair::{AUTO_EPS_DEG, auto_order, ripple_rad};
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

/// Maximum phase error in degrees on a log grid of `points` over `[fe, fs/2 − fe]`.
fn max_phase_error_deg(pair: &QuadraturePair, fs: f64, fe: f64, points: usize) -> f64 {
    let (a, b) = (fe.ln(), (fs / 2.0 - fe).ln());
    (0..points)
        .map(|i| {
            let f = (a + (b - a) * i as f64 / (points - 1) as f64).exp();
            let (u, v) = pair.response(2.0 * PI * f / fs);
            ((v / u).arg().to_degrees() + 90.0).abs()
        })
        .fold(0.0, f64::max)
}

#[test]
fn row05_iir_pair() {
    let mut row = Row::new(
        5,
        "row05_iir_ripple",
        "IIR",
        "Coefficients and quadrature ripple",
        "(a) coefficients for fs ∈ {44.1, 48, 88.2, 96, 192} kHz, fe ∈ {5, 10, 20, 60} Hz, \
         n ∈ {6, 9, 12, 16} against the reference vectors (scipy), and ε against the reference; \
         (b) phase error of V/U on 40 000 log-spaced points over [fe, fs/2 − fe] for the same grid \
         and the automatic order",
        "(a) |Δc| ≤ 1e-12; (b) max error − ε ≤ 1e-6°",
        "",
    );
    for case in vectors()["iir"].as_array().unwrap() {
        let fs = case["fs"].as_f64().unwrap();
        let fe = case["fe"].as_f64().unwrap();
        let n = case["n"].as_u64().unwrap() as usize;
        let pair = QuadraturePair::design(n, fs, fe);
        let (ru, rv) = (f64s(&case["u"]), f64s(&case["v"]));
        assert_eq!((pair.u.len(), pair.v.len()), (ru.len(), rv.len()));
        let dc = pair
            .u
            .iter()
            .zip(&ru)
            .chain(pair.v.iter().zip(&rv))
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f64::max);
        row.case(
            format!(
                "(a) coefficients, {} kHz, fe {fe} Hz, n {n}: max |Δc|",
                fs / 1000.0
            ),
            dc,
            1e-12,
        );
        let deps = (pair.eps_rad.to_degrees() - case["eps_deg"].as_f64().unwrap()).abs();
        row.case(
            format!("(a) ε, {} kHz, fe {fe} Hz, n {n}: |Δε| (deg)", fs / 1000.0),
            deps,
            1e-9,
        );
    }
    for fs in [44_100.0, 48_000.0, 88_200.0, 96_000.0, 192_000.0] {
        for fe in [5.0, 10.0, 20.0, 60.0] {
            let auto = auto_order(fs, fe, AUTO_EPS_DEG);
            assert!(ripple_rad(auto, fs, fe).to_degrees() <= AUTO_EPS_DEG);
            assert!(auto == 1 || ripple_rad(auto - 1, fs, fe).to_degrees() > AUTO_EPS_DEG);
            for n in [6, 9, 12, 16, auto] {
                let pair = QuadraturePair::design(n, fs, fe);
                let eps = pair.eps_rad.to_degrees();
                let worst = max_phase_error_deg(&pair, fs, fe, 40_000);
                row.case(
                    format!(
                        "(b) {} kHz, fe {fe} Hz, n {n}{}: max error {worst:.6}° vs ε {eps:.6}° \
                         (deg over ε)",
                        fs / 1000.0,
                        if n == auto { " (auto)" } else { "" }
                    ),
                    (worst - eps).max(0.0),
                    1e-6,
                );
            }
        }
    }
    row.finish();
}
