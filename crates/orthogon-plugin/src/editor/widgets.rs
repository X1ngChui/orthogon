//! The widget kit: knobs, segmented switches, power toggles, buttons and labels, all bound to
//! host parameters through a [`ParamSetter`] (so every edit is a host automation gesture).
//!
//! Widgets are placed at absolute rectangles in the editor's fixed coordinate system (points);
//! the zoom factor scales the whole editor.
//!
//! Mouse: drag up/down (or left/right) to change a knob, Shift for fine steps, double-click for
//! the default value, wheel for small steps.

use super::theme::{self, ACCENT, LINE, RAISED, RAISED_HOVER, TEXT, TEXT_DIM, TEXT_FAINT, TRACK};
use egui::{
    Align2, Color32, CornerRadius, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui,
    pos2, vec2,
};
use nice_plug::prelude::{Enum, EnumParam, Param, ParamSetter};
use std::f32::consts::{PI, TAU};

/// Per-frame context shared by all widgets.
pub struct Env<'a> {
    /// Sends parameter changes to the host.
    pub setter: ParamSetter<'a>,
    /// Help text of the hovered control (shown in the status bar).
    pub help: Option<&'static str>,
    /// IDs of the parameters drawn this frame (the reachability test reads them).
    pub drawn: Vec<&'static str>,
    /// ID of the structural parameter changed last, while its change is still being applied.
    pub updating: Option<&'static str>,
    /// Set when the user changes a structural parameter this frame.
    pub touched: Option<&'static str>,
    /// Time in seconds (animations).
    pub time: f64,
}

impl Env<'_> {
    fn hover(&mut self, response: &Response, help: &'static str) {
        if response.hovered() || response.dragged() {
            self.help = Some(help);
        }
    }

    /// Sets `param` to `plain` as one complete gesture.
    pub fn set<P: Param>(&mut self, param: &P, id: &'static str, plain: P::Plain) {
        self.setter.begin_set_parameter(param);
        self.setter.set_parameter(param, plain);
        self.setter.end_set_parameter(param);
        self.note_change(param, id);
    }

    fn note_change<P: Param>(&mut self, param: &P, id: &'static str) {
        if param
            .flags()
            .contains(nice_plug::prelude::ParamFlags::NON_AUTOMATABLE)
        {
            self.touched = Some(id);
        }
    }

    /// Draws the "updating" ring around `rect` when `id` is being applied.
    fn updating_mark(&self, ui: &Ui, id: &'static str, rect: Rect, radius: f32) {
        if self.updating == Some(id) {
            let a = 0.45 + 0.35 * (self.time * TAU as f64 * 1.2).sin() as f32;
            ui.painter().rect_stroke(
                rect.expand(3.0),
                radius + 3.0,
                Stroke::new(1.5, theme::fade(ACCENT, a)),
                StrokeKind::Outside,
            );
            ui.ctx().request_repaint();
        }
    }
}

/// Appearance of a knob.
#[derive(Clone, Copy, Debug)]
pub struct KnobStyle {
    /// Radius of the value arc in points.
    pub radius: f32,
    /// Arc width in points.
    pub arc: f32,
    /// Normalised value the value arc starts from (0 for unipolar parameters).
    pub origin: f32,
    /// Arc colour.
    pub color: Color32,
}

impl KnobStyle {
    /// Large knob (Width).
    pub const HERO: Self = Self {
        radius: 34.0,
        arc: 3.5,
        origin: 0.0,
        color: ACCENT,
    };
    /// Standard knob.
    pub const NORMAL: Self = Self {
        radius: 23.0,
        arc: 2.75,
        origin: 0.0,
        color: ACCENT,
    };
    /// Small knob (advanced settings).
    pub const SMALL: Self = Self {
        radius: 15.0,
        arc: 2.25,
        origin: 0.0,
        color: ACCENT,
    };

    /// The same style with another arc colour.
    pub const fn color(self, color: Color32) -> Self {
        Self { color, ..self }
    }

