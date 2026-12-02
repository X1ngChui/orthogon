//! Editor tests, run headless (`preview::Headless`) with the real parameter objects:
//!
//! * every host parameter has a control (with the advanced drawer open, in both engines);
//! * the editor lays out inside its canvas at every UI scale from 75 % to 250 %;
//! * mouse input reaches the parameters (a preset button, a knob drag, the engine switch);
//! * the engine reports "updating" while a structural change is applied, and stops afterwards.

use egui::{Event, Modifiers, PointerButton, Pos2, pos2};
use nice_plug::prelude::Params;
use orthogon_plugin::editor;
use orthogon_plugin::engine::Engine;
use orthogon_plugin::params::{EngineChoice, OrthogonParams};
use orthogon_plugin::preview::{Headless, Host};
use orthogon_plugin::telemetry;
use orthogon_plugin::transport::TransportInfo;
use std::collections::BTreeSet;
use std::sync::Arc;

fn headless() -> (Arc<OrthogonParams>, Host, Headless) {
    let params = Arc::new(OrthogonParams::default());
    let (tap, feed) = telemetry::channel();
    let host = Host::new(params.clone(), tap, 48_000.0);
    let ui = Headless::new(params.clone(), feed);
    (params, host, ui)
}

fn click(ui: &mut Headless, at: Pos2) {
    let press = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    ui.step(1.0 / 60.0, vec![Event::PointerMoved(at)]);
    ui.step(1.0 / 60.0, vec![press(true)]);
    ui.step(1.0 / 60.0, vec![press(false)]);
    ui.step(1.0 / 60.0, vec![]);
}

#[test]
fn every_parameter_has_a_control() {
    let (params, _host, mut ui) = headless();
    let all: BTreeSet<String> = params.param_map().into_iter().map(|p| p.0).collect();
    let mut drawn = BTreeSet::new();
    for engine in [EngineChoice::LinearPhase, EngineChoice::ZeroLatency] {
        // Safety: the parameter object outlives the call.
        unsafe {
            nice_plug::prelude::Param::as_ptr(&params.engine)._internal_set_normalized_value(
                nice_plug::prelude::Param::preview_normalized(&params.engine, engine),
            );
        }
        for advanced in [false, true] {
            if advanced {
                ui.state_mut().toggle_advanced();
            }
            let ids = ui.step(1.0 / 60.0, Vec::new());
            drawn.extend(ids.into_iter().map(String::from));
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
    assert!(
        unknown.is_empty(),
        "controls for unknown parameter IDs: {unknown:?}"
    );
}

#[test]
fn layout_stays_inside_the_canvas_at_every_scale() {
    let (_params, mut host, mut ui) = headless();
    host.run_offline(0.5);
    for scale in [0.75f32, 1.0, 1.25, 1.5, 1.75, 2.0, 2.5] {
        for advanced in [false, true] {
            if advanced {
                ui.state_mut().toggle_advanced();
            }
            let (mut out, _) = ui.frame(scale, 1.0 / 60.0, Vec::new());
            out.textures_delta.clear();
            assert_eq!(out.pixels_per_point, scale);
            let prims = ui.context().tessellate(out.shapes, out.pixels_per_point);
            let mut worst = 0.0f32;
            for p in &prims {
                if let egui::epaint::Primitive::Mesh(m) = &p.primitive {
                    for v in &m.vertices {
                        // Inside the canvas, allowing for the anti-aliasing feather.
                        let dx = (-v.pos.x).max(v.pos.x - editor::WIDTH).max(0.0);
                        let dy = (-v.pos.y).max(v.pos.y - editor::HEIGHT).max(0.0);
                        worst = worst.max(dx.max(dy));
                    }
                }
            }
            assert!(
                worst <= 1.0,
                "scale {scale}, advanced {advanced}: drawing reaches {worst} points outside"
            );
            if advanced {
                ui.state_mut().toggle_advanced();
            }
        }
    }
}

#[test]
fn mouse_input_reaches_the_parameters() {
    let (params, _host, mut ui) = headless();
    ui.step(1.0 / 60.0, Vec::new());

    // Level-law preset "Headphones / Streaming first" (third button).
    assert_eq!(params.level_law.value(), 0.5);
    click(&mut ui, pos2(350.0, 431.0));
    assert_eq!(params.level_law.value(), 1.0);

    // Drag the width knob down by 44 points: 0.2 of its range (1/220 per point), less the
    // movement before egui recognises a drag (its click/drag threshold, a few points).
    let c = pos2(90.0, 390.0);
    let mut events = vec![Event::PointerMoved(c)];
    ui.step(1.0 / 60.0, std::mem::take(&mut events));
    ui.step(
        1.0 / 60.0,
        vec![Event::PointerButton {
            pos: c,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        }],
    );
    for k in 1..=11 {
        ui.step(
            1.0 / 60.0,
            vec![Event::PointerMoved(c + egui::vec2(0.0, 4.0 * k as f32))],
        );
    }
    let end = c + egui::vec2(0.0, 44.0);
    ui.step(
        1.0 / 60.0,
        vec![Event::PointerButton {
            pos: end,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }],
    );
    let w = params.width.value();
    assert!((80.0..83.0).contains(&w), "width after the drag: {w}");

    // Engine switch: "Zero latency" (right half of the top-bar switch).
    click(&mut ui, pos2(555.0, 24.0));
    assert_eq!(params.engine.value(), EngineChoice::ZeroLatency);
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
        orthogon_dsp::Engine::ZeroLatency,
        orthogon_dsp::Engine::LinearPhase,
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
