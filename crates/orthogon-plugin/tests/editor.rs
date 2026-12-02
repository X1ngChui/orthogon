//! Editor tests, run headless (`preview::Headless`) with the real parameter objects:
//!
//! * every host parameter has a control (main view and advanced drawer);
//! * layout at every combination of Windows display scale (100–200 %) and UI scale
//!   (75–250 %): nothing outside the canvas, no two texts overlap, every text inside one
//!   layout region (top bar, a section, status bar);
//! * mouse and keyboard input reach the parameters and the preset files;
//! * the Level anchor shows its value only while hovered or dragged;
//! * the Mono audition: hold to listen, click to keep on, never kept when the editor closes;
//! * the help bar is empty unless a control is hovered;
//! * Low reach shows the latency it gives while it is changed;
//! * the engine reports "updating" while a structural change is applied, and stops afterwards;
//! * a Low reach drag is designed once, for the value it settles on.

use egui::epaint::{Primitive, Shape};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2};
use nice_plug::prelude::Params;
use orthogon_dsp::Monitor;
use orthogon_plugin::editor;
use orthogon_plugin::engine::Engine;
use orthogon_plugin::params::{OrthogonParams, Settings};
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
    for advanced in [false, true] {
        if advanced {
            ui.state_mut().toggle_advanced();
        }
        drawn.extend(
            ui.step(1.0 / 60.0, Vec::new())
                .into_iter()
                .map(String::from),
        );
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
            for (advanced, mono) in [(false, false), (false, true), (true, false)] {
                ui.state_mut().latch_mono_audition(mono);
                if advanced {
                    ui.state_mut().toggle_advanced();
                }
                // Two frames: the first one may lay out with last frame's fonts.
                ui.step(1.0 / 60.0, Vec::new());
                let (mut out, _) = ui.frame(ppp, 1.0 / 60.0, Vec::new());
                out.textures_delta.clear();
                let case = format!(
                    "display {display}, UI {zoom} %, advanced {advanced}, mono audition {mono}"
                );

                // Nothing outside the canvas, allowing 1.5 physical pixels for the anti-aliasing
                // feather and the rounding of a canvas that is not a whole number of pixels.
                let prims = ui.context().tessellate(out.shapes.clone(), ppp);
                for p in &prims {
                    if let Primitive::Mesh(m) = &p.primitive {
                        for v in &m.vertices {
                            let dx = (-v.pos.x).max(v.pos.x - editor::WIDTH);
                            let dy = (-v.pos.y).max(v.pos.y - editor::HEIGHT);
                            assert!(
                                dx.max(dy) <= 1.5 / ppp,
                                "{case}: drawing outside the canvas at {:?}",
                                v.pos
                            );
                        }
                    }
                }

                let t = texts(&out.shapes);
                assert!(t.len() > 20, "{case}: only {} texts found", t.len());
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
    assert_eq!(checked, 5 * editor::SCALES.len() * 3);
    let _ = params;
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
            .filter(|(r, _)| r.top() > 420.0 && r.right() < 456.0)
            .count()
    };
    assert_eq!(status_texts(&mut ui, vec![]), 0, "help shown by default");
    // Hovering the width knob shows help; leaving clears it.
    assert_eq!(
        status_texts(&mut ui, vec![Event::PointerMoved(pos2(80.0, 336.0))]),
        1
    );
    assert_eq!(
        status_texts(&mut ui, vec![Event::PointerMoved(pos2(180.0, 42.0))]),
        0
    );
    assert_eq!(status_texts(&mut ui, vec![Event::PointerGone]), 0);
}

