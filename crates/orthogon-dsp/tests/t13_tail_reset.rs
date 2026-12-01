//! Plug-in integration rows 13 (tail length) and 14 (reset).
//!
//! Row 13: once the input has been zero for the reported tail length, the output is exactly
//! zero, so a host that stops processing after the tail truncates nothing.
//! Row 14: after a reset no earlier audio reaches the output, and the processor behaves exactly
//! like a newly created one with the same settings (history, fades and smoothers cleared).

mod common;

use common::verify::Row;
use common::*;
use orthogon_dsp::design::{FirTolerance, FocusSlope, FocusSpec};
use orthogon_dsp::{
    AutoParams, FirKernelSet, Monitor, Orientation, Processor, ProcessorConfig, Source,
};

fn random_params(rng: &mut Rand) -> AutoParams {
    AutoParams {
        width: rng.uniform(),
        level_law: rng.uniform(),
        mono_phase_deg: rng.range(-180.0, 180.0),
        orientation: if rng.uniform() < 0.5 {
            Orientation::LeftLeads
        } else {
            Orientation::RightLeads
        },
        keep_input_side: rng.uniform() < 0.5,
        output_gain_db: rng.range(-12.0, 12.0),
    }
}

fn design(fs: f64, fe: f64, tol: FirTolerance, focus: FocusSpec) -> Box<FirKernelSet> {
    Box::new(FirKernelSet::design(&orthogon_dsp::FirDesignSpec {
        sample_rate: fs,
        accuracy_edge_hz: fe,
        tolerance: tol,
        focus,
        block_size: B,
    }))
}

const FOCUS: FocusSpec = FocusSpec {
    low_hz: Some(30.0),
    high_hz: Some(250.0),
    slope: FocusSlope::Db24,
};

#[test]
fn row13_output_is_zero_after_the_reported_tail() {
    let mut row = Row::new(
        13,
        "row13_tail",
        "FIR",
        "Tail length",
        "Noise burst ending at a random offset within the block, then silence; random automatable \
         parameters, all sources and monitors, focus on/off, 44.1–192 kHz, and a latency change \
         started at the end of the burst; count non-zero output samples later than the reported \
         tail after the last non-zero input sample",
        "0 non-zero samples after the tail",
        "samples",
    );
    let mut rng = Rand::new(11);
    let configs = [
        (44_100.0, 20.0, FirTolerance::Db0p1, FocusSpec::OFF),
        (48_000.0, 20.0, FirTolerance::Db0p1, FOCUS),
        (48_000.0, 5.0, FirTolerance::Db0p01, FOCUS),
        (96_000.0, 60.0, FirTolerance::Db1, FocusSpec::OFF),
        (192_000.0, 10.0, FirTolerance::Db0p5, FOCUS),
    ];
    let monitors = [
        Monitor::Stereo,
        Monitor::Mono,
        Monitor::Side,
        Monitor::Reference,
    ];
    let sources = [Source::Mid, Source::Left, Source::Right];
    for (k, &(fs, fe, tol, focus)) in configs.iter().enumerate() {
        let set = design(fs, fe, tol, focus);
        for (m, &monitor) in monitors.iter().enumerate() {
            let source = sources[(k + m) % 3];
            let mut p = Processor::new(
                ProcessorConfig::new(fs),
                set.clone(),
                random_params(&mut rng),
                source,
                monitor,
            );
            // Latency change at the end of the burst in one case per configuration.
            let fade_case = m == 0;
            let burst = 3 * B + rng.below(B);
            let tail = p.tail_samples();
            let n = burst + 2 * tail + 4 * B;
            let mut l = white_noise(n, 100 + k as u64, 0.7);
            let mut r = white_noise(n, 200 + m as u64, 0.7);
            l[burst..].fill(0.0);
            r[burst..].fill(0.0);
            let (mut ol, mut or) = (vec![0.0; n], vec![0.0; n]);
            let mut i = 0;
            let mut tail_now = tail;
            while i < n {
                let mut len = (1 + rng.below(700)).min(n - i);
                if i < burst {
                    len = len.min(burst - i);
                }
                if fade_case && i == burst {
                    p.submit_kernels(design(fs, fe * 1.5, FirTolerance::Db0p1, FocusSpec::OFF));
                }
                let rg = i..i + len;
                p.process(
                    &l[rg.clone()],
                    &r[rg.clone()],
                    &mut ol[rg.clone()],
                    &mut or[rg],
                );
                tail_now = tail_now.max(p.tail_samples());
                while p.take_retired().is_some() {}
                i += len;
            }
            let last_in = burst - 1;
            let last_out = ol
                .iter()
                .zip(&or)
                .rposition(|(a, b)| *a != 0.0 || *b != 0.0)
                .expect("output is not silent");
            let late = ol[last_in + tail_now..]
                .iter()
                .chain(&or[last_in + tail_now..])
                .filter(|v| **v != 0.0)
                .count();
            row.case(
                format!(
                    "{} kHz, fe {fe} Hz, {:?}, {} focus, {source:?}/{monitor:?}{}: last non-zero \
                     output {} samples after the input, tail {tail_now}",
                    fs / 1000.0,
                    tol,
                    if focus.is_on() { "with" } else { "no" },
                    if fade_case { ", latency change" } else { "" },
                    last_out - last_in,
                ),
                late as f64,
                0.0,
            );
        }
    }
    row.finish();
}

