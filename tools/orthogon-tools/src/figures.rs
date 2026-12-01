//! Figure data, computed with the implementation itself.

use orthogon_dsp::design::{
    FirTolerance, FocusSlope, FocusSpec, HilbertDesign, antisymmetric_amplitude,
};
use serde_json::json;
use std::f64::consts::PI;
use std::path::Path;

fn logspace(a: f64, b: f64, n: usize) -> Vec<f64> {
    (0..n)
        .map(|i| a * (b / a).powf(i as f64 / (n - 1) as f64))
        .collect()
}

fn write(dir: &Path, name: &str, v: serde_json::Value) {
    let p = dir.join(name);
    std::fs::write(&p, serde_json::to_string(&v).expect("serialise") + "\n")
        .expect("write figure data");
    println!("wrote {}", p.display());
}

pub fn run(out: &Path) {
    std::fs::create_dir_all(out).expect("create output directory");
    let fs = 48_000.0;

    // Hilbert amplitude near DC for the calibrated designs at fe = 20 Hz.
    let f = logspace(1.0, 200.0, 600);
    let designs: Vec<_> = [FirTolerance::Db1, FirTolerance::Db0p1, FirTolerance::Db0p01]
        .into_iter()
        .map(|tol| {
            let des = HilbertDesign::new(fs, 20.0, tol);
            let h = des.taps();
            let a: Vec<f64> = f
                .iter()
                .map(|&x| antisymmetric_amplitude(&h, 2.0 * PI * x / fs))
                .collect();
            json!({"tol_db": tol.db(), "n": des.n, "beta": des.beta, "amplitude": a})
        })
        .collect();
    write(
        out,
        "fir_amplitude.json",
        json!({"fs": fs, "fe": 20.0, "freqs": f, "designs": designs}),
    );

    // Focus profile, 30–250 Hz, both slopes: unnormalised and normalised.
    let f = logspace(5.0, 2000.0, 600);
    let shapes: Vec<_> = [FocusSlope::Db24, FocusSlope::Db12]
        .into_iter()
        .map(|slope| {
            let s = FocusSpec {
                low_hz: Some(30.0),
                high_hz: Some(250.0),
                slope,
            };
            let pk = s.peak(fs);
            json!({
                "slope_db": if slope == FocusSlope::Db24 { 24 } else { 12 },
                "peak_hz": pk.freq_hz, "peak": pk.value,
                "w": f.iter().map(|&x| s.shape(x, fs)).collect::<Vec<_>>(),
                "w_norm": f.iter().map(|&x| s.normalised(x, fs)).collect::<Vec<_>>(),
            })
        })
        .collect();
    write(
        out,
        "focus.json",
        json!({"fs": fs, "freqs": f, "shapes": shapes}),
    );

    // Level laws: mono and stereo power versus width for λ ∈ {0, ½, 1}.
    let th: Vec<f64> = (0..=180).map(|i| i as f64 * 0.5).collect();
    let laws: Vec<_> = [0.0, 0.5, 1.0]
        .into_iter()
        .map(|lam| {
            let c = |t: f64| (t.to_radians() / 2.0).cos();
            json!({
                "lambda": lam,
                "mono_db": th.iter().map(|&t| lam * 20.0 * c(t).log10()).collect::<Vec<_>>(),
                "stereo_db": th.iter().map(|&t| -(1.0 - lam) * 20.0 * c(t).log10()).collect::<Vec<_>>(),
            })
        })
        .collect();
    write(out, "levels.json", json!({"theta_deg": th, "laws": laws}));
}