#[test]
fn mouse_and_keyboard_input_reach_parameters_and_presets() {
    let (params, _host, mut ui, lib) = headless("input");
    ui.step(1.0 / 60.0, Vec::new());

    // Next preset: "Club sub".
    click(&mut ui, pos2(220.0, 24.0));
    assert_eq!(params.preset_ref().name, "Club sub");
    assert_eq!(params.width.value(), 80.0);
    assert_eq!(params.level_anchor.value(), 0.0);

    // Level anchor: click the centre detent.
    click(&mut ui, pos2(273.0, 340.0));
    assert_eq!(params.level_anchor.value(), 0.5);

    // Drag the width knob down by 44 points: 0.2 of its range, less egui's drag threshold.
    let c = pos2(80.0, 336.0);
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

    // Advanced drawer: keep original stereo off, swap sides on, Low reach down by 0.2 of its
    // range (about 11 Hz).
    click(&mut ui, pos2(510.0, 434.0));
    click(&mut ui, LOW_STEREO);
    assert!(!params.keep_stereo.value());
    click(&mut ui, SWAP);
    assert!(params.swap_sides.value());
    drag(&mut ui, LOW_REACH, 44.0);
    let reach = params.low_reach.value();
    assert!(
        (10.0..12.5).contains(&reach),
        "Low reach after the drag: {reach}"
    );

    // "…" menu → "Save as…" → type a name → Enter.
    click(&mut ui, pos2(454.0, 24.0));
    click(&mut ui, pos2(500.0, 56.0));
    ui.step(1.0 / 60.0, vec![Event::Text("Test preset".into())]);
    ui.step(1.0 / 60.0, vec![key(Key::Enter)]);
    ui.step(1.0 / 60.0, vec![]);
    assert!(lib.exists("Test preset"), "preset file not written");
    let r = params.preset_ref();
    assert!(!r.factory && r.name == "Test preset", "{r:?}");
    let saved = &lib.list()[0];
    assert_eq!(saved.values.width, params.width.value());

    // Loading another preset (previous: the last factory preset) restores the musical settings
    // only: Low reach, and so the latency, stays.
    click(&mut ui, pos2(192.0, 24.0));
    assert_eq!(params.preset_ref().name, "Classic quadrature");
    assert_eq!(params.phase_rotation.value(), 45.0);
    assert_eq!(params.level_anchor.value(), 1.0);
    assert!(!params.swap_sides.value());
    assert!(params.keep_stereo.value());
    assert_eq!(params.low_reach.value(), reach);
    let _ = std::fs::remove_dir_all(lib.dir());
}

/// Drawer controls: keep original stereo, swap sides, Low reach.
const LOW_STEREO: Pos2 = pos2(36.0, 340.0);
const SWAP: Pos2 = pos2(220.0, 340.0);
const LOW_REACH: Pos2 = pos2(472.0, 336.0);

/// Drags a knob down by `dy` points in steps of 4.
fn drag(ui: &mut Headless, at: Pos2, dy: f32) {
    ui.step(1.0 / 60.0, vec![Event::PointerMoved(at)]);
    ui.step(1.0 / 60.0, vec![press(at, true)]);
    let steps = (dy / 4.0).round() as i32;
    for k in 1..=steps {
        ui.step(
            1.0 / 60.0,
            vec![Event::PointerMoved(at + egui::vec2(0.0, 4.0 * k as f32))],
        );
    }
    ui.step(1.0 / 60.0, vec![press(at + egui::vec2(0.0, dy), false)]);
    ui.step(1.0 / 60.0, vec![Event::PointerGone]);
}

/// The status-bar help text of a frame with the given events.
fn help_text(ui: &mut Headless, events: Vec<Event>) -> Option<String> {
    let (mut out, _) = ui.frame(1.0, 1.0 / 60.0, events);
    out.textures_delta.clear();
    let t: Vec<String> = texts(&out.shapes)
        .into_iter()
        .filter(|(r, _)| r.top() > 420.0 && r.right() < 456.0)
        .map(|(_, s)| s.replace('\n', " "))
        .collect();
    (!t.is_empty()).then(|| t.join(" "))
}

#[test]
fn level_anchor_shows_its_value_only_while_hovered_or_dragged() {
    let (params, _host, mut ui, _lib) = headless("anchor");
    let section = editor::regions()[1];
    // Texts of the Level anchor read-out: below the track, inside the Stereo image section.
    let readout = |ui: &mut Headless, events| {
        let (mut out, _) = ui.frame(1.0, 1.0 / 60.0, events);
        out.textures_delta.clear();
        texts(&out.shapes)
            .into_iter()
            .filter(|(r, _)| {
                r.top() > 350.0 && r.bottom() < 377.0 && r.left() > 150.0 && r.right() < 400.0
            })
            .collect::<Vec<_>>()
    };
    ui.step(1.0 / 60.0, Vec::new());
    assert!(
        readout(&mut ui, vec![]).is_empty(),
        "value shown without hover"
    );
    let shown = readout(&mut ui, vec![Event::PointerMoved(pos2(273.0, 340.0))]);
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert_eq!(shown[0].1, "Centre");
    assert!(section.contains_rect(shown[0].0));
    assert_eq!(
        help_text(&mut ui, vec![]).as_deref(),
        Some(orthogon_plugin::params::description("level_anchor"))
    );
    // Drag towards Mono: the read-out follows the lean.
    ui.step(1.0 / 60.0, vec![press(pos2(273.0, 340.0), true)]);
    for k in 1..=8 {
        ui.step(
            1.0 / 60.0,
            vec![Event::PointerMoved(pos2(273.0 - 5.25 * k as f32, 340.0))],
        );
    }
    let shown = readout(&mut ui, vec![]);
    let v = params.level_anchor.value();
    assert!((0.29..0.31).contains(&v), "level law after the drag: {v}");
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert_eq!(shown[0].1, "Mono 40 %");
    ui.step(1.0 / 60.0, vec![press(pos2(231.0, 340.0), false)]);
    ui.step(1.0 / 60.0, vec![Event::PointerGone]);
    assert!(
        readout(&mut ui, vec![]).is_empty(),
        "value shown after leaving"
    );
}

