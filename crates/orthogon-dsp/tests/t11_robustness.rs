//! Test-matrix row 11: robustness. No denormals, no NaN/Inf, and no allocation on the
//! processing path, including during structural parameter changes under load.
//!
//! This binary installs a counting global allocator; the counter is armed only around calls
//! that the plug-in makes on the audio thread.

mod common;

use common::verify::Row;
use common::*;
use orthogon_dsp::design::{FirTolerance, FocusSlope, FocusSpec};
use orthogon_dsp::{
    AutoParams, FirKernelSet, Monitor, Orientation, Processor, ProcessorConfig, Source,
};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};

struct CountingAlloc;

static EVENTS: AtomicUsize = AtomicUsize::new(0);
thread_local! {
    static ARMED: Cell<bool> = const { Cell::new(false) };
}

fn note() {
    if ARMED.with(Cell::get) {
        EVENTS.fetch_add(1, Ordering::Relaxed);
    }
}

// SAFETY: forwards to the system allocator; only adds a counter.
unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        note();
        // SAFETY: same contract as the caller's.
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        note();
        // SAFETY: same contract as the caller's.
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        note();
        // SAFETY: same contract as the caller's.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

/// Runs `f` with allocation counting armed on this thread; returns the number of events.
fn audio_thread<R>(f: impl FnOnce() -> R) -> (R, usize) {
    let before = EVENTS.load(Ordering::Relaxed);
    ARMED.with(|a| a.set(true));
    let r = f();
    ARMED.with(|a| a.set(false));
    (r, EVENTS.load(Ordering::Relaxed) - before)
}

fn bad_samples(x: &[f32]) -> usize {
    x.iter()
        .filter(|v| !v.is_finite() || v.is_subnormal())
        .count()
}

