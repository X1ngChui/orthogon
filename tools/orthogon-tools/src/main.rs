//! Developer tools for Orthogon. Run `cargo run --release -p orthogon-tools -- <command>`.
//!
//! Commands:
//! * `calibrate-fir` – finds the smallest length constants `c_δ` that meet every tolerance on
//!   the calibration grid and prints them (paste into `FirTolerance::length_constant`).
//! * `compare-tolerances` – compares, at three latencies, every tolerance with the accuracy edge
//!   that gives that latency, by the low-end accuracy it achieves (decision D51).
//! * `figure-data [out-dir]` – exports the data behind the design document's figures as JSON
//!   (default `docs/theory/data`); `tools/figures/make_figures.py` turns it into SVG.
//! * `verify-report [in-dir] [out-file]` – merges the per-row verification records written by
//!   the test suite (`ORTHOGON_VERIFY_DIR`) into the document's `verification.json`.
//! * `bench-report [out-file]` – collects criterion's estimates into the document's
//!   `bench.json` (run `cargo bench -p orthogon-dsp --bench dsp` first).
//! * `bundle [out-dir]` – builds the plug-in (release) and lays out the VST3 bundle
//!   `Orthogon.vst3` (default `target/bundled`).
//! * `screenshot [out-dir]` – renders editor screenshots at several scales without a window
//!   (default `target/screenshots`).

mod bundle;
mod calibrate;
mod figures;
mod reports;
mod screenshot;
mod tolerances;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize, default: &str| args.get(i).cloned().unwrap_or_else(|| default.to_string());
    match args.first().map(String::as_str) {
        Some("calibrate-fir") => calibrate::run(),
        Some("compare-tolerances") => tolerances::run(),
        Some("figure-data") => figures::run(std::path::Path::new(&arg(1, "docs/theory/data"))),
        Some("verify-report") => reports::verify(
            std::path::Path::new(&arg(1, "target/verification")),
            std::path::Path::new(&arg(2, "docs/theory/generated/verification.json")),
        ),
        Some("bench-report") => reports::bench(std::path::Path::new(&arg(
            1,
            "docs/theory/generated/bench.json",
        ))),
        Some("bundle") => bundle::run(std::path::Path::new(&arg(1, "target/bundled"))),
        Some("screenshot") => screenshot::run(std::path::Path::new(&arg(1, "target/screenshots"))),
        _ => {
            eprintln!(
                "usage: orthogon-tools <calibrate-fir | compare-tolerances | figure-data [dir] | verify-report [in] [out] | bench-report [out] | bundle [dir] | screenshot [dir]>"
            );
            std::process::exit(2);
        }
    }
}