    /// The same style with the value arc starting at the normalised value `origin`.
    pub const fn origin(self, origin: f32) -> Self {
        Self { origin, ..self }
    }
}

const ARC_START: f32 = 0.75 * PI;
const ARC_SWEEP: f32 = 1.5 * PI;

/// Points of an arc around `c` from angle `a` to `b` (screen coordinates, y down).
fn arc_points(c: Pos2, r: f32, a: f32, b: f32) -> Vec<Pos2> {
    let n = ((b - a).abs() / (PI / 48.0)).ceil().max(2.0) as usize;
    (0..=n)
        .map(|i| {
            let t = a + (b - a) * i as f32 / n as f32;
            c + r * vec2(t.cos(), t.sin())
        })
        .collect()
}

/// A rotary control bound to `param`, centred at `center`. The label is drawn below the knob,
/// the value below the label. `detents` are normalised values the knob snaps to while
/// dragging (not with Shift).
#[allow(clippy::too_many_arguments)]
pub fn knob<P: Param>(
    ui: &mut Ui,
    env: &mut Env<'_>,
    param: &P,
    id: &'static str,
    center: Pos2,
    style: KnobStyle,
    label: &str,
    help: &'static str,
    detents: &[f32],
    enabled: bool,
) -> Response {
    env.drawn.push(id);
    let r = style.radius;
    let rect = Rect::from_center_size(center, vec2(2.0 * r + 8.0, 2.0 * r + 8.0));
    let wid = ui.scope_id().with(id);
    let response = ui.interact(rect, wid, Sense::click_and_drag());
    env.hover(&response, help);

    // Interaction.
    let fine = ui.input(|i| i.modifiers.shift);
    if response.drag_started() {
        env.setter.begin_set_parameter(param);
        let v = param.unmodulated_normalized_value();
        ui.data_mut(|d| d.insert_temp(wid, v));
    }
    if response.dragged() {
        let d = response.drag_delta();
        let speed = if fine { 1.0 / 1500.0 } else { 1.0 / 220.0 };
        let raw: f32 = ui.data(|m| m.get_temp(wid)).unwrap_or(0.0);
        let raw = (raw + (d.x - d.y) * speed).clamp(0.0, 1.0);
        ui.data_mut(|m| m.insert_temp(wid, raw));
        let snapped = if fine {
            raw
        } else {
            detents
                .iter()
                .copied()
                .find(|&s| (s - raw).abs() < 0.025)
                .unwrap_or(raw)
        };
        env.setter
            .set_parameter(param, param.preview_plain(snapped));
        env.note_change(param, id);
    }
    if response.drag_stopped() {
        env.setter.end_set_parameter(param);
    }
    if response.double_clicked() {
        env.set(param, id, param.default_plain_value());
    }
    if response.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll != 0.0 {
            let step = if fine { 0.002 } else { 0.02 } * scroll.signum();
            let v = (param.unmodulated_normalized_value() + step).clamp(0.0, 1.0);
            env.set(param, id, param.preview_plain(v));
        }
    }

    // Drawing.
    let v = param.unmodulated_normalized_value();
    let alpha = if enabled { 1.0 } else { 0.4 };
    let p = ui.painter();
    p.add(Shape::line(
        arc_points(center, r, ARC_START, ARC_START + ARC_SWEEP),
        Stroke::new(style.arc, TRACK),
    ));
    let from = style.origin;
    let (a, b) = (
        ARC_START + ARC_SWEEP * from.min(v),
        ARC_START + ARC_SWEEP * from.max(v),
    );
    if b - a > 1e-3 {
        p.add(Shape::line(
            arc_points(center, r, a, b),
            Stroke::new(style.arc, theme::fade(style.color, alpha)),
        ));
    }
    let body = r - style.arc - 3.0;
    let hot = response.hovered() || response.dragged();
    p.circle_filled(center, body, if hot { RAISED_HOVER } else { RAISED });
    p.circle_stroke(center, body, Stroke::new(1.0, LINE));
    let ang = ARC_START + ARC_SWEEP * v;
    let dir = vec2(ang.cos(), ang.sin());
    p.line_segment(
        [center + dir * body * 0.35, center + dir * body * 0.85],
        Stroke::new(if r > 25.0 { 2.5 } else { 2.0 }, theme::fade(TEXT, alpha)),
    );
    env.updating_mark(ui, id, rect.shrink(4.0), r);

    // Label and value.
    let label_y = center.y + r + 9.0;
    let p = ui.painter();
    let job = theme::caps(
        label,
        theme::font(9.5),
        theme::fade(TEXT_DIM, alpha.max(0.6)),
        0.9,
    );
    let galley = p.layout_job(job);
    p.galley(
        pos2(center.x - galley.size().x / 2.0, label_y),
        galley,
        TEXT_DIM,
    );
    p.text(
        pos2(center.x, label_y + 14.0),
        Align2::CENTER_TOP,
        param.normalized_value_to_string(v, true),
        theme::font_medium(if r > 25.0 { 13.5 } else { 12.0 }),
        theme::fade(TEXT, alpha),
    );
    response
}

