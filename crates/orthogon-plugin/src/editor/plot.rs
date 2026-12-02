//! Width across frequency: the effective width angle `Θ(f)` of the current settings, shown as
//! a percentage of 90° on a logarithmic frequency axis, with the focus band and the accuracy
//! edge. The focus edges and the accuracy edge can be dragged.
//!
//! The curve comes from the closed-form law with the active engine's profile: the normalised
//! Linkwitz–Riley shape `W̃(f)` (with the infrasonic guard in the zero-latency engine) and, in
//! the linear-phase engine, the realised Hilbert amplitude below `3·fe`, where the FIR narrows
//! to mono.

use super::theme::{self, ACCENT, COOL, GRID, LINE, TEXT, TEXT_DIM, TEXT_FAINT};
use super::widgets::Env;
use crate::params::{EngineChoice, OrthogonParams};
use egui::{Align2, Color32, Mesh, Pos2, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};
use nice_plug::prelude::{FloatParam, Param};
use orthogon_dsp::design::{FocusSpec, HilbertDesign, antisymmetric_amplitude};
use orthogon_dsp::iir::sections::Profile;
use orthogon_dsp::law;
use std::f64::consts::PI;

/// Frequency range of the plot in Hz.
pub const F_MIN: f64 = 4.0;
/// Upper end of the frequency axis in Hz.
pub const F_MAX: f64 = 2500.0;
const POINTS: usize = 280;

/// Everything the curve depends on.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Key {
    engine: EngineChoice,
    sample_rate: f64,
    edge_hz: f64,
    tolerance: orthogon_dsp::design::FirTolerance,
    focus: FocusSpec,
    width: f64,
    level_law: f64,
}

/// Plot state: the cached curve.
#[derive(Debug, Default)]
pub struct Plot {
    key: Option<Key>,
    /// `(frequency in Hz, Θ/90°)` pairs.
    curve: Vec<(f64, f64)>,
    /// Hilbert amplitude below `3·fe` for the cached FIR design: `(fs, fe, tolerance)` and the
    /// values at the curve's frequencies.
    fir: Option<((f64, f64, orthogon_dsp::design::FirTolerance), Vec<f64>)>,
}

fn x_of(rect: Rect, f: f64) -> f32 {
    let t = (f / F_MIN).ln() / (F_MAX / F_MIN).ln();
    rect.left() + rect.width() * t as f32
}

fn f_of(rect: Rect, x: f32) -> f64 {
    let t = f64::from((x - rect.left()) / rect.width());
    F_MIN * (F_MAX / F_MIN).powf(t)
}

fn y_of(rect: Rect, v: f64) -> f32 {
    rect.bottom() - rect.height() * v.clamp(0.0, 1.0) as f32
}

fn freqs() -> impl Iterator<Item = f64> {
    (0..POINTS).map(|i| F_MIN * (F_MAX / F_MIN).powf(i as f64 / (POINTS - 1) as f64))
}

impl Plot {
    fn update(&mut self, key: Key) {
        if self.key == Some(key) {
            return;
        }
        let theta = law::width_angle(key.width);
        let fs = key.sample_rate;
        let fe = key.edge_hz;
        let side: Vec<f64> = match key.engine {
            EngineChoice::LinearPhase => {
                let id = (fs, fe, key.tolerance);
                if self.fir.as_ref().map(|f| f.0) != Some(id) {
                    let h = HilbertDesign::new(fs, fe, key.tolerance).taps();
                    let a = freqs()
                        .map(|f| {
                            if f < 3.0 * fe && f < fs / 2.0 {
                                antisymmetric_amplitude(&h, 2.0 * PI * f / fs).abs()
                            } else {
                                1.0
                            }
                        })
                        .collect();
                    self.fir = Some((id, a));
                }
                self.fir.as_ref().map(|f| f.1.clone()).unwrap_or_default()
            }
            EngineChoice::ZeroLatency => vec![1.0; POINTS],
        };
        let profile = match key.engine {
            EngineChoice::ZeroLatency => Some(Profile::design(&key.focus, fe, fs)),
            EngineChoice::LinearPhase => None,
        };
        let (gm, gs) = law::gains(theta, key.level_law);
        self.curve = freqs()
            .zip(side)
            .map(|(f, a)| {
                let w = match &profile {
                    Some(p) => p.normalised(f.min(0.499 * fs), fs),
                    None => key.focus.normalised(f.min(0.499 * fs), fs),
                };
                let t = 2.0 * (gs * a * w / (1.0 + (gm - 1.0) * w)).atan();
                (f, t / (PI / 2.0))
            })
            .collect();
        self.key = Some(key);
    }

