//! End-to-end tests of the real plug-in through its CLAP entry point (see `common/mod.rs`):
//! host block sizes (row 12), latency and tail reporting (row 13), host and transport resets
//! (row 14), and saved-state versioning with frozen parameter IDs (row 15).

mod common;

use common::verify::Row;
use common::*;
use orthogon_dsp::FirKernelSet;
use orthogon_dsp::design::FirTolerance;
use orthogon_plugin::params::Settings;

const FS: f64 = 48_000.0;

/// Kernel set the plug-in designs for `settings` at 48 kHz.
fn design(settings: &Settings) -> FirKernelSet {
    FirKernelSet::design(&settings.design_spec(FS))
}

/// Automation script: (absolute sample position, parameter name, CLAP value).
fn automation(inst: &Instance) -> Vec<(usize, u32, f64)> {
    let id = |name: &str| inst.param(name).id;
    let mut v = vec![
        (5_000, id("width"), 0.35),
        (5_000, id("level_law"), 0.5),
        (12_345, id("mono_phase"), 0.75),
        (20_000, id("orientation"), 1.0),
        (26_789, id("keep_side"), 0.0),
        (33_333, id("output_gain"), 0.5),
        (40_000, id("width"), 1.0),
        (47_000, id("bypass"), 1.0),
        (52_100, id("level_law"), 1.0),
        (60_000, id("bypass"), 0.0),
        (70_001, id("orientation"), 0.0),
        (70_001, id("mono_phase"), 0.5),
        (85_000, id("keep_side"), 1.0),
    ];
    v.sort_by_key(|e| e.0);
    v
}

#[derive(Clone, Copy, Debug)]
enum Split {
    Single,
    Fixed(usize),
    Random(u64, usize),
}

/// Runs a fresh instance over the input (with the automation if `automate`), cutting host blocks
/// per `split`.
fn run(l: &[f32], r: &[f32], split: Split, automate: bool) -> (Vec<f32>, Vec<f32>) {
    let n = l.len();
    let mut inst = Instance::new();
    inst.activate(FS, n as u32);
    let events = if automate {
        automation(&inst)
    } else {
        Vec::new()
    };
    let (mut ol, mut or) = (vec![0.0f32; n], vec![0.0f32; n]);
    let mut rng = Rng::new(match split {
        Split::Random(seed, _) => seed,
        _ => 0,
    });
    let mut i = 0;
    while i < n {
        let len = match split {
            Split::Single => n,
            Split::Fixed(k) => k,
            Split::Random(_, max) => 1 + rng.below(max),
        }
        .min(n - i);
        let block: Vec<ParamEvent> = events
            .iter()
            .filter(|e| (i..i + len).contains(&e.0))
            .map(|e| ParamEvent {
                time: (e.0 - i) as u32,
                id: e.1,
                value: e.2,
            })
            .collect();
        let rg = i..i + len;
        inst.process(
            &l[rg.clone()],
            &r[rg.clone()],
            &mut ol[rg.clone()],
            &mut or[rg],
            &block,
            None,
        );
        i += len;
    }
    (ol, or)
}

#[test]
fn row12_clap_output_independent_of_host_block_size() {
    let mut row = Row::new(
        12,
        "row12_host_blocks_clap",
        "plug-in",
        "Host block sizes",
        "The plug-in through its CLAP entry point, with sample-accurate automation \
         of every automatable parameter and of bypass at fixed positions; host block size 1, \
         random sizes (1–64, 1–4096), 4095 and 65 536 samples, against the whole signal in one \
         call",
        "identical output (number of differing samples = 0)",
        "samples",
    );
    let n = 96_000;
    let l: Vec<f32> = noise(n, 1, 0.5)
        .iter()
        .enumerate()
        .map(|(i, v)| v + 0.3 * (2.0 * std::f32::consts::PI * 45.0 * i as f32 / 48_000.0).sin())
        .collect();
    let r = noise(n, 2, 0.5);
    let reference = run(&l, &r, Split::Single, true);
    assert!(
        reference.0.iter().any(|v| v.abs() > 0.1),
        "reference is silent"
    );
    // The automation must reach the DSP, or identical outputs would prove nothing.
    let static_params = run(&l, &r, Split::Single, false);
    let changed = reference
        .0
        .iter()
        .zip(&static_params.0)
        .filter(|(a, b)| a != b)
        .count();
    assert!(
        changed > n / 2,
        "automation had no effect ({changed} samples changed)"
    );
    for split in [
        Split::Fixed(1),
        Split::Random(3, 64),
        Split::Random(4, 4096),
        Split::Fixed(4095),
        Split::Fixed(65_536),
    ] {
        let out = run(&l, &r, split, true);
        let differ = reference
            .0
            .iter()
            .zip(&out.0)
            .chain(reference.1.iter().zip(&out.1))
            .filter(|(a, b)| a != b)
            .count();
        row.case(format!("{split:?} vs one call"), differ as f64, 0.0);
    }
    row.finish();
}