/// A segmented switch for an enum parameter; `labels` follow the variant order.
#[allow(clippy::too_many_arguments)]
pub fn segmented<T: Enum + PartialEq + Copy + 'static>(
    ui: &mut Ui,
    env: &mut Env<'_>,
    param: &EnumParam<T>,
    id: &'static str,
    rect: Rect,
    labels: &[&str],
    vertical: bool,
    help: &'static str,
) {
    env.drawn.push(id);
    let n = labels.len();
    let current = param.value().to_index();
    let p = ui.painter();
    p.rect_filled(rect, 5.0, TRACK);
    for (i, label) in labels.iter().enumerate() {
        let cell = if vertical {
            let h = rect.height() / n as f32;
            Rect::from_min_size(rect.min + vec2(0.0, h * i as f32), vec2(rect.width(), h))
        } else {
            let w = rect.width() / n as f32;
            Rect::from_min_size(rect.min + vec2(w * i as f32, 0.0), vec2(w, rect.height()))
        };
        let response = ui.interact(cell, ui.scope_id().with((id, i)), Sense::click());
        env.hover(&response, help);
        if response.clicked() && i != current {
            env.set(param, id, T::from_index(i));
        }
        let selected = i == current;
        let p = ui.painter();
        if selected {
            p.rect_filled(cell.shrink(2.0), 4.0, RAISED_HOVER);
        } else if response.hovered() {
            p.rect_filled(cell.shrink(2.0), 4.0, theme::fade(RAISED, 0.7));
        }
        let color = if selected {
            ACCENT
        } else if response.hovered() {
            TEXT
        } else {
            TEXT_DIM
        };
        let job = theme::caps(label, theme::font_medium(10.0), color, 0.6);
        let galley = p.layout_job(job);
        p.galley(cell.center() - galley.size() / 2.0, galley, color);
    }
    env.updating_mark(ui, id, rect, 5.0);
}

/// A power-style on/off toggle for a boolean parameter, as a circle of `radius` at `center`.
#[allow(clippy::too_many_arguments)]
pub fn power<P: Param<Plain = bool>>(
    ui: &mut Ui,
    env: &mut Env<'_>,
    param: &P,
    id: &'static str,
    center: Pos2,
    radius: f32,
    help: &'static str,
    enabled: bool,
) -> bool {
    env.drawn.push(id);
    let rect = Rect::from_center_size(center, vec2(2.0 * radius, 2.0 * radius));
    let response = ui.interact(rect.expand(2.0), ui.scope_id().with(id), Sense::click());
    env.hover(&response, help);
    let on = param.unmodulated_plain_value();
    if response.clicked() {
        env.set(param, id, !on);
    }
    let on = param.unmodulated_plain_value();
    let p = ui.painter();
    let fill = if response.hovered() {
        RAISED_HOVER
    } else {
        RAISED
    };
    p.circle_filled(center, radius, fill);
    let color = match (on, enabled) {
        (true, true) => ACCENT,
        (true, false) => theme::fade(ACCENT, 0.45),
        (false, _) => TEXT_FAINT,
    };
    let r = radius * 0.5;
    // Power symbol: an open ring and a vertical bar.
    p.add(Shape::line(
        arc_points(center, r, -0.5 * PI + 0.75, 1.5 * PI - 0.75),
        Stroke::new(1.6, color),
    ));
    p.line_segment(
        [center + vec2(0.0, -r - 1.5), center + vec2(0.0, -0.1 * r)],
        Stroke::new(1.6, color),
    );
    if on && enabled {
        p.circle_stroke(center, radius, Stroke::new(1.0, theme::fade(ACCENT, 0.5)));
    }
    on
}

