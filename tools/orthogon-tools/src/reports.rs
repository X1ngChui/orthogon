//! Verification and benchmark reports for the design document.

use serde_json::{Value, json};
use std::path::Path;

/// Civil date (UTC) from the system clock, `YYYY-MM-DD` (Howard Hinnant's algorithm).
fn today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let z = (secs / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Short hash of `HEAD`, with `+` appended when the working tree has uncommitted changes (the
/// report is generated before the commit that adds it).
fn git_commit() -> String {
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .args(args)
            .output()
            .ok()
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .map(|s| s.trim().to_string())
    };
    match (
        git(&["rev-parse", "--short", "HEAD"]),
        git(&["status", "--porcelain", "--untracked-files=no"]),
    ) {
        (Some(hash), Some(status)) if !status.is_empty() => format!("{hash}+"),
        (Some(hash), _) => hash,
        _ => "unknown".into(),
    }
}

fn simd_level() -> String {
    format!("{:?}", orthogon_dsp::simd::Kernels::detect().level())
        .split('(')
        .next()
        .unwrap_or("?")
        .to_string()
}

fn write(out: &Path, v: &Value) {
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).expect("create output directory");
    }
    std::fs::write(
        out,
        serde_json::to_string_pretty(v).expect("serialise") + "\n",
    )
    .expect("write report");
    println!("wrote {}", out.display());
}

/// Merges `row*.json` records into one report, sorted by row and engine, keeping every case.
pub fn verify(input: &Path, out: &Path) {
    let mut rows: Vec<Value> = std::fs::read_dir(input)
        .unwrap_or_else(|e| panic!("read {}: {e}", input.display()))
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .map(|e| {
            serde_json::from_str(&std::fs::read_to_string(e.path()).expect("read record"))
                .expect("parse record")
        })
        .collect();
    rows.sort_by(|a, b| {
        (a["row"].as_u64(), a["engine"].as_str()).cmp(&(b["row"].as_u64(), b["engine"].as_str()))
    });
    for r in &mut rows {
        let cases = r["cases"].as_array().cloned().unwrap_or_default();
        let worst = cases
            .iter()
            .max_by(|a, b| {
                let q = |c: &Value| {
                    c["measured"].as_f64().unwrap_or(f64::INFINITY)
                        / c["limit"].as_f64().unwrap_or(1.0).max(1e-300)
                };
                q(a).total_cmp(&q(b))
            })
            .cloned();
        r["n_cases"] = json!(cases.len());
        r["n_failed"] = json!(cases.iter().filter(|c| c["pass"] != json!(true)).count());
        r["worst"] = worst.unwrap_or(Value::Null);
    }
    let all_pass = rows.iter().all(|r| r["n_failed"] == json!(0));
    write(
        out,
        &json!({"date": today(), "commit": git_commit(), "simd_level": simd_level(), "all_pass": all_pass, "rows": rows}),
    );
}

/// Collects criterion estimates of the `fir` and `iir` groups into ns/frame and CPU load.
pub fn bench(out: &Path) {
    let configs = [
        (
            "fir",
            "default_48k",
            48_000.0,
            "48 kHz, default (focus off)",
        ),
        ("fir", "focus_48k", 48_000.0, "48 kHz, focus LR4 30–250 Hz"),
        (
            "fir",
            "all_kernels_48k",
            48_000.0,
            "48 kHz, focus + rotation + keep side (all kernels)",
        ),
        (
            "fir",
            "worst_192k_default_params",
            192_000.0,
            "192 kHz, fe 5 Hz, 0.01 dB, default parameters",
        ),
        (
            "fir",
            "worst_192k_all_kernels",
            192_000.0,
            "192 kHz, fe 5 Hz, 0.01 dB, all kernels",
        ),
        (
            "iir",
            "default_48k",
            48_000.0,
            "48 kHz, fe 10 Hz, auto order, focus off",
        ),
        (
            "iir",
            "focus_48k",
            48_000.0,
            "48 kHz, fe 10 Hz, auto order, focus LR4 30–250 Hz, rotation, keep side",
        ),
        (
            "iir",
            "worst_192k",
            192_000.0,
            "192 kHz, fe 5 Hz, auto order, focus LR4, rotation, keep side",
        ),
    ];
    let rows: Vec<Value> = configs
        .iter()
        .filter_map(|&(group, id, fs, label)| {
            let p = Path::new("target/criterion")
                .join(group)
                .join(id)
                .join("new/estimates.json");
            let v: Value = serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok()?;
            let ns = v["mean"]["point_estimate"].as_f64()? / 4096.0;
            let cpu = ns * fs / 1e9 * 100.0;
            let engine = if group == "fir" { "linear phase" } else { "zero latency" };
            Some(json!({"id": format!("{group}/{id}"), "engine": engine, "label": label, "fs": fs, "ns_per_frame": ns, "cpu_percent": cpu, "cpu_percent_per_channel": cpu / 2.0}))
        })
        .collect();
    write(
        out,
        &json!({"date": today(), "commit": git_commit(), "simd_level": simd_level(), "frames": 4096, "rows": rows}),
    );
}