    /// Draws the plot into `rect` (the axes area; labels go outside it).
    pub fn draw(
        &mut self,
        ui: &mut Ui,
        env: &mut Env<'_>,
        params: &OrthogonParams,
        rect: Rect,
        sample_rate: f64,
    ) {
        let s = params.settings();
        let engine = params.engine.value();
        let (edge_param, edge_id) = match engine {
            EngineChoice::LinearPhase => (&params.fir_edge, "fir_edge"),
            EngineChoice::ZeroLatency => (&params.iir_edge, "iir_edge"),
        };
        let fe = f64::from(edge_param.value());
        self.update(Key {
            engine,
            sample_rate,
            edge_hz: fe,
            tolerance: s.fir_tolerance,
            focus: s.focus,
            width: s.auto.width,
            level_law: s.auto.level_law,
        });

        let p = ui.painter().with_clip_rect(rect.expand(1.0));
        // Grid.
        for f in [5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0] {
            let x = p.round_to_pixel_center(x_of(rect, f));
            p.vline(x, rect.y_range(), Stroke::new(1.0, GRID));
            let text = if f >= 1000.0 {
                format!("{}k", f / 1000.0)
            } else {
                format!("{f}")
            };
            ui.painter().text(
                pos2(x, rect.bottom() + 6.0),
                Align2::CENTER_TOP,
                text,
                theme::font(9.5),
                TEXT_FAINT,
            );
        }
        for v in [0.0, 0.5, 1.0] {
            let y = p.round_to_pixel_center(y_of(rect, v));
            p.hline(
                rect.x_range(),
                y,
                Stroke::new(1.0, if v == 0.0 { LINE } else { GRID }),
            );
            ui.painter().text(
                pos2(rect.left() - 8.0, y),
                Align2::RIGHT_CENTER,
                if v == 1.0 {
                    "100 %".to_string()
                } else {
                    format!("{:.0}", 100.0 * v)
                },
                theme::font(9.5),
                TEXT_FAINT,
            );
        }

        // Below the accuracy edge: hatched.
        let xe = x_of(rect, fe).clamp(rect.left(), rect.right());
        let hatch = Rect::from_min_max(rect.min, pos2(xe, rect.bottom()));
        let hp = p.with_clip_rect(hatch);
        let mut x = hatch.left() - hatch.height();
        while x < hatch.right() {
            hp.line_segment(
                [
                    pos2(x, hatch.bottom()),
                    pos2(x + hatch.height(), hatch.top()),
                ],
                Stroke::new(1.0, theme::fade(COOL, 0.10)),
            );
            x += 7.0;
        }

        // Focus band.
        let focus = s.focus.effective();
        if focus.is_on() {
            let lo = focus.low_hz.map_or(rect.left(), |f| x_of(rect, f));
            let hi = focus.high_hz.map_or(rect.right(), |f| x_of(rect, f));
            p.rect_filled(
                Rect::from_x_y_ranges(lo..=hi, rect.y_range()),
                0.0,
                theme::fade(ACCENT, 0.05),
            );
        }

        // Curve with a soft fill.
        let pts: Vec<Pos2> = self
            .curve
            .iter()
            .map(|&(f, v)| pos2(x_of(rect, f), y_of(rect, v)))
            .collect();
        let mut mesh = Mesh::default();
        let top = theme::fade(ACCENT, 0.22);
        let bottom = theme::fade(ACCENT, 0.0);
        for (i, q) in pts.iter().enumerate() {
            mesh.colored_vertex(*q, top);
            mesh.colored_vertex(pos2(q.x, rect.bottom()), bottom);
            if i > 0 {
                let k = 2 * i as u32;
                mesh.add_triangle(k - 2, k - 1, k);
                mesh.add_triangle(k - 1, k + 1, k);
            }
        }
        p.add(Shape::mesh(mesh));
        p.add(Shape::line(pts, Stroke::new(2.0, ACCENT)));

        // Handles: accuracy edge, focus edges.
        let fe_new = edge_handle(
            ui,
            env,
            rect,
            edge_param,
            edge_id,
            fe,
            "fe",
            COOL,
            "Accuracy edge: drag to set the lowest frequency processed accurately.",
        );
        let _ = fe_new;
        if s.focus.is_on() {
            if params.focus_low_on.value() {
                let hi = if params.focus_high_on.value() {
                    f64::from(params.focus_high.value()) / 2.0
                } else {
                    f64::INFINITY
                };
                handle(
                    ui,
                    env,
                    rect,
                    &params.focus_low,
                    "focus_low",
                    focus.low_hz.unwrap_or(30.0),
                    15.0,
                    hi.min(200.0),
                    &self.curve,
                    "Focus low edge: drag to move.",
                );
            }
            if params.focus_high_on.value() {
                let lo = if params.focus_low_on.value() {
                    2.0 * f64::from(params.focus_low.value())
                } else {
                    0.0
                };
                handle(
                    ui,
                    env,
                    rect,
                    &params.focus_high,
                    "focus_high",
                    focus.high_hz.unwrap_or(250.0),
                    lo.max(60.0),
                    2000.0,
                    &self.curve,
                    "Focus high edge: drag to move.",
                );
            }
        }
        let _ = TEXT;
    }
}

