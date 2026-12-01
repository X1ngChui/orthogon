//! Figure data, computed with the implementation itself.

use orthogon_dsp::design::{
    FirTolerance, FocusSlope, FocusSpec, HilbertDesign, antisymmetric_amplitude,
};
use orthogon_dsp::iir::Biquad;
use orthogon_dsp::{IirOrder, IirSet, IirSpec};
use realfft::num_complex::Complex;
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

    iir(out, fs);
}

/// Zero-latency engine at 48 kHz, fe = 10 Hz, automatic order: quadrature error, group delay of
/// the mid path, and the level difference with a naive band-pass versus the Linkwitz–Riley
/// focus (theorem "Quadrature with a Linkwitz–Riley focus").
fn iir(out: &Path, fs: f64) {
    let design = |focus| {
        IirSet::design(&IirSpec {
            sample_rate: fs,
            accuracy_edge_hz: 10.0,
            order: IirOrder::Auto,
            focus,
        })
    };
    let lr4 = FocusSpec {
        low_hz: Some(30.0),
        high_hz: Some(250.0),
        slope: FocusSlope::Db24,
    };
    let (off, focus) = (design(FocusSpec::OFF), design(lr4));
    let w = |f: f64| 2.0 * PI * f / fs;
    let prod =
        |s: &[Biquad], f: f64| -> Complex<f64> { s.iter().map(|b| b.response(w(f))).product() };

    let f_err = logspace(5.0, fs / 2.0 - 5.0, 1500);
    let err: Vec<f64> = f_err
        .iter()
        .map(|&f| {
            let (u, v) = off.pair.response(w(f));
            (v / u).arg().to_degrees() + 90.0
        })
        .collect();

    // Group delay −dφ/dω of the mid path U·P_f (central difference of the phase).
    let f_gd = logspace(5.0, 500.0, 600);
    let gd = |set: &IirSet| -> Vec<f64> {
        let mid = |f: f64| set.pair.response(w(f)).0 * prod(&set.profile.p, f);
        f_gd.iter()
            .map(|&f| {
                let df = 1e-3 * f;
                let dphi = (mid(f + df) / mid(f - df)).arg();
                -dphi / (w(f + df) - w(f - df)) / fs * 1000.0
            })
            .collect()
    };

    // ILD at θ = 90°, λ = 0, σ = −1: naive (Butterworth band-pass on the side only) and LR focus.
    let f_ild = logspace(5.0, 2000.0, 1200);
    let bp = [
        Biquad::butter2_highpass(30.0, fs),
        Biquad::butter2_lowpass(250.0, fs),
    ];
    let ild = |naive: bool| -> Vec<f64> {
        f_ild
            .iter()
            .map(|&f| {
                let (u, v) = focus.pair.response(w(f));
                let (m, s) = if naive {
                    (u, -(v * prod(&bp, f)))
                } else {
                    (
                        u * prod(&focus.profile.p, f),
                        -(v * prod(&focus.profile.q, f)),
                    )
                };
                20.0 * ((m + s).norm() / (m - s).norm()).log10()
            })
            .collect()
    };
    write(
        out,
        "iir.json",
        json!({
            "fs": fs, "fe": 10.0, "n": off.order(), "eps_deg": off.pair.eps_rad.to_degrees(),
            "ild_bound_db": off.pair.ild_bound_db(),
            "f_err": f_err, "err_deg": err,
            "f_gd": f_gd, "gd_off_ms": gd(&off), "gd_focus_ms": gd(&focus),
            "f_ild": f_ild, "ild_naive_db": ild(true), "ild_lr_db": ild(false),
        }),
    );
}
