//! Plug-in integration row 12: the output does not depend on the host's block sizes.
//!
//! The convolution block `B` is internal; host buffers of any length are cut at block and fade
//! boundaries inside the processor. Every run below feeds the same input and applies the same
//! events (parameter changes, kernel sets, source, monitor, reset) at the same sample positions,
//! and only the host block sizes differ: one call per segment between events (the single-call
//! reference), block size 1, random sizes, fixed odd sizes, and very large blocks. The outputs
//! must be identical (`==` on every sample).

mod common;

use common::verify::Row;
use common::*;
use orthogon_dsp::design::{FirTolerance, FocusSlope, FocusSpec};
use orthogon_dsp::{
    AutoParams, DesignSpec, FirDesignSpec, IirOrder, IirSpec, Monitor, Orientation, Processor,
    ProcessorConfig, Source,
};

#[derive(Clone, Copy, Debug)]
enum Event {
    Params(AutoParams),
    Source(Source),
    Monitor(Monitor),
    /// Index into the list of kernel sets.
    Kernels(usize),
    Reset,
}

#[derive(Clone, Copy, Debug)]
enum Split {
    /// One call per segment between events.
    Single,
    /// Every call has this length (cut at events).
    Fixed(usize),
    /// Uniformly random lengths in `1..=max` (cut at events).
    Random { seed: u64, max: usize },
}

impl Split {
    fn label(self) -> String {
        match self {
            Split::Single => "single call per segment".into(),
            Split::Fixed(n) => format!("block size {n}"),
            Split::Random { max, .. } => format!("random block sizes 1..={max}"),
        }
    }
}

/// Designs used by the scripts: [0..4) linear phase, [4..7) zero latency.
fn designs() -> Vec<DesignSpec> {
    let focus = |lo: f64, hi: f64, slope| FocusSpec {
        low_hz: Some(lo),
        high_hz: Some(hi),
        slope,
    };
    let fir = |fe: f64, tolerance, focus| {
        DesignSpec::Fir(FirDesignSpec {
            sample_rate: FS,
            accuracy_edge_hz: fe,
            tolerance,
            focus,
            block_size: B,
        })
    };
    let iir = |fe: f64, order, focus| {
        DesignSpec::Iir(IirSpec {
            sample_rate: FS,
            accuracy_edge_hz: fe,
            order,
            focus,
        })
    };
    vec![
        fir(20.0, FirTolerance::Db0p1, FocusSpec::OFF),
        // Same latency as [0]: crossfade.
        fir(
            20.0,
            FirTolerance::Db0p1,
            focus(30.0, 250.0, FocusSlope::Db24),
        ),
        // Different latency: fade out / swap / fade in.
        fir(
            30.0,
            FirTolerance::Db0p5,
            focus(45.0, 400.0, FocusSlope::Db12),
        ),
        fir(12.0, FirTolerance::Db0p01, FocusSpec::OFF),
        iir(10.0, IirOrder::Auto, focus(30.0, 250.0, FocusSlope::Db24)),
        iir(20.0, IirOrder::Auto, FocusSpec::OFF),
        iir(
            10.0,
            IirOrder::Fixed(6),
            focus(45.0, 400.0, FocusSlope::Db12),
        ),
    ]
}

fn params(width: f64, lambda: f64, phi: f64, right: bool, keep: bool, gain: f64) -> AutoParams {
    AutoParams {
        width,
        level_law: lambda,
        mono_phase_deg: phi,
        orientation: if right {
            Orientation::RightLeads
        } else {
            Orientation::LeftLeads
        },
        keep_input_side: keep,
        output_gain_db: gain,
    }
}

/// Events at fixed positions, including ones that fall inside fades and inside blocks.
fn script() -> Vec<(usize, Event)> {
    vec![
        (
            10_007,
            Event::Params(params(0.4, 0.5, 30.0, true, false, -3.0)),
        ),
        (
            10_500,
            Event::Params(params(0.9, 0.2, -60.0, false, true, 2.5)),
        ),
        (20_011, Event::Source(Source::Left)),
        (20_011, Event::Monitor(Monitor::Mono)),
        (20_300, Event::Kernels(1)),
        (30_103, Event::Monitor(Monitor::Stereo)),
        (40_000, Event::Kernels(2)),
        (
            40_700,
            Event::Params(params(1.0, 0.0, 0.0, false, true, 0.0)),
        ),
        (60_001, Event::Monitor(Monitor::Reference)),
        (61_000, Event::Source(Source::Right)),
        (70_123, Event::Reset),
        (70_123, Event::Monitor(Monitor::Side)),
        (80_002, Event::Kernels(3)),
        (
            80_002,
            Event::Params(params(0.7, 1.0, 45.0, true, false, -6.0)),
        ),
        (100_000, Event::Kernels(0)),
        (100_256, Event::Source(Source::Mid)),
        (100_256, Event::Monitor(Monitor::Stereo)),
    ]
}

