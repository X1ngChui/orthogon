//! Test-matrix row 7: Linkwitz–Riley in-phase identities of the cascaded sections (lemma
//! "Linkwitz–Riley in-phase identities").
//!
//! For the sections the zero-latency engine uses (bilinear, prewarped, cascaded — never
//! expanded): fourth order `|LP + HP − P|` and `|Im(HP/P)|`, second order `|LP − HP − P|` and
//! `|Im(−HP/P)|`, on a dense logarithmic grid; and the fourth-order responses against the
//! reference vectors (scipy). Criterion as changed by T4 (`docs/decisions.md`): the in-phase
//! identity to 1e-9, the sum identity to 1e-8 (coefficient rounding near DC).

mod common;

use common::verify::Row;
use orthogon_dsp::iir::sections::{lr2_response, lr4_response};
use serde_json::Value;
use std::f64::consts::PI;

/// Limit for the sum identities (T4; originally 1e-9).
const SUM_LIMIT: f64 = 1e-8;

#[test]
fn row07_lr_identities() {
    let mut row = Row::new(
        7,
        "row07_lr",
        "IIR",
        "Linkwitz–Riley identities",
        "fc ∈ {5, 15, 30, 100, 250, 1000, 2000} Hz, fs ∈ {44.1, 48, 96, 192} kHz, 20 000 \
         log-spaced points from 1 Hz to 0.999·fs/2: LR4 |LP + HP − P| and |Im(HP/P)|, LR2 \
         |LP − HP − P| and |Im(−HP/P)|; LR4 at 30 Hz, 48 kHz against scipy",
        "|Im(HP/P)| ≤ 1e-9 and |LP ± HP − P| ≤ 1e-8 (T4); against scipy ≤ 1e-9",
        "",
    );
    for fs in [44_100.0f64, 48_000.0, 96_000.0, 192_000.0] {
        for fc in [5.0, 15.0, 30.0, 100.0, 250.0, 1000.0, 2000.0] {
            let (mut sum4, mut im4, mut sum2, mut im2) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
            let (a, b) = (1.0f64.ln(), (0.999 * fs / 2.0).ln());
            for i in 0..20_000 {
                let f = (a + (b - a) * i as f64 / 19_999.0).exp();
                let w = 2.0 * PI * f / fs;
                let [lp, hp, p] = lr4_response(fc, fs, w);
                sum4 = sum4.max((lp + hp - p).norm());
                im4 = im4.max((hp / p).im.abs()).max((lp / p).im.abs());
                let [lp, hp, p] = lr2_response(fc, fs, w);
                sum2 = sum2.max((lp - hp - p).norm());
                im2 = im2.max((-hp / p).im.abs()).max((lp / p).im.abs());
            }
            let tag = format!("{} kHz, fc {fc} Hz", fs / 1000.0);
            row.case(format!("LR4 {tag}: |LP + HP − P|"), sum4, SUM_LIMIT);
            row.case(format!("LR4 {tag}: |Im(HP/P)|"), im4, 1e-9);
            row.case(format!("LR2 {tag}: |LP − HP − P|"), sum2, SUM_LIMIT);
            row.case(format!("LR2 {tag}: |Im(−HP/P)|"), im2, 1e-9);
        }
    }
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/vectors/spec_reference.json"
    ))
    .unwrap();
    let v: Value = serde_json::from_str(&text).unwrap();
    let r = &v["lr4_30hz"];
    let fs = v["fs"].as_f64().unwrap();
    for (i, f) in r["freqs"].as_array().unwrap().iter().enumerate() {
        let f = f.as_f64().unwrap();
        let got = lr4_response(30.0, fs, 2.0 * PI * f / fs);
        let mut worst = 0.0f64;
        for (k, key) in ["lp", "hp", "ap"].iter().enumerate() {
            let z = &r[*key][i];
            let (re, im) = (z[0].as_f64().unwrap(), z[1].as_f64().unwrap());
            worst = worst.max(((got[k].re - re).powi(2) + (got[k].im - im).powi(2)).sqrt());
        }
        row.case(
            format!("LR4 30 Hz vs scipy at {f} Hz: max |Δ|"),
            worst,
            1e-9,
        );
    }
    row.finish();
}