#[test]
fn row14_reset_clears_all_state() {
    let mut row = Row::new(
        14,
        "row14_reset",
        "FIR",
        "Reset",
        "Process noise with parameter ramps, a pending crossfade or a fade-out/in in progress, then \
         reset: (a) count non-zero output samples for silent input after the reset; (b) count \
         samples that differ from a newly created processor with the same settings, for new input",
        "0 samples",
        "samples",
    );
    let set = design(FS, 20.0, FirTolerance::Db0p1, FocusSpec::OFF);
    let same_latency = design(FS, 20.0, FirTolerance::Db0p1, FOCUS);
    let other_latency = design(FS, 35.0, FirTolerance::Db0p5, FOCUS);
    let mut rng = Rand::new(23);
    let x_l = white_noise(40_000, 1, 0.8);
    let x_r = white_noise(40_000, 2, 0.8);
    let y_l = band_noise(30_000, FS, 20.0, 300.0, 3, 0.8);
    let y_r = band_noise(30_000, FS, 20.0, 300.0, 4, 0.8);

    // (state before the reset, kernel set submitted shortly before it, samples processed after
    // the submission)
    let cases: [(&str, Option<&Box<FirKernelSet>>, usize); 4] = [
        ("steady state", None, 0),
        ("during parameter ramps", None, 0),
        (
            "during an equal-latency crossfade",
            Some(&same_latency),
            300,
        ),
        (
            "during a fade-out before a latency change",
            Some(&other_latency),
            300,
        ),
    ];
    for (c, &(label, submit, after)) in cases.iter().enumerate() {
        let start = random_params(&mut rng);
        let target = random_params(&mut rng);
        let mut p = Processor::new(
            ProcessorConfig::new(FS),
            set.clone(),
            start,
            Source::Left,
            Monitor::Stereo,
        );
        let (mut ol, mut or) = (vec![0.0; x_l.len()], vec![0.0; x_l.len()]);
        let split = x_l.len() - 1500;
        p.process(
            &x_l[..split],
            &x_r[..split],
            &mut ol[..split],
            &mut or[..split],
        );
        p.set_params(target);
        if c != 1 {
            // Let the 20 ms ramps finish (960 samples).
            let rg = split..split + 1000;
            p.process(&x_l[rg.clone()], &x_r[rg], &mut ol[..1000], &mut or[..1000]);
        }
        if let Some(k) = submit {
            p.submit_kernels(k.clone());
            p.process(
                &x_l[..after],
                &x_r[..after],
                &mut ol[..after],
                &mut or[..after],
            );
            assert!(
                p.is_transitioning(),
                "{label}: the fade should still be running"
            );
        } else {
            p.process(&x_l[..200], &x_r[..200], &mut ol[..200], &mut or[..200]);
        }
        p.reset();
        while p.take_retired().is_some() {}

        // (a) Silence in, silence out.
        let zeros = vec![0.0; 2 * p.tail_samples()];
        let (mut zl, mut zr) = (vec![1.0; zeros.len()], vec![1.0; zeros.len()]);
        p.process(&zeros, &zeros, &mut zl, &mut zr);
        let stale = zl.iter().chain(&zr).filter(|v| **v != 0.0).count();
        row.case(
            format!("(a) {label}: non-zero output after reset"),
            stale as f64,
            0.0,
        );

        // (b) Same as a fresh processor with the active kernel set and the target parameters.
        let active = Box::new(p.active_set().clone());
        p.reset();
        let mut fresh = Processor::new(
            ProcessorConfig::new(FS),
            active,
            target,
            Source::Left,
            Monitor::Stereo,
        );
        let n = y_l.len();
        let (mut al, mut ar) = (vec![0.0; n], vec![0.0; n]);
        let (mut bl, mut br) = (vec![0.0; n], vec![0.0; n]);
        p.process(&y_l, &y_r, &mut al, &mut ar);
        fresh.process(&y_l, &y_r, &mut bl, &mut br);
        let differ = al
            .iter()
            .zip(&bl)
            .chain(ar.iter().zip(&br))
            .filter(|(a, b)| a != b)
            .count();
        assert!(max_abs(&al) > 0.01, "{label}: output after reset is silent");
        row.case(
            format!("(b) {label}: samples differing from a new processor"),
            differ as f64,
            0.0,
        );
    }
    row.finish();
}
