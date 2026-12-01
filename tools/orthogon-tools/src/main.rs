//! Developer tools for Orthogon. Run `cargo run --release -p orthogon-tools -- <command>`.
//!
//! Commands:
//! * `calibrate-fir` – finds the smallest length constants `c_δ` that meet every tolerance on
//!   the calibration grid and prints them (paste into `FirTolerance::length_constant`).
//! * `figure-data <out-dir>` – exports the data behind the design document's figures as JSON.

mod calibrate;
mod figures;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("calibrate-fir") => calibrate::run(),
        Some("figure-data") => {
            let out = args.get(1).map(String::as_str).unwrap_or("docs/theory/data");
            figures::run(std::path::Path::new(out));
        }
        _ => {
            eprintln!("usage: orthogon-tools <calibrate-fir | figure-data [out-dir]>");
            std::process::exit(2);
        }
    }
}