/// Centre of the Mono audition button.
const MONO: Pos2 = pos2(628.0, 70.0);

#[test]
fn mono_audition_holds_clicks_and_releases() {
    let (_params, mut host, mut ui, _lib) = headless("audition");
    ui.step(1.0 / 60.0, Vec::new());
    assert_eq!(host.monitor(), Monitor::Stereo);
    host.block();

    // Hold Mono for half a second: mono while held, normal output on release.
    ui.step(1.0 / 60.0, vec![Event::PointerMoved(MONO)]);
    ui.step(1.0 / 60.0, vec![press(MONO, true)]);
    for _ in 0..30 {
        ui.step(1.0 / 60.0, vec![]);
        assert_eq!(host.monitor(), Monitor::Mono, "not mono while held");
    }
    ui.step(1.0 / 60.0, vec![press(MONO, false)]);
    ui.step(1.0 / 60.0, vec![]);
    assert_eq!(host.monitor(), Monitor::Stereo, "held audition kept on");

    // A click keeps it on; a second click releases it.
    click(&mut ui, MONO);
    for _ in 0..30 {
        ui.step(1.0 / 60.0, vec![]);
    }
    assert_eq!(host.monitor(), Monitor::Mono, "click did not keep mono on");
    assert!(ui.state_mut().mono_audition());
    click(&mut ui, MONO);
    assert_eq!(
        host.monitor(),
        Monitor::Stereo,
        "second click did not release"
    );

    // Holding Mono while it is kept on: mono while held, then the normal output.
    click(&mut ui, MONO);
    ui.step(1.0 / 60.0, vec![Event::PointerMoved(MONO)]);
    ui.step(1.0 / 60.0, vec![press(MONO, true)]);
    for _ in 0..30 {
        ui.step(1.0 / 60.0, vec![]);
    }
    assert_eq!(host.monitor(), Monitor::Mono);
    ui.step(1.0 / 60.0, vec![press(MONO, false)]);
    ui.step(1.0 / 60.0, vec![]);
    assert_eq!(host.monitor(), Monitor::Stereo);

    // The audio side follows while processing.
    click(&mut ui, MONO);
    host.run_offline(0.2);
    assert_eq!(host.monitor(), Monitor::Mono);

    // Closing the editor ends the audition; reopening starts with the normal output.
    ui.close();
    assert_eq!(
        host.monitor(),
        Monitor::Stereo,
        "audition kept after closing"
    );
    ui.reopen();
    ui.step(1.0 / 60.0, vec![]);
    assert_eq!(
        host.monitor(),
        Monitor::Stereo,
        "audition back after reopening"
    );
    assert!(!ui.state_mut().mono_audition());

    // Hover help.
    ui.step(1.0 / 60.0, vec![Event::PointerMoved(MONO)]);
    assert_eq!(
        help_text(&mut ui, vec![]).as_deref(),
        Some("Hold to hear the mono sum; click to keep it on.")
    );
}

/// The texts ending in " ms": in the top bar (none expected) and in the drawer's Quality group.
fn latency_texts(ui: &mut Headless) -> (Option<String>, Option<String>) {
    let (mut out, _) = ui.frame(1.0, 1.0 / 60.0, vec![]);
    out.textures_delta.clear();
    let t = texts(&out.shapes);
    let find = |top: bool| {
        t.iter()
            .find(|(r, s)| s.ends_with(" ms") && (r.bottom() < 48.0) == top)
            .map(|(_, s)| s.clone())
    };
    (find(true), find(false))
}

