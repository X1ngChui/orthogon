//! Plug-in integration row 16: structural changes involving the zero-latency engine.
//!
//! A new zero-latency coefficient set starts with its filters at rest; the processor runs it
//! alongside the active configuration for its warm-up time before fading it in. This test
//! compares the processor's output across such a change with the ideal one: the same fades
//! applied to two processors that ran with the old and the new design from the start. The
//! residual is the start-up error of the new filters left after the warm-up.

mod common;

use common::verify::Row;
use common::*;
use orthogon_dsp::design::{FirTolerance, FocusSlope, FocusSpec};
use orthogon_dsp::params::SMOOTHING_SECONDS;
use orthogon_dsp::{
    AutoParams, Design, DesignSpec, FirDesignSpec, IirOrder, IirSpec, Monitor, Processor,
    ProcessorConfig, Source,
};

fn run(design: Design, x_l: &[f64], x_r: &[f64], change: Option<(usize, Design)>) -> Vec<f64> {
    let mut p = Processor::new(
        ProcessorConfig::new(FS),
        design,
        AutoParams::default(),
        Source::Mid,
        Monitor::Stereo,
    );
    let n = x_l.len();
    let (mut ol, mut or) = (vec![0.0; n], vec![0.0; n]);
    let split = change.as_ref().map_or(n, |c| c.0);
    p.process(
        &x_l[..split],
        &x_r[..split],
        &mut ol[..split],
        &mut or[..split],
    );
    if let Some((_, d)) = change {
        p.submit(d);
        p.process(
            &x_l[split..],
            &x_r[split..],
            &mut ol[split..],
            &mut or[split..],
        );
    }
    ol.into_iter().chain(or).collect()
}

#[test]
fn row16_zero_latency_structural_changes() {
    let mut row = Row::new(
        16,
        "row16_iir_changes",
        "IIR",
        "Structural changes with the zero-latency engine",
        "48 kHz, 6 s of noise band-limited to 15–400 Hz (L and R different); a new design \
         submitted at 1 s: zero latency → zero latency (new focus band, new fe, new order), \
         linear phase → zero latency and back; output against the same fades applied to two \
         processors that ran with the old and the new design from the start",
        "max |Δ| ≤ 1e-4 · max |input| (−80 dB)",
        "relative",
    );
    let n = 6 * FS as usize;
    let x_l = band_noise(n, FS, 15.0, 400.0, 5, 0.9);
    let x_r = band_noise(n, FS, 15.0, 400.0, 6, 0.9);
    let peak = max_abs(&x_l).max(max_abs(&x_r));
    let fade = (SMOOTHING_SECONDS * FS).round() as usize;
    let lr4 = FocusSpec {
        low_hz: Some(30.0),
        high_hz: Some(250.0),
        slope: FocusSlope::Db24,
    };
    let iir = |fe: f64, order, focus| {
        DesignSpec::Iir(IirSpec {
            sample_rate: FS,
            accuracy_edge_hz: fe,
            order,
            focus,
        })
    };
    let fir = DesignSpec::Fir(FirDesignSpec {
        sample_rate: FS,
        accuracy_edge_hz: 20.0,
        tolerance: FirTolerance::Db0p1,
        focus: FocusSpec::OFF,
        block_size: B,
    });
    let cases = [
        (
            "IIR focus off → LR4 30–250 Hz",
            iir(10.0, IirOrder::Auto, FocusSpec::OFF),
            iir(10.0, IirOrder::Auto, lr4),
        ),
        (
            "IIR fe 10 → 20 Hz",
            iir(10.0, IirOrder::Auto, lr4),
            iir(20.0, IirOrder::Auto, lr4),
        ),
        (
            "IIR fe 20 → 5 Hz",
            iir(20.0, IirOrder::Auto, FocusSpec::OFF),
            iir(5.0, IirOrder::Auto, FocusSpec::OFF),
        ),
        (
            "IIR n 6 → 16",
            iir(10.0, IirOrder::Fixed(6), FocusSpec::OFF),
            iir(10.0, IirOrder::Fixed(16), FocusSpec::OFF),
        ),
        ("linear phase → IIR", fir, iir(10.0, IirOrder::Auto, lr4)),
        ("IIR → linear phase", iir(10.0, IirOrder::Auto, lr4), fir),
    ];
    let at = FS as usize;
    for (name, old, new) in cases {
        let actual = run(old.design(), &x_l, &x_r, Some((at, new.design())));
        let a = run(old.design(), &x_l, &x_r, None);
        let b = run(new.design(), &x_l, &x_r, None);
        let warm = match new.design() {
            Design::Iir(s) => s.warmup(),
            Design::Fir(_) => 0,
        };
        let start = at + warm;
        let cross = matches!((old, new), (DesignSpec::Iir(_), DesignSpec::Iir(_)));
        // Ideal output: the processor's fades applied to the two reference runs.
        let ideal = |j: usize, a: f64, b: f64| -> f64 {
            if j < start {
                a
            } else if cross {
                let t = ((j - start + 1) as f64 / fade as f64).min(1.0);
                (1.0 - t) * a + t * b
            } else if j < start + fade {
                (1.0 - (j - start + 1) as f64 / fade as f64) * a
            } else {
                ((j - start - fade + 1) as f64 / fade as f64).min(1.0) * b
            }
        };
        let worst = (0..2 * n)
            .map(|k| {
                let j = k % n;
                (actual[k] - ideal(j, a[k], b[k])).abs()
            })
            .fold(0.0, f64::max);
        row.case(
            format!(
                "{name}: warm-up {warm} samples ({:.0} ms)",
                1000.0 * warm as f64 / FS
            ),
            worst / peak,
            1e-4,
        );
    }
    row.finish();
}
