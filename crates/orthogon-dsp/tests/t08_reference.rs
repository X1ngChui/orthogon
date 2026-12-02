//! Test-matrix row 8: reference mode of the zero-latency engine (proposition "Reference mode").
//!
//! A companion track `k` (stereo) is processed in reference mode, the sub `x` (stereo) by the
//! processor with λ = 0, φ0 = 0 and random automation of θ and σ (and κ on or off). The mono
//! fold-down of the mix must be the all-pass `U·P_f` applied to the unprocessed mono mix,
//! computed independently with plain scalar filters from the designed coefficients. Both
//! processors run on the host's single-precision path.

mod common;

use common::verify::Row;
use common::*;
use orthogon_dsp::{
    AutoParams, IirOrder, IirSet, Monitor, Orientation, Processor, ProcessorConfig, Source,
};

/// Runs a processor on `f32` buffers, with fresh random automation every 1–2000 samples.
fn run(
    set: &IirSet,
    monitor: Monitor,
    keep_side: bool,
    l: &[f64],
    r: &[f64],
    seed: u64,
) -> (Vec<f64>, Vec<f64>) {
    let mut p = Processor::new(
        ProcessorConfig::new(FS),
        Box::new(set.clone()),
        // λ = 0 from the first sample (the proposition's hypothesis; the default is ½).
        AutoParams {
            level_law: 0.0,
            keep_input_side: keep_side,
            ..AutoParams::default()
        },
        Source::Mid,
        monitor,
    );
    let mut fl: Vec<f32> = l.iter().map(|&v| v as f32).collect();
    let mut fr: Vec<f32> = r.iter().map(|&v| v as f32).collect();
    let mut rng = Rand::new(seed);
    let mut i = 0;
    while i < fl.len() {
        let len = (1 + rng.below(2000)).min(fl.len() - i);
        p.set_params(AutoParams {
            width: rng.uniform(),
            level_law: 0.0,
            mono_phase_deg: 0.0,
            orientation: if rng.uniform() < 0.5 {
                Orientation::LeftLeads
            } else {
                Orientation::RightLeads
            },
            keep_input_side: keep_side,
            output_gain_db: 0.0,
        });
        p.process_f32_in_place(&mut fl[i..i + len], &mut fr[i..i + len]);
        i += len;
    }
    (
        fl.iter().map(|&v| f64::from(v)).collect(),
        fr.iter().map(|&v| f64::from(v)).collect(),
    )
}

#[test]
fn row08_iir_reference() {
    let mut row = Row::new(
        8,
        "row08_iir_reference",
        "IIR",
        "Reference mode",
        "48 and 96 kHz, fe ∈ {10, 20} Hz, automatic order and n = 6, focus off / LR4 / LR2 / \
         low-only / high-only; 3 s stereo kick-like noise (40–150 Hz) in reference mode plus a \
         stereo two-tone sub processed with λ = 0, φ0 = 0, random θ and σ automation, κ on and \
         off; f32 host path; mono of the mix against U·P_f of the unprocessed mono mix \
         (independent scalar filters)",
        "max |Δ| ≤ 2^-20 · max |mono mix|",
        "relative",
    );
    for fs in [48_000.0, 96_000.0] {
        let n = (3.0 * fs) as usize;
        let k_l = band_noise(n, fs, 40.0, 150.0, 11, 0.6);
        let k_r = band_noise(n, fs, 40.0, 150.0, 12, 0.6);
        let x_l: Vec<f64> = two_tone(n, fs).iter().map(|v| 0.8 * v).collect();
        let x_r: Vec<f64> = two_tone(n, fs)
            .iter()
            .zip(band_noise(n, fs, 30.0, 90.0, 13, 0.2))
            .map(|(a, b)| 0.7 * a + b)
            .collect();
        let mix: Vec<f64> = (0..n)
            .map(|i| 0.5 * (k_l[i] + k_r[i] + x_l[i] + x_r[i]))
            .collect();
        let peak = max_abs(&mix);
        for fe in [10.0, 20.0] {
            for order in [IirOrder::Auto, IirOrder::Fixed(6)] {
                for (fname, focus) in focus_cases() {
                    let set = iir_set(fs, fe, order, focus);
                    let expected =
                        filter_allpass(&set.pair.u, false, &filter_biquads(&set.profile.p, &mix));
                    for keep in [true, false] {
                        let (kl, kr) = run(&set, Monitor::Reference, keep, &k_l, &k_r, 1);
                        let (sl, sr) = run(&set, Monitor::Stereo, keep, &x_l, &x_r, 2);
                        let worst = (0..n)
                            .map(|i| (0.5 * (kl[i] + kr[i] + sl[i] + sr[i]) - expected[i]).abs())
                            .fold(0.0, f64::max);
                        row.case(
                            format!(
                                "{} kHz, fe {fe} Hz, n {} ({order:?}), {fname}, κ {}",
                                fs / 1000.0,
                                set.order(),
                                if keep { "on" } else { "off" }
                            ),
                            worst / peak,
                            2f64.powi(-20),
                        );
                    }
                }
            }
        }
    }
    row.finish();
}