#[test]
fn low_reach_shows_its_latency_while_changed() {
    let (params, mut host, mut ui, _lib) = headless("reach");
    host.run_offline(0.2);
    let ms = |hz: f64| {
        let spec = Settings {
            low_reach_hz: hz,
            ..Settings::default()
        }
        .design_spec(48_000.0);
        format!("{:.1} ms", spec.latency() as f64 / 48.0)
    };
    // The top bar shows no latency; the drawer shows it next to Low reach.
    ui.step(1.0 / 60.0, vec![]);
    assert_eq!(latency_texts(&mut ui), (None, None));
    ui.state_mut().toggle_advanced();
    ui.step(1.0 / 60.0, vec![]);
    assert_eq!(latency_texts(&mut ui), (None, Some(ms(20.0))));
    assert_eq!(
        help_text(&mut ui, vec![Event::PointerMoved(LOW_REACH)]).as_deref(),
        Some(orthogon_plugin::params::description("low_reach"))
    );

    // Dragging: the drawer shows the new latency at once, before anything is designed.
    drag(&mut ui, LOW_REACH, 44.0);
    let reach = f64::from(params.low_reach.value());
    assert_eq!(latency_texts(&mut ui), (None, Some(ms(reach))));
    // Once applied, the engine's latency is the one shown.
    host.run_offline(1.0);
    let applied = format!("{:.1} ms", f64::from(host.latency_samples()) / 48.0);
    assert_eq!(Some(applied), latency_texts(&mut ui).1);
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

    for edge in [30.0, 12.0] {
        settings.low_reach_hz = edge;
        engine.process(&mut l, &mut r, &settings, &transport);
        assert!(
            engine.status().updating,
            "fe {edge} Hz: change not reported"
        );
        // Up to 1 s: design and fades.
        let mut done = false;
        for _ in 0..(48_000 / 512) {
            engine.wait_for_designer();
            engine.process(&mut l, &mut r, &settings, &transport);
            if !engine.status().updating {
                done = true;
                break;
            }
        }
        assert!(done, "fe {edge} Hz: still updating after 1 s");
    }
}

#[test]
fn low_reach_drag_is_designed_once_it_settles() {
    let mut settings = OrthogonParams::default().settings();
    let mut engine = Engine::new(48_000.0, &settings);
    let transport = TransportInfo {
        playing: true,
        pos_samples: None,
        loop_range: None,
    };
    let (mut l, mut r) = (vec![0.1f32; 512], vec![-0.1f32; 512]);
    engine.process(&mut l, &mut r, &settings, &transport);
    let start = engine.latency();
    let requests = engine.design_requests();
    let mut latencies = vec![start];

    // A drag from 20 Hz to 8 Hz: a new value in every block (10.7 ms), as fast as the worker
    // can design, then the value is held for one second.
    let path: Vec<f64> = (0..=60).map(|k| 20.0 - 0.2 * f64::from(k)).collect();
    for (k, &hz) in path.iter().chain(std::iter::repeat_n(&8.0, 94)).enumerate() {
        settings.low_reach_hz = hz;
        engine.wait_for_designer();
        engine.process(&mut l, &mut r, &settings, &transport);
        if engine.latency() != *latencies.last().unwrap() {
            latencies.push(engine.latency());
        }
        if k < path.len() {
            assert_eq!(
                engine.design_requests(),
                requests,
                "a design was requested during the drag ({hz} Hz)"
            );
        }
    }
    assert_eq!(
        engine.design_requests(),
        requests + 1,
        "the settled value was not designed exactly once"
    );
    let end = Settings {
        low_reach_hz: 8.0,
        ..Settings::default()
    }
    .design_spec(48_000.0)
    .latency() as u32;
    assert_eq!(latencies, vec![start, end], "latency changes reported");
    assert!(!engine.status().updating);
}

#[test]
fn help_texts_fit_on_one_line() {
    let (_params, _host, mut ui, _lib) = headless("help-width");
    ui.step(1.0 / 60.0, Vec::new());
    let font = editor::theme::font(editor::HELP_FONT_SIZE);
    let mut too_long = Vec::new();
    for text in editor::help_texts() {
        let w = ui.context().fonts_mut(|f| {
            f.layout_no_wrap(text.to_string(), font.clone(), egui::Color32::WHITE)
                .size()
                .x
        });
        if w > editor::HELP_WIDTH {
            too_long.push(format!("{w:.0} pt: {text}"));
        }
    }
    assert!(
        too_long.is_empty(),
        "help texts wider than one line:
{}",
        too_long.join(
            "
"
        )
    );
}