#[test]
fn row11_fir_robustness() {
    let mut row = Row::new(
        11,
        "row11_fir_robustness",
        "FIR",
        "Robustness",
        "(a) 1 s full-scale noise burst then 60 s silence; (b) NaN/±Inf/f32::MAX injected into the \
         input; (c) 30 s of noise with random sub-block sizes, random automation, and random \
         structural changes (kernel sets with different fe/tolerance/focus, source, monitor); \
         allocation events counted on the processing calls",
        "no NaN/Inf, no subnormal output, silence decays to exact zero, 0 allocation events",
        "count",
    );
    let set = kernel_set(FS, 20.0, FirTolerance::Db0p1, FocusSpec::OFF);
    let cfg = ProcessorConfig::new(FS);

    // (a) Silence after a burst.
    let mut p = Processor::new(
        cfg,
        set.clone(),
        AutoParams::default(),
        Source::Mid,
        Monitor::Stereo,
    );
    let burst: Vec<f32> = white_noise(FS as usize, 1, 1.0)
        .iter()
        .map(|&v| v as f32)
        .collect();
    let (mut l, mut r) = (burst.clone(), burst.clone());
    let ((), a1) = audio_thread(|| p.process_f32_in_place(&mut l, &mut r));
    let mut bad = bad_samples(&l) + bad_samples(&r);
    let mut nonzero_tail = 0usize;
    let mut allocs = a1;
    let block = 512;
    let tail_start = set.latency() + set.hilbert.n;
    let (mut zl, mut zr) = (vec![0.0f32; block], vec![0.0f32; block]);
    for i in 0..(60 * FS as usize / block) {
        zl.fill(0.0);
        zr.fill(0.0);
        let ((), a) = audio_thread(|| p.process_f32_in_place(&mut zl, &mut zr));
        allocs += a;
        bad += bad_samples(&zl) + bad_samples(&zr);
        if i * block > tail_start {
            nonzero_tail += zl.iter().chain(&zr).filter(|v| **v != 0.0).count();
        }
    }
    row.case(
        "(a) burst + 60 s silence: NaN/Inf/subnormal samples",
        bad as f64,
        0.0,
    );
    row.case(
        "(a) non-zero samples after the kernel span",
        nonzero_tail as f64,
        0.0,
    );
    row.case("(a) allocation events", allocs as f64, 0.0);

    // (b) Non-finite input.
    let mut p = Processor::new(
        cfg,
        set.clone(),
        AutoParams::default(),
        Source::Mid,
        Monitor::Stereo,
    );
    let mut x: Vec<f32> = white_noise(FS as usize, 2, 0.5)
        .iter()
        .map(|&v| v as f32)
        .collect();
    for (i, v) in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::MAX]
        .into_iter()
        .enumerate()
    {
        x[1000 + 7919 * i] = v;
    }
    let (mut l, mut r) = (x.clone(), x.clone());
    let ((), a) = audio_thread(|| p.process_f32_in_place(&mut l, &mut r));
    // f32::MAX is finite but its widened output may overflow f32; it must not produce NaN.
    let nan = l.iter().chain(&r).filter(|v| v.is_nan()).count();
    row.case("(b) NaN in output after NaN/Inf/MAX input", nan as f64, 0.0);
    row.case("(b) allocation events", a as f64, 0.0);

    // (c) Structural changes under load.
    let designs: Vec<Box<FirKernelSet>> = [
        (20.0, FirTolerance::Db0p1, FocusSpec::OFF),
        (
            20.0,
            FirTolerance::Db0p1,
            FocusSpec {
                low_hz: Some(30.0),
                high_hz: Some(250.0),
                slope: FocusSlope::Db24,
            },
        ),
        (
            20.0,
            FirTolerance::Db0p1,
            FocusSpec {
                low_hz: Some(45.0),
                high_hz: Some(400.0),
                slope: FocusSlope::Db12,
            },
        ),
        (10.0, FirTolerance::Db0p01, FocusSpec::OFF),
        (
            60.0,
            FirTolerance::Db1,
            FocusSpec {
                low_hz: None,
                high_hz: Some(150.0),
                slope: FocusSlope::Db24,
            },
        ),
        (
            5.0,
            FirTolerance::Db0p01,
            FocusSpec {
                low_hz: Some(15.0),
                high_hz: Some(90.0),
                slope: FocusSlope::Db24,
            },
        ),
    ]
    .iter()
    .map(|&(fe, tol, focus)| kernel_set(FS, fe, tol, focus))
    .collect();
    let mut p = Processor::new(
        cfg,
        set.clone(),
        AutoParams::default(),
        Source::Mid,
        Monitor::Stereo,
    );
    let n = 30 * FS as usize;
    let xl: Vec<f32> = white_noise(n, 3, 0.8).iter().map(|&v| v as f32).collect();
    let xr: Vec<f32> = white_noise(n, 4, 0.8).iter().map(|&v| v as f32).collect();
    let (mut l, mut r) = (xl.clone(), xr.clone());
    let mut rng = Rand::new(17);
    let mut graveyard: Vec<Box<FirKernelSet>> = Vec::with_capacity(4096);
    let mut pool: Vec<Box<FirKernelSet>> = Vec::with_capacity(4096);
    for _ in 0..40 {
        for d in &designs {
            pool.push(d.clone());
        }
    }
    let (mut allocs, mut changes, mut i) = (0usize, 0usize, 0usize);
    while i < n {
        let len = (1 + rng.below(1500)).min(n - i);
        let params = AutoParams {
            width: rng.uniform(),
            level_law: rng.uniform(),
            mono_phase_deg: rng.range(-180.0, 180.0),
            orientation: if rng.uniform() < 0.5 {
                Orientation::LeftLeads
            } else {
                Orientation::RightLeads
            },
            keep_input_side: rng.uniform() < 0.5,
            output_gain_db: rng.range(-24.0, 12.0),
        };
        let structural = rng.uniform();
        let next = if structural < 0.04 { pool.pop() } else { None };
        let source = [Source::Mid, Source::Left, Source::Right][rng.below(3)];
        let monitor = [
            Monitor::Stereo,
            Monitor::Mono,
            Monitor::Side,
            Monitor::Reference,
        ][rng.below(4)];
        let ((), a) = audio_thread(|| {
            p.set_params(params);
            if let Some(k) = next {
                p.submit_kernels(k);
            }
            if (0.04..0.06).contains(&structural) {
                p.set_source(source);
            }
            if (0.06..0.08).contains(&structural) {
                p.set_monitor(monitor);
            }
            p.process_f32_in_place(&mut l[i..i + len], &mut r[i..i + len]);
            while let Some(old) = p.take_retired() {
                graveyard.push(old);
            }
        });
        allocs += a;
        if structural < 0.08 {
            changes += 1;
        }
        i += len;
    }
    let bad = bad_samples(&l) + bad_samples(&r);
    row.case(
        format!("(c) {changes} structural changes: NaN/Inf/subnormal samples"),
        bad as f64,
        0.0,
    );
    row.case("(c) allocation events", allocs as f64, 0.0);
    assert!(
        changes > 50,
        "the stress test made too few structural changes"
    );
    drop(graveyard);
    row.finish();
}