/// Events for the zero-latency engine: coefficient changes (warm-up and crossfade), a newer
/// design cutting a warm-up short, engine switches both ways, a reset during a warm-up.
fn script_iir() -> Vec<(usize, Event)> {
    vec![
        (
            10_007,
            Event::Params(params(0.4, 0.5, 30.0, true, false, -3.0)),
        ),
        (15_000, Event::Kernels(5)),
        (20_011, Event::Source(Source::Left)),
        (30_000, Event::Kernels(6)),
        (33_000, Event::Kernels(4)),
        (60_000, Event::Kernels(0)),
        (61_000, Event::Monitor(Monitor::Reference)),
        (80_000, Event::Kernels(5)),
        (85_000, Event::Reset),
        (
            100_000,
            Event::Params(params(0.9, 1.0, -45.0, false, true, 2.0)),
        ),
        (120_000, Event::Kernels(6)),
        (130_000, Event::Monitor(Monitor::Stereo)),
        (150_000, Event::Kernels(1)),
    ]
}

fn apply(p: &mut Processor, e: Event, sets: &[DesignSpec]) {
    match e {
        Event::Params(a) => p.set_params(a),
        Event::Source(s) => p.set_source(s),
        Event::Monitor(m) => p.set_monitor(m),
        Event::Kernels(k) => p.submit(sets[k].design()),
        Event::Reset => p.reset(),
    }
}

/// Runs the processor over the input with the given events and host block sizes.
/// `f32` selects the host-precision path (`process_f32_in_place`).
fn run(
    l: &[f64],
    r: &[f64],
    initial: usize,
    events: &[(usize, Event)],
    split: Split,
    f32_path: bool,
) -> (Vec<f64>, Vec<f64>) {
    let sets = designs();
    let mut p = Processor::new(
        ProcessorConfig::new(FS),
        sets[initial].design(),
        AutoParams::default(),
        Source::Mid,
        Monitor::Stereo,
    );
    let n = l.len();
    let (mut out_l, mut out_r) = (vec![0.0; n], vec![0.0; n]);
    let (mut fl, mut fr): (Vec<f32>, Vec<f32>) = (
        l.iter().map(|&v| v as f32).collect(),
        r.iter().map(|&v| v as f32).collect(),
    );
    let mut rng = match split {
        Split::Random { seed, .. } => Some(Rand::new(seed)),
        _ => None,
    };
    let (mut i, mut next_event) = (0usize, 0usize);
    while i < n {
        while next_event < events.len() && events[next_event].0 == i {
            apply(&mut p, events[next_event].1, &sets);
            next_event += 1;
        }
        let to_event = events.get(next_event).map_or(n, |&(pos, _)| pos.min(n)) - i;
        let len = match split {
            Split::Single => to_event,
            Split::Fixed(k) => k.min(to_event),
            Split::Random { max, .. } => (1 + rng.as_mut().unwrap().below(max)).min(to_event),
        };
        let rg = i..i + len;
        if f32_path {
            p.process_f32_in_place(&mut fl[rg.clone()], &mut fr[rg.clone()]);
        } else {
            p.process(
                &l[rg.clone()],
                &r[rg.clone()],
                &mut out_l[rg.clone()],
                &mut out_r[rg.clone()],
            );
        }
        while p.take_retired().is_some() {}
        i += len;
    }
    if f32_path {
        out_l = fl.iter().map(|&v| f64::from(v)).collect();
        out_r = fr.iter().map(|&v| f64::from(v)).collect();
    }
    (out_l, out_r)
}

/// Number of samples that differ (`!=`) between two runs, and the largest difference.
fn compare(a: &(Vec<f64>, Vec<f64>), b: &(Vec<f64>, Vec<f64>)) -> (usize, f64) {
    let mut count = 0;
    let mut worst = 0.0f64;
    for (x, y) in a.0.iter().zip(&b.0).chain(a.1.iter().zip(&b.1)) {
        if x != y {
            count += 1;
            worst = worst.max((x - y).abs());
        }
    }
    (count, worst)
}