/// A text button; `active` draws it highlighted. Returns whether it was clicked.
pub fn button(
    ui: &mut Ui,
    env: &mut Env<'_>,
    rect: Rect,
    label: &str,
    active: bool,
    help: &'static str,
) -> bool {
    let response = ui.interact(rect, ui.scope_id().with(("button", label)), Sense::click());
    env.hover(&response, help);
    let p = ui.painter();
    let stroke = if active {
        Stroke::new(1.0, ACCENT)
    } else if response.hovered() {
        Stroke::new(1.0, TEXT_DIM)
    } else {
        Stroke::new(1.0, LINE)
    };
    if active {
        p.rect_filled(rect, 5.0, theme::fade(ACCENT, 0.12));
    } else if response.hovered() {
        p.rect_filled(rect, 5.0, theme::fade(RAISED, 0.6));
    }
    p.rect_stroke(rect, 5.0, stroke, StrokeKind::Inside);
    let color = if active { ACCENT } else { TEXT };
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        theme::font_medium(11.0),
        color,
    );
    response.clicked()
}

/// A section header: uppercase, letter-spaced, dim.
pub fn header(ui: &Ui, pos: Pos2, text: &str, color: Color32) {
    let p = ui.painter();
    let galley = p.layout_job(theme::caps(text, theme::font_semibold(10.0), color, 1.4));
    p.galley(pos, galley, color);
}

/// A centred, uppercase caption.
pub fn caption(ui: &Ui, center_top: Pos2, text: &str, color: Color32) {
    let p = ui.painter();
    let galley = p.layout_job(theme::caps(text, theme::font(9.5), color, 0.9));
    p.galley(
        pos2(center_top.x - galley.size().x / 2.0, center_top.y),
        galley,
        color,
    );
}

/// A rounded panel.
pub fn panel(ui: &Ui, rect: Rect) {
    ui.painter()
        .rect_filled(rect, CornerRadius::same(8), theme::PANEL);
}

/// Hairline divider.
pub fn hline(ui: &Ui, x: impl Into<egui::Rangef>, y: f32) {
    let p = ui.painter();
    let y = p.round_to_pixel_center(y);
    p.hline(x, y, Stroke::new(1.0, LINE));
}

/// Vertical hairline divider.
pub fn vline(ui: &Ui, x: f32, y: impl Into<egui::Rangef>) {
    let p = ui.painter();
    let x = p.round_to_pixel_center(x);
    p.vline(x, y, Stroke::new(1.0, LINE));
}

/// Formats `v` with two decimals and an explicit sign; values that round to zero show as
/// `0.00`.
pub fn signed(v: f64) -> String {
    let v = if v.abs() < 0.005 { 0.0 } else { v };
    if v > 0.0 {
        format!("+{v:.2}")
    } else if v < 0.0 {
        format!("\u{2212}{:.2}", -v)
    } else {
        "0.00".into()
    }
}

/// Formats a level change in dB with an explicit sign (−0.00 shown as 0.00).
pub fn signed_db(v: f64) -> String {
    let v = if v.abs() < 0.005 { 0.0 } else { v };
    if v > 0.0 {
        format!("+{v:.2} dB")
    } else if v < 0.0 {
        format!("\u{2212}{:.2} dB", -v)
    } else {
        "0.00 dB".into()
    }
}

/// An `egui` id helper for overlay areas.
pub fn area_id(name: &str) -> egui::Id {
    egui::Id::unique(("orthogon", name))
}