/// Draggable vertical line for the accuracy edge.
#[allow(clippy::too_many_arguments)]
fn edge_handle(
    ui: &mut Ui,
    env: &mut Env<'_>,
    rect: Rect,
    param: &FloatParam,
    id: &'static str,
    f: f64,
    label: &str,
    color: Color32,
    help: &'static str,
) -> f64 {
    let x = x_of(rect, f);
    let hit = Rect::from_x_y_ranges(x - 5.0..=x + 5.0, rect.y_range());
    let response = ui.interact(hit, ui.scope_id().with(("edge", id)), Sense::drag());
    if response.hovered() || response.dragged() {
        env.help = Some(help);
    }
    if response.drag_started() {
        env.setter.begin_set_parameter(param);
    }
    if response.dragged()
        && let Some(pos) = response.interact_pointer_pos()
    {
        let v = f_of(rect, pos.x).clamp(5.0, 60.0);
        env.setter
            .set_parameter(param, (v * 10.0).round() as f32 / 10.0);
        env.touched = Some(id);
    }
    if response.drag_stopped() {
        env.setter.end_set_parameter(param);
    }
    let p = ui.painter();
    let hot = response.hovered() || response.dragged();
    let x = p.round_to_pixel_center(x);
    p.vline(
        x,
        rect.y_range(),
        Stroke::new(if hot { 1.5 } else { 1.0 }, theme::fade(color, 0.7)),
    );
    p.text(
        pos2(x + 4.0, rect.top() + 2.0),
        Align2::LEFT_TOP,
        format!("{label} {:.0} Hz", param.value()),
        theme::font_medium(9.5),
        if hot { TEXT } else { theme::fade(color, 0.9) },
    );
    if env.updating == Some(id) {
        ui.ctx().request_repaint();
    }
    f
}

/// Draggable focus-edge handle on the curve.
#[allow(clippy::too_many_arguments)]
fn handle(
    ui: &mut Ui,
    env: &mut Env<'_>,
    rect: Rect,
    param: &FloatParam,
    id: &'static str,
    f: f64,
    min: f64,
    max: f64,
    curve: &[(f64, f64)],
    help: &'static str,
) {
    let x = x_of(rect, f);
    let v = curve
        .iter()
        .min_by(|a, b| (a.0 - f).abs().total_cmp(&(b.0 - f).abs()))
        .map_or(0.5, |c| c.1);
    let center = pos2(x, y_of(rect, v));
    let hit = Rect::from_center_size(center, vec2(18.0, 18.0));
    let response = ui.interact(hit, ui.scope_id().with(("handle", id)), Sense::drag());
    if response.hovered() || response.dragged() {
        env.help = Some(help);
    }
    if response.drag_started() {
        env.setter.begin_set_parameter(param);
    }
    if response.dragged()
        && let Some(pos) = response.interact_pointer_pos()
    {
        let v = f_of(rect, pos.x).clamp(min, max.max(min));
        env.setter.set_parameter(param, v as f32);
        env.touched = Some(id);
    }
    if response.drag_stopped() {
        env.setter.end_set_parameter(param);
    }
    let p = ui.painter();
    let hot = response.hovered() || response.dragged();
    p.circle_filled(center, if hot { 6.5 } else { 5.5 }, theme::BG);
    p.circle_stroke(
        center,
        if hot { 6.5 } else { 5.5 },
        Stroke::new(2.0, ACCENT),
    );
    let text = param.normalized_value_to_string(param.unmodulated_normalized_value(), true);
    let pos = center + vec2(0.0, -16.0);
    p.text(
        pos,
        Align2::CENTER_BOTTOM,
        text,
        theme::font_medium(10.0),
        if hot { TEXT } else { TEXT_DIM },
    );
    if env.updating == Some(id) {
        let a = 0.45 + 0.35 * (env.time * 7.5).sin() as f32;
        p.circle_stroke(center, 10.0, Stroke::new(1.5, theme::fade(ACCENT, a)));
        ui.ctx().request_repaint();
    }
}