#[test]
fn row12_output_independent_of_host_block_size() {
    let mut row = Row::new(
        12,
        "row12_host_blocks",
        "FIR",
        "Host block sizes",
        "Same input and events at the same sample positions (parameter changes, kernel sets with \
         equal and different latency, source, monitor, reset); host block size 1, random sizes \
         (1–64, 1–4096), fixed odd sizes, and very large blocks (up to 2^20 samples in one call), \
         compared with one call per segment between events; f64 and f32 paths",
        "identical output (number of differing samples = 0)",
        "samples",
    );

    // Event script over 2.5 s of band-limited noise plus a sub sine, different in L and R.
    let n = 120_000;
    let l: Vec<f64> = band_noise(n, FS, 20.0, 400.0, 1, 0.5)
        .iter()
        .zip(sine(n, FS, 45.0, 0.3, 0.0))
        .map(|(a, b)| a + b)
        .collect();
    let r = band_noise(n, FS, 20.0, 400.0, 2, 0.5);
    let events = script();
    let splits = [
        Split::Fixed(1),
        Split::Random { seed: 3, max: 64 },
        Split::Random { seed: 4, max: 4096 },
        Split::Fixed(255),
        Split::Fixed(257),
        Split::Fixed(1023),
    ];
    for f32_path in [false, true] {
        let path = if f32_path { "f32" } else { "f64" };
        let reference = run(&l, &r, 0, &events, Split::Single, f32_path);
        assert!(max_abs(&reference.0) > 0.1, "reference output is silent");
        for split in splits {
            let (count, worst) = compare(&reference, &run(&l, &r, 0, &events, split, f32_path));
            row.case(
                format!("events, {path}, {} (max |Δ| {worst:.1e})", split.label()),
                count as f64,
                0.0,
            );
        }
    }

    // No events: very large blocks. The reference is the whole signal in one call.
    let n = 1 << 20;
    let l = white_noise(n, 5, 0.5);
    let r = white_noise(n, 6, 0.5);
    for f32_path in [false, true] {
        let path = if f32_path { "f32" } else { "f64" };
        let reference = run(&l, &r, 0, &[], Split::Single, f32_path);
        for split in [
            Split::Fixed(1),
            Split::Random { seed: 7, max: 8192 },
            Split::Fixed(65_537),
            Split::Fixed(1 << 19),
        ] {
            let (count, worst) = compare(&reference, &run(&l, &r, 0, &[], split, f32_path));
            row.case(
                format!(
                    "2^20 samples, one call vs {}, {path} (max |Δ| {worst:.1e})",
                    split.label()
                ),
                count as f64,
                0.0,
            );
        }
    }
    row.finish();
}

#[test]
fn row12_iir_output_independent_of_host_block_size() {
    let mut row = Row::new(
        12,
        "row12_host_blocks_iir",
        "IIR",
        "Host block sizes",
        "As the linear-phase case, starting with the zero-latency engine: coefficient changes          with warm-up and crossfade, a newer design cutting a warm-up short, engine switches in          both directions, a reset during a warm-up, source and monitor changes; and 2^20 samples          without events in one call against host block sizes 1, random and large",
        "identical output (number of differing samples = 0)",
        "samples",
    );
    let n = 200_000;
    let l: Vec<f64> = band_noise(n, FS, 20.0, 400.0, 7, 0.5)
        .iter()
        .zip(sine(n, FS, 45.0, 0.3, 0.0))
        .map(|(a, b)| a + b)
        .collect();
    let r = band_noise(n, FS, 20.0, 400.0, 8, 0.5);
    let events = script_iir();
    for f32_path in [false, true] {
        let path = if f32_path { "f32" } else { "f64" };
        let reference = run(&l, &r, 4, &events, Split::Single, f32_path);
        assert!(max_abs(&reference.0) > 0.1, "reference output is silent");
        for split in [
            Split::Fixed(1),
            Split::Random { seed: 9, max: 64 },
            Split::Random {
                seed: 10,
                max: 4096,
            },
            Split::Fixed(257),
        ] {
            let (count, worst) = compare(&reference, &run(&l, &r, 4, &events, split, f32_path));
            row.case(
                format!("events, {path}, {} (max |Δ| {worst:.1e})", split.label()),
                count as f64,
                0.0,
            );
        }
    }
    let n = 1 << 20;
    let l = white_noise(n, 11, 0.5);
    let r = white_noise(n, 12, 0.5);
    let reference = run(&l, &r, 4, &[], Split::Single, true);
    for split in [
        Split::Fixed(1),
        Split::Random {
            seed: 13,
            max: 8192,
        },
        Split::Fixed(1 << 19),
    ] {
        let (count, worst) = compare(&reference, &run(&l, &r, 4, &[], split, true));
        row.case(
            format!(
                "2^20 samples, one call vs {}, f32 (max |Δ| {worst:.1e})",
                split.label()
            ),
            count as f64,
            0.0,
        );
    }
    row.finish();
}
