//! Editor tests, run headless (`preview::Headless`) with the real parameter objects:
//!
//! * every host parameter has a control (main view and advanced drawer, both engines);
//! * layout at every combination of Windows display scale (100–200 %) and UI scale
//!   (75–250 %): nothing outside the canvas, no two texts overlap, every text inside one
//!   layout region (top bar, a section, status bar);
//! * mouse and keyboard input reach the parameters and the preset files;
//! * the help bar is empty unless a control is hovered;
//! * the engine reports "updating" while a structural change is applied, and stops afterwards.

use egui::epaint::{Primitive, Shape};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2};
use nice_plug::prelude::{Param, Params};
use orthogon_plugin::editor;
use orthogon_plugin::engine::Engine;
use orthogon_plugin::params::{EngineChoice, MonitorChoice, OrthogonParams};
use orthogon_plugin::presets::Library;
use orthogon_plugin::preview::{Headless, Host};
use orthogon_plugin::telemetry;
use orthogon_plugin::transport::TransportInfo;
use std::collections::BTreeSet;
use std::sync::Arc;

fn temp_library(tag: &str) -> Library {
    let dir = std::env::temp_dir().join(format!("orthogon-editor-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    Library::new(dir)
}

fn headless(tag: &str) -> (Arc<OrthogonParams>, Host, Headless, Library) {
    let params = Arc::new(OrthogonParams::default());
    let (tap, feed) = telemetry::channel();
    let host = Host::new(params.clone(), tap, 48_000.0);
    let mut ui = Headless::new(params.clone(), feed);
    let library = temp_library(tag);
    ui.state_mut().set_library(library.clone());
    (params, host, ui, library)
}

fn set<P: Param>(p: &P, v: P::Plain) {
    // Safety: the parameter object outlives the call.
    unsafe {
        p.as_ptr()
            ._internal_set_normalized_value(p.preview_normalized(v));
    }
}

fn press(at: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

fn click(ui: &mut Headless, at: Pos2) {
    ui.step(1.0 / 60.0, vec![Event::PointerMoved(at)]);
    ui.step(1.0 / 60.0, vec![press(at, true)]);
    ui.step(1.0 / 60.0, vec![press(at, false)]);
    ui.step(1.0 / 60.0, vec![]);
}

fn key(k: Key) -> Event {
    Event::Key {
        key: k,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn every_parameter_has_a_control() {
    let (params, _host, mut ui, _lib) = headless("controls");
    let all: BTreeSet<String> = params.param_map().into_iter().map(|p| p.0).collect();
    let mut drawn = BTreeSet::new();
    for engine in [EngineChoice::LinearPhase, EngineChoice::ZeroLatency] {
        set(&params.engine, engine);
        for advanced in [false, true] {
            if advanced {
                ui.state_mut().toggle_advanced();
            }
            drawn.extend(
                ui.step(1.0 / 60.0, Vec::new())
                    .into_iter()
                    .map(String::from),
            );
            if advanced {
                ui.state_mut().toggle_advanced();
            }
        }
    }
    let missing: Vec<_> = all.difference(&drawn).collect();
    let unknown: Vec<_> = drawn.difference(&all).collect();
    assert!(
        missing.is_empty(),
        "parameters without a control: {missing:?}"
    );
    assert!(unknown.is_empty(), "controls for unknown IDs: {unknown:?}");
    // Naming rule (D45): every parameter has a description.
    for id in &all {
        assert!(
            !orthogon_plugin::params::description(id).is_empty(),
            "no description for {id}"
        );
    }
}

/// Text rectangles (points) of a frame.
fn texts(shapes: &[egui::epaint::ClippedShape]) -> Vec<(Rect, String)> {
    fn walk(shape: &Shape, out: &mut Vec<(Rect, String)>) {
        match shape {
            Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            Shape::Text(t) if !t.galley.text().trim().is_empty() => {
                out.push((t.visual_bounding_rect(), t.galley.text().to_string()));
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for s in shapes {
        walk(&s.shape, &mut out);
    }
    out
}

#[test]
fn layout_has_no_overlaps_at_any_display_and_ui_scale() {
    let (params, mut host, mut ui, _lib) = headless("layout");
    host.run_offline(0.5);
    let regions = editor::regions();
    let mut checked = 0;
    for display in [1.0f32, 1.25, 1.5, 1.75, 2.0] {
        for &zoom in &editor::SCALES {
            let ppp = display * zoom as f32 / 100.0;
            for (advanced, focus, exact) in [
                (false, false, false),
                (false, true, false),
                (true, true, false),
                (true, false, true),
            ] {
                set(&params.focus, focus);
                set(
                    &params.engine,
                    if exact {
                        EngineChoice::LinearPhase
                    } else {
                        EngineChoice::ZeroLatency
                    },
                );
                if advanced {
                    ui.state_mut().toggle_advanced();
                }
                // Two frames: the first one may lay out with last frame's fonts.
                ui.step(1.0 / 60.0, Vec::new());
                let (mut out, _) = ui.frame(ppp, 1.0 / 60.0, Vec::new());
                out.textures_delta.clear();
                let case = format!(
                    "display {display}, UI {zoom} %, advanced {advanced}, focus {focus}, \
                     phase-exact {exact}"
                );

                // Nothing outside the canvas (allowing for the anti-aliasing feather).
                let prims = ui.context().tessellate(out.shapes.clone(), ppp);
                for p in &prims {
                    if let Primitive::Mesh(m) = &p.primitive {
                        for v in &m.vertices {
                            let dx = (-v.pos.x).max(v.pos.x - editor::WIDTH);
                            let dy = (-v.pos.y).max(v.pos.y - editor::HEIGHT);
                            assert!(dx.max(dy) <= 1.0, "{case}: drawing outside the canvas");
                        }
                    }
                }

                let t = texts(&out.shapes);
                assert!(t.len() > 25, "{case}: only {} texts found", t.len());
                // Every text inside one layout region.
                for (r, s) in &t {
                    let inside = regions.iter().any(|g| g.expand(0.5).contains_rect(*r));
                    assert!(inside, "{case}: text {s:?} at {r:?} crosses a region edge");
                }
                // No two texts overlap.
                for (i, (a, sa)) in t.iter().enumerate() {
                    for (b, sb) in &t[i + 1..] {
                        let o = a.intersect(*b);
                        let area = o.width().max(0.0) * o.height().max(0.0);
                        assert!(
                            area < 1.0,
                            "{case}: texts {sa:?} and {sb:?} overlap ({a:?}, {b:?})"
                        );
                    }
                }
                if advanced {
                    ui.state_mut().toggle_advanced();
                }
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 5 * editor::SCALES.len() * 4);
}

#[test]
fn help_bar_is_empty_unless_a_control_is_hovered() {
    let (_params, _host, mut ui, _lib) = headless("help");
    // Status-bar texts left of the buttons.
    let status_texts = |ui: &mut Headless, events| {
        let (mut out, _) = ui.frame(1.0, 1.0 / 60.0, events);
        out.textures_delta.clear();
        texts(&out.shapes)
            .into_iter()
            .filter(|(r, _)| r.top() > 452.0 && r.right() < 700.0)
            .count()
    };
    assert_eq!(status_texts(&mut ui, vec![]), 0, "help shown by default");
    // Hovering the width knob shows help; leaving clears it.
    assert_eq!(
        status_texts(&mut ui, vec![Event::PointerMoved(pos2(74.0, 360.0))]),
        1
    );
    assert_eq!(
        status_texts(&mut ui, vec![Event::PointerMoved(pos2(232.0, 24.0))]),
        0
    );
    assert_eq!(status_texts(&mut ui, vec![Event::PointerGone]), 0);
}

#[test]
fn mouse_and_keyboard_input_reach_parameters_and_presets() {
    let (params, _host, mut ui, lib) = headless("input");
    ui.step(1.0 / 60.0, Vec::new());

    // Next preset: "Club sub".
    click(&mut ui, pos2(336.0, 24.0));
    assert_eq!(params.preset_ref().name, "Club sub");
    assert_eq!(params.width.value(), 80.0);
    assert_eq!(params.level_law.value(), 0.0);
    assert!(params.focus.value());

    // Mono/stereo priority: click the centre detent ("Balanced").
    click(&mut ui, pos2(217.0, 360.0));
    assert_eq!(params.level_law.value(), 0.5);

    // Drag the width knob down by 44 points: 0.2 of its range, less egui's drag threshold.
    let c = pos2(74.0, 360.0);
    ui.step(1.0 / 60.0, vec![Event::PointerMoved(c)]);
    ui.step(1.0 / 60.0, vec![press(c, true)]);
    for k in 1..=11 {
        ui.step(
            1.0 / 60.0,
            vec![Event::PointerMoved(c + egui::vec2(0.0, 4.0 * k as f32))],
        );
    }
    ui.step(1.0 / 60.0, vec![press(c + egui::vec2(0.0, 44.0), false)]);
    let w = params.width.value();
    assert!((60.0..63.0).contains(&w), "width after the drag: {w}");

    // Advanced drawer, phase-exact mode on.
    click(&mut ui, pos2(767.0, 466.0));
    click(&mut ui, pos2(36.0, 340.0));
    assert_eq!(params.engine.value(), EngineChoice::LinearPhase);
    // Phase match on: the monitor becomes Reference.
    click(&mut ui, pos2(776.0, 340.0));
    assert_eq!(params.monitor.value(), MonitorChoice::Reference);

    // "…" menu → "Save as…" → type a name → Enter.
    click(&mut ui, pos2(666.0, 24.0));
    click(&mut ui, pos2(700.0, 56.0));
    ui.step(1.0 / 60.0, vec![Event::Text("Test preset".into())]);
    ui.step(1.0 / 60.0, vec![key(Key::Enter)]);
    ui.step(1.0 / 60.0, vec![]);
    assert!(lib.exists("Test preset"), "preset file not written");
    let r = params.preset_ref();
    assert!(!r.factory && r.name == "Test preset", "{r:?}");
    let saved = &lib.list()[0];
    assert_eq!(saved.values.width, params.width.value());

    // Loading another preset (previous: the last factory preset) restores musical settings
    // only: the engine and the monitor stay.
    click(&mut ui, pos2(308.0, 24.0));
    assert_eq!(params.preset_ref().name, "Classic quadrature");
    assert_eq!(params.engine.value(), EngineChoice::LinearPhase);
    assert_eq!(params.monitor.value(), MonitorChoice::Reference);
    let _ = std::fs::remove_dir_all(lib.dir());
}

#[test]
fn engine_reports_updating_until_a_change_is_applied() {
    let params = OrthogonParams::default();
    let mut settings = params.settings();
    let mut engine = Engine::new(48_000.0, &settings);
    let transport = TransportInfo {
        playing: true,
        pos_samples: None,
        loop_range: None,
    };
    let (mut l, mut r) = (vec![0.0f32; 512], vec![0.0f32; 512]);
    engine.process(&mut l, &mut r, &settings, &transport);
    assert!(!engine.status().updating, "idle engine reports updating");

    for engine_kind in [
        orthogon_dsp::Engine::LinearPhase,
        orthogon_dsp::Engine::ZeroLatency,
    ] {
        settings.engine = engine_kind;
        settings.focus = orthogon_dsp::design::FocusSpec {
            low_hz: Some(40.0),
            high_hz: Some(200.0),
            slope: orthogon_dsp::design::FocusSlope::Db24,
        };
        engine.process(&mut l, &mut r, &settings, &transport);
        assert!(
            engine.status().updating,
            "{engine_kind:?}: change not reported"
        );
        // Up to 2 s: design, warm-up (zero latency) and fades.
        let mut done = None;
        for k in 0..(2 * 48_000 / 512) {
            engine.wait_for_designer();
            engine.process(&mut l, &mut r, &settings, &transport);
            if !engine.status().updating {
                done = Some(k);
                break;
            }
        }
        assert!(done.is_some(), "{engine_kind:?}: still updating after 2 s");
        assert_eq!(engine.engine(), engine_kind);
    }
}