#[test]
fn row13_clap_reports_latency_and_tail() {
    let mut row = Row::new(
        13,
        "row13_tail_clap",
        "plug-in",
        "Latency and tail reporting",
        "The plug-in through its CLAP entry point at 48 kHz: reported latency and tail (after a \
         process call) against the kernel set's D + B and (P + 2)·B, for the defaults and for a \
         loaded state with fe = 15 Hz, 0.01 dB; then silent input for the reported tail after a \
         noise burst",
        "reported = expected; 0 non-zero samples after the tail",
        "samples",
    );
    let mut inst = Instance::new();
    inst.activate(FS, 8192);
    let set = design(&Settings::default());
    let burst = noise(4096, 9, 0.8);
    let mut o = (vec![0.0; 4096], vec![0.0; 4096]);
    inst.process(&burst, &burst, &mut o.0, &mut o.1, &[], None);
    row.case(
        "defaults: |reported latency − (D + B)|",
        (inst.latency() as f64 - set.latency() as f64).abs(),
        0.0,
    );
    row.case(
        "defaults: |reported tail − (P + 2)·B|",
        (inst.tail() as f64 - set.tail() as f64).abs(),
        0.0,
    );
    // Silence: the output must be exactly zero once the tail has elapsed.
    let tail = inst.tail() as usize;
    let zeros = vec![0.0f32; tail + 8192];
    let mut z = (vec![1.0f32; zeros.len()], vec![1.0f32; zeros.len()]);
    for (k, chunk) in zeros.chunks(1000).enumerate() {
        let s = k * 1000..k * 1000 + chunk.len();
        inst.process(chunk, chunk, &mut z.0[s.clone()], &mut z.1[s], &[], None);
    }
    let late = z.0[tail..]
        .iter()
        .chain(&z.1[tail..])
        .filter(|v| **v != 0.0)
        .count();
    row.case(
        "defaults: non-zero samples after the tail",
        late as f64,
        0.0,
    );

    // A loaded state with a long kernel.
    let settings = Settings {
        fir_edge_hz: 15.0,
        fir_tolerance: FirTolerance::Db0p01,
        ..Settings::default()
    };
    let set = design(&settings);
    let state = golden_state(
        &[
            ("fir_edge", r#"{"f32":15.0}"#),
            ("fir_tolerance", r#"{"string":"0.01db"}"#),
        ],
        Some(orthogon_plugin::state::STATE_VERSION),
    );
    let mut inst = Instance::new();
    assert!(inst.load(&state));
    inst.activate(FS, 8192);
    inst.process(&burst, &burst, &mut o.0, &mut o.1, &[], None);
    row.case(
        "fe 15 Hz, 0.01 dB: |reported latency − (D + B)|",
        (inst.latency() as f64 - set.latency() as f64).abs(),
        0.0,
    );
    row.case(
        "fe 15 Hz, 0.01 dB: |reported tail − (P + 2)·B|",
        (inst.tail() as f64 - set.tail() as f64).abs(),
        0.0,
    );

    row.finish();
}

/// Feeds noise while playing, then applies `event` and feeds silence; returns the number of
/// non-zero output samples in the first `latency` samples after the event.
fn after_event(event: &str) -> usize {
    let mut inst = Instance::new();
    inst.activate(FS, 4096);
    let block = 500; // 48 blocks per 0.5 s loop
    let loop_end = 24_000usize;
    let looping = event == "loop wrap";
    let at = |pos: usize, playing: bool| Transport {
        playing,
        pos_seconds: pos as f64 / FS,
        loop_seconds: looping.then_some((0.0, loop_end as f64 / FS)),
    };
    let start_playing = event != "start";
    let x = noise(block, 4, 0.8);
    let mut o = (vec![0.0; block], vec![0.0; block]);
    let mut pos = 0;
    while pos < loop_end {
        inst.process(
            &x,
            &x,
            &mut o.0,
            &mut o.1,
            &[],
            Some(at(pos, start_playing)),
        );
        pos += block;
    }
    let next = match event {
        "continue" | "start" => at(pos, true),
        "jump" => at(480_000, true),
        "stop" => at(pos, false),
        "loop wrap" => at(0, true),
        "host reset" => {
            inst.reset();
            at(pos, true)
        }
        _ => unreachable!(),
    };
    let latency = inst.latency() as usize;
    let zeros = vec![0.0f32; block];
    let mut nonzero = 0;
    let mut done = 0;
    let mut t = next;
    while done < latency {
        inst.process(&zeros, &zeros, &mut o.0, &mut o.1, &[], Some(t));
        let k = block.min(latency - done);
        nonzero += o.0[..k]
            .iter()
            .chain(&o.1[..k])
            .filter(|v| **v != 0.0)
            .count();
        done += block;
        t.pos_seconds += block as f64 / FS;
    }
    nonzero
}

#[test]
fn row14_clap_resets_on_host_reset_and_transport_changes() {
    let mut row = Row::new(
        14,
        "row14_reset_clap",
        "plug-in",
        "Reset",
        "The plug-in through its CLAP entry point: noise while playing, then silence after a host \
         reset, a playback start, a stop, a jump, a loop wrap, or continuous playback; count \
         non-zero samples during one latency after the event",
        "0 after reset, start, stop and jump; audio continues after a loop wrap and in continuous \
         playback (measured: 1 if silent)",
        "samples",
    );
    for event in ["host reset", "start", "stop", "jump"] {
        row.case(
            format!("{event}: non-zero samples after the event"),
            after_event(event) as f64,
            0.0,
        );
    }
    for event in ["loop wrap", "continue"] {
        let silent = after_event(event) == 0;
        row.case(
            format!("{event}: output silent (stale-audio reset fired)"),
            f64::from(u8::from(silent)),
            0.0,
        );
    }
    row.finish();
}

/// Default state with some values replaced (raw JSON values), and an optional version field.
fn golden_state(replace: &[(&str, &str)], version: Option<u32>) -> Vec<u8> {
    let mut params: Vec<(String, String)> = DEFAULT_PARAMS
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    for (k, v) in replace {
        match params.iter_mut().find(|(key, _)| key == k) {
            Some(p) => p.1 = v.to_string(),
            None => params.push((k.to_string(), v.to_string())),
        }
    }
    params.sort();
    let body: Vec<String> = params.iter().map(|(k, v)| format!("\"{k}\":{v}")).collect();
    let fields = version.map_or(String::new(), |v| format!("\"state_version\":\"{v}\""));
    let json = format!(
        "{{\"version\":\"0.1.0\",\"params\":{{{}}},\"fields\":{{{fields}}}}}",
        body.join(",")
    );
    with_length(json.as_bytes())
}

/// CLAP state framing used by nice-plug: little-endian u64 length, then the JSON.
fn with_length(json: &[u8]) -> Vec<u8> {
    let mut v = (json.len() as u64).to_le_bytes().to_vec();
    v.extend_from_slice(json);
    v
}

const DEFAULT_PARAMS: &[(&str, &str)] = &[
    ("bypass", r#"{"bool":false}"#),
    ("fir_edge", r#"{"f32":20.0}"#),
    ("fir_tolerance", r#"{"string":"0.1db"}"#),
    ("keep_side", r#"{"bool":true}"#),
    ("level_law", r#"{"f32":0.5}"#),
    ("monitor", r#"{"string":"stereo"}"#),
    ("mono_phase", r#"{"f32":0.0}"#),
    ("orientation", r#"{"string":"left-leads"}"#),
    ("output_gain", r#"{"f32":0.0}"#),
    ("source", r#"{"string":"mid"}"#),
    ("width", r#"{"f32":100.0}"#),
];

/// Parses the JSON part of a saved state.
fn json(state: &[u8]) -> serde_json::Value {
    serde_json::from_slice(&state[8..]).expect("state is JSON after the length prefix")
}

#[test]
fn row15_saved_state_is_versioned_and_stable() {
    let mut row = Row::new(
        15,
        "row15_state",
        "plug-in",
        "Saved state",
        "The plug-in through its CLAP entry point: golden states saved by M2, M3 and M4 builds \
         (tests/states/) load with every remaining value, without the removed zero-latency \
         engine, focus band and Phase match, and with the linear-phase latency; a state without \
         a version field loads; a \
         state from a newer version with an unknown parameter loads the known ones; save → load → \
         save is byte-identical; the saved state carries the current version; host parameter \
         numbers equal the hashes of the frozen string IDs",
        "0 mismatches",
        "mismatches",
    );
    // (a) Golden states of earlier builds load: every remaining parameter is restored (the
    // monitor as Stereo), the parameters of the removed zero-latency engine and focus band are
    // gone, the latency is the linear-phase one, and persisted fields survive.
    let golden = |name: &str| {
        let path = format!("{}/tests/states/{name}", env!("CARGO_MANIFEST_DIR"));
        std::fs::read(path).expect("golden state file")
    };
    let mut inst = Instance::new();
    for (name, era) in [
        ("v1.json", "M2"),
        ("v1-m3.json", "M3 (zero latency, focus, Phase match)"),
        (
            "v2-m4.json",
            "M4 (zero latency, focus, Phase match, preset, UI scale)",
        ),
    ] {
        let bytes = golden(name);
        let g: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        let state = Instance::new();
        assert!(state.load(&with_length(&bytes)));
        let saved = json(&state.save());
        let reserved = orthogon_plugin::params::RESERVED_IDS;
        let mismatches = g["params"]
            .as_object()
            .unwrap()
            .iter()
            .filter(|(k, v)| {
                let k = k.as_str();
                if reserved.contains(&k) {
                    !saved["params"][k].is_null()
                } else if k == "monitor" {
                    saved["params"][k] != serde_json::json!({"string": "stereo"})
                } else {
                    saved["params"][k] != **v
                }
            })
            .count();
        row.case(
            format!("{era} state ({name}): parameters not restored or removed ones kept"),
            mismatches as f64,
            0.0,
        );
        let fields_lost = g["fields"]
            .as_object()
            .unwrap()
            .iter()
            .filter(|(k, v)| k.as_str() != "state_version" && saved["fields"][k.as_str()] != **v)
            .count();
        row.case(
            format!("{era} state ({name}): persisted fields lost"),
            fields_lost as f64,
            0.0,
        );
        row.case(
            format!("{era} state ({name}): saved state version ≠ current"),
            f64::from(u8::from(
                saved["fields"]["state_version"]
                    .as_str()
                    .and_then(|v| v.parse::<u32>().ok())
                    != Some(orthogon_plugin::state::STATE_VERSION),
            )),
            0.0,
        );
        // The engine is the linear-phase one: the reported latency is D + B of the stored
        // accuracy settings.
        let mut active = Instance::new();
        assert!(active.load(&with_length(&bytes)));
        active.activate(FS, 1024);
        let x = noise(1024, 3, 0.5);
        let mut o = (vec![0.0; 1024], vec![0.0; 1024]);
        active.process(&x, &x, &mut o.0, &mut o.1, &[], None);
        let tol = match g["params"]["fir_tolerance"]["string"].as_str().unwrap() {
            "1db" => FirTolerance::Db1,
            "0.5db" => FirTolerance::Db0p5,
            "0.1db" => FirTolerance::Db0p1,
            _ => FirTolerance::Db0p01,
        };
        let expected = design(&Settings {
            fir_edge_hz: g["params"]["fir_edge"]["f32"].as_f64().unwrap(),
            fir_tolerance: tol,
            ..Settings::default()
        })
        .latency();
        row.case(
            format!("{era} state ({name}): |reported latency − linear-phase D + B|"),
            (f64::from(active.latency()) - expected as f64).abs(),
            0.0,
        );
        if name == "v1.json" {
            inst = state;
        }
    }

    // (b) Round trip.
    let first = inst.save();
    let other = Instance::new();
    assert!(other.load(&first));
    row.case(
        "save → load → save: differing bytes",
        first
            .iter()
            .zip(other.save())
            .filter(|(a, b)| **a != *b)
            .count() as f64,
        0.0,
    );

    // (c) No version field (written before versioning existed).
    let old = golden_state(&[("width", r#"{"f32":40.0}"#)], None);
    let inst = Instance::new();
    assert!(inst.load(&old));
    row.case(
        "state without version: width not restored",
        f64::from(u8::from(
            json(&inst.save())["params"]["width"] != serde_json::json!({"f32": 40.0}),
        )),
        0.0,
    );

    // (c2) A state saved with the level-law default of M2/M3 (λ = 0) keeps it: the new default
    // (λ = ½, decision D28) applies to new instances only. The golden state cannot show this,
    // because its level law equals the new default.
    let pre_d28 = golden_state(&[("level_law", r#"{"f32":0.0}"#)], Some(1));
    let inst = Instance::new();
    assert!(inst.load(&pre_d28));
    row.case(
        "state with λ = 0 (default before D28): level law not restored",
        f64::from(u8::from(
            json(&inst.save())["params"]["level_law"] != serde_json::json!({"f32": 0.0}),
        )),
        0.0,
    );

    // (c3) Listening aids are not restored: Mono and Side load as Stereo (decision D41), and so
    // does the removed Phase match (`reference`, D46).
    for (saved_mode, expected) in [
        ("mono", "stereo"),
        ("side", "stereo"),
        ("reference", "stereo"),
    ] {
        let value = format!(r#"{{"string":"{saved_mode}"}}"#);
        let state = golden_state(
            &[("monitor", value.as_str())],
            Some(orthogon_plugin::state::STATE_VERSION),
        );
        let inst = Instance::new();
        assert!(inst.load(&state));
        row.case(
            format!("state with monitor {saved_mode}: loaded monitor is not {expected}"),
            f64::from(u8::from(
                json(&inst.save())["params"]["monitor"]
                    != serde_json::json!({ "string": expected }),
            )),
            0.0,
        );
    }

    // (d) A newer version with an unknown parameter.
    let newer = golden_state(
        &[
            ("width", r#"{"f32":70.0}"#),
            ("future_param", r#"{"f32":1.0}"#),
        ],
        Some(orthogon_plugin::state::STATE_VERSION + 5),
    );
    let inst = Instance::new();
    assert!(inst.load(&newer));
    row.case(
        "newer state: known parameter not restored",
        f64::from(u8::from(
            json(&inst.save())["params"]["width"] != serde_json::json!({"f32": 70.0}),
        )),
        0.0,
    );

    // (e) Host parameter numbers are the hashes of the frozen string IDs.
    let inst = Instance::new();
    let keys: Vec<String> = json(&inst.save())["params"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    let ids: Vec<u32> = inst.params().iter().map(|p| p.id).collect();
    let wrong = keys
        .iter()
        .filter(|k| !ids.contains(&param_hash(k)))
        .count()
        + usize::from(keys.len() != ids.len());
    row.case(
        "host parameter numbers ≠ hash(string ID)",
        wrong as f64,
        0.0,
    );
    row.finish();
}

/// Structural parameter changes while processing on a separate audio thread, as in a host:
/// kernel redesigns, latency changes, source/monitor fades. Test builds enable nice-plug's
/// `assert_process_allocs`, so any allocation inside the process callback aborts the test.
#[test]
fn structural_changes_on_the_audio_thread_do_not_allocate() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let mut inst = Instance::new();
    inst.activate(FS, 1024);
    let structural: Vec<(u32, u32)> = [
        ("fir_edge", 0),
        ("fir_tolerance", 3),
        ("source", 2),
        ("monitor", 2),
    ]
    .iter()
    .map(|&(name, steps)| (inst.param(name).id, steps))
    .collect();
    let done = AtomicBool::new(false);
    let latencies = std::thread::scope(|s| {
        let audio = s.spawn(|| {
            let mut rng = Rng::new(99);
            let x = noise(512, 5, 0.8);
            let mut o = (vec![0.0f32; 512], vec![0.0f32; 512]);
            let mut latencies = std::collections::BTreeSet::new();
            let mut bad = 0usize;
            for k in 0..600 {
                let mut events = Vec::new();
                if k % 15 == 0 {
                    let (id, steps) = structural[rng.below(structural.len())];
                    let value = if steps == 0 {
                        rng.below(1001) as f64 / 1000.0
                    } else {
                        rng.below(steps as usize + 1) as f64
                    };
                    events.push(ParamEvent {
                        time: rng.below(512) as u32,
                        id,
                        value,
                    });
                }
                inst.process(&x, &x, &mut o.0, &mut o.1, &events, None);
                bad += o.0.iter().chain(&o.1).filter(|v| !v.is_finite()).count();
                latencies.insert(inst.latency());
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            done.store(true, Ordering::SeqCst);
            assert_eq!(bad, 0, "non-finite output");
            latencies
        });
        while !done.load(Ordering::SeqCst) {
            inst.main_thread();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        audio.join().unwrap()
    });
    assert!(
        latencies.len() > 1,
        "no latency change happened: {latencies:?}"
    );
}
