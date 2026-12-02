//! The editor (egui through `nice-plug-egui`).
//!
//! Layout, top to bottom, in a fixed 960 × 600 point canvas that the UI scale (75–250 %, on top
//! of the system's display scale) enlarges as a whole:
//!
//! * top bar: product mark, engine switch, latency, UI scale;
//! * quadrature scope (with orientation), width across frequency (focus and accuracy-edge
//!   handles), output meters;
//! * main controls: width, level law with its three presets, focus band, output, monitor;
//! * read-outs: correlation (theoretical and measured), in-band mono-fold and stereo-power
//!   level changes side by side (decision D28), engine figures; the advanced drawer takes this
//!   strip's place (mono phase, source, keep input side, accuracy edge, FIR tolerance or IIR
//!   order, classic preset);
//! * status bar: hover help, advanced, bypass.
//!
//! The editor only reads parameters and the [`Feed`]; every change goes to the host as an
//! automation gesture.

mod meters;
mod plot;
mod scope;
pub mod theme;
mod widgets;

use crate::params::{EngineChoice, OrthogonParams, ToleranceChoice};
use crate::telemetry::{Feed, Status};
use egui::{self, Align2, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};
use nice_plug::context::gui::GuiContext;
use nice_plug::prelude::ParamSetter;
use nice_plug_egui::{EguiEditor, EguiEditorState, EguiNiceSettings, NiceEguiApp, RepaintNotifier};
use orthogon_dsp::Engine;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use theme::{ACCENT, COOL, TEXT, TEXT_DIM, TEXT_FAINT};
use widgets::{Env, KnobStyle};

/// Canvas size in points at 100 %.
pub const WIDTH: f32 = 960.0;
/// Canvas height in points at 100 %.
pub const HEIGHT: f32 = 600.0;
/// UI scales offered, in percent.
pub const SCALES: [u32; 7] = [75, 100, 125, 150, 175, 200, 250];

/// Editor state that lives as long as the plug-in instance (the window may open and close).
#[derive(Debug, Default)]
pub struct EditorState {
    advanced: bool,
    scale_menu: bool,
    scope: scope::Scope,
    plot: plot::Plot,
    meters: meters::Meters,
    status: Option<Status>,
    /// Structural parameter changed last by the user, and when.
    touched: Option<(&'static str, f64)>,
    last_time: Option<f64>,
}

impl EditorState {
    /// Opens or closes the advanced drawer.
    pub fn toggle_advanced(&mut self) {
        self.advanced = !self.advanced;
    }
}

/// Help shown in the status bar when nothing is hovered.
const IDLE_HELP: &str = "Orthogon \u{2014} mono-safe quadrature widening for the low end. \
    Hover over a control for help.";

const HELP_ENGINE: &str = "Engine. Linear phase: exact quadrature and an exactly delayed mono \
    fold-down; adds latency. Zero latency: for tracking and live playing; put Orthogon in \
    Reference monitor mode on companion tracks to keep them phase-aligned.";
const HELP_WIDTH: &str = "Width: the phase angle between the channels, 0 % (mono) to 100 % \
    (90\u{b0}, quadrature). The mono fold-down never cancels.";
const HELP_LEVEL: &str = "Level law: where the 3 dB difference between mono and stereo goes. \
    0 keeps the mono fold-down level, 1 keeps the stereo power, \u{bd} splits it.";
const HELP_CLUB: &str = "Club / Mono first (\u{3bb} = 0): the mono fold-down level does not \
    change with width; stereo playback gets up to +3 dB louder.";
const HELP_BALANCED: &str = "Balanced (\u{3bb} = \u{bd}): at full width the mono fold-down is \
    1.5 dB quieter and stereo playback 1.5 dB louder (the \u{2212}4.5 dB pan-law analogue).";
const HELP_PHONES: &str = "Headphones / Streaming first (\u{3bb} = 1): stereo power does not \
    change with width; the mono fold-down gets up to 3 dB quieter.";
const HELP_FOCUS: &str = "Focus: widen only a band (Linkwitz\u{2013}Riley edges). Outside it the \
    signal stays centred.";
const HELP_LOW: &str = "Focus low edge: below it the signal stays centred. Power button: edge \
    on/off.";
const HELP_HIGH: &str = "Focus high edge: above it the signal stays centred (at least one \
    octave above the low edge). Power button: edge on/off.";
const HELP_SLOPE: &str = "Focus slope: 12 or 24 dB per octave (Linkwitz\u{2013}Riley).";
const HELP_OUTPUT: &str = "Output gain.";
const HELP_MONITOR: &str = "Monitor. Stereo: normal output. Mono: the fold-down (M, M). Side: \
    what the widening adds (S, \u{2212}S). Reference: no widening, only the engine's phase \
    path \u{2014} use it on companion tracks (kick) with the zero-latency engine.";
const HELP_ORIENT: &str = "Orientation: which channel leads by the quadrature phase.";
const HELP_PHASE: &str = "Mono phase: common phase rotation of both channels (exact above the \
    accuracy edge). 0\u{b0} keeps the mono fold-down an unrotated copy of the input.";
const HELP_SOURCE: &str = "Source: the signal that is widened \u{2014} the mid (L + R)/2, or the \
    left or right input.";
const HELP_KEEP: &str = "Keep input side: an input that is already stereo keeps its own side \
    signal (phase-matched); the generated quadrature side is added to it.";
const HELP_EDGE: &str = "Accuracy edge: the lowest frequency processed accurately. Below it the \
    widening fades out. A lower edge needs a longer filter (more latency in linear phase).";
const HELP_TOL: &str = "FIR tolerance: amplitude accuracy of the Hilbert filter. Tighter \
    means a longer filter and more latency.";
const HELP_AUTO: &str = "Automatic order: the least order whose quadrature error stays within \
    0.1\u{b0}.";
const HELP_ORDER: &str = "IIR order: more sections, smaller quadrature error (used when \
    automatic order is off).";
const HELP_CLASSIC: &str = "Classic preset: the textbook form L = x, R = Hilbert(x) (\u{3bb} = 1, \
    width 100 %, L leads, mono phase 45\u{b0}, focus off).";
const HELP_BYPASS: &str = "Bypass: a 20 ms fade to the reference path at 0 dB. Linear phase: \
    the input, delayed by the latency. Zero latency: the input through the engine's all-pass, \
    phase-aligned with the processed signal rather than untouched; the host's own bypass \
    (removing the plug-in) gives the untouched input.";
const HELP_ADVANCED: &str = "Advanced settings: mono phase, source, keep input side, accuracy \
    edge, FIR tolerance or IIR order, classic preset.";
const HELP_SCALE: &str = "Editor size, on top of the system's display scale.";

/// The egui application.
pub struct OrthogonEditor {
    params: Arc<OrthogonParams>,
    feed: Feed,
    state: EditorState,
    gui: Option<GuiContext>,
}

impl std::fmt::Debug for OrthogonEditor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OrthogonEditor").finish_non_exhaustive()
    }
}

impl OrthogonEditor {
    /// A new editor for `params`, fed by `feed`.
    pub fn new(params: Arc<OrthogonParams>, feed: Feed) -> Self {
        Self {
            params,
            feed,
            state: EditorState::default(),
            gui: None,
        }
    }
}

impl NiceEguiApp for OrthogonEditor {
    fn build(
        &mut self,
        egui_ctx: egui::Context,
        gui: GuiContext,
        _frame: &mut nice_plug_egui::Frame,
    ) -> Result<(), nice_plug_egui::baseview::HandlerError> {
        theme::install(&egui_ctx);
        egui_ctx.set_zoom_factor(self.params.ui_scale() as f32 / 100.0);
        self.feed.set_open(true);
        self.gui = Some(gui);
        Ok(())
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut nice_plug_egui::Frame) {
        let Some(gui) = self.gui.clone() else {
            return;
        };
        draw(
            ui,
            &mut self.state,
            &self.params,
            &mut self.feed,
            gui.param_setter(),
        );
    }

    fn editor_closed(&mut self) {
        self.feed.set_open(false);
        self.gui = None;
    }
}

/// Creates the editor.
pub fn create(params: Arc<OrthogonParams>, feed: Feed) -> Option<EguiEditor<OrthogonEditor>> {
    let state = EguiEditorState::from_size(
        nice_plug::editor::dpi::LogicalSize::new(WIDTH, HEIGHT),
        params.ui_scale() as f32 / 100.0,
    );
    nice_plug_egui::create_egui_editor(
        state,
        RepaintNotifier::new(),
        EguiNiceSettings::new().with_tile(crate::brand::PRODUCT),
        OrthogonEditor::new(params, feed),
    )
}

/// Draws one frame. Returns the IDs of the parameters that have a control in this frame.
pub fn draw(
    ui: &mut Ui,
    state: &mut EditorState,
    params: &OrthogonParams,
    feed: &mut Feed,
    setter: ParamSetter<'_>,
) -> Vec<&'static str> {
    let now = ui.input(|i| i.time);
    let dt = state
        .last_time
        .map_or(1.0 / 60.0, |t| (now - t) as f32)
        .clamp(0.0f32, 0.25);
    state.last_time = Some(now);

    // Data from the audio thread.
    if let Some(s) = feed.status() {
        state.status = Some(s);
    }
    state.scope.update(feed);
    state.meters.update(feed.take_peaks(), now, dt);
    let correlation = feed.correlation();
    let status = state.status;
    let updating = status.is_some_and(|s| s.updating);
    if let Some((_, t)) = state.touched
        && !updating
        && now - t > 0.25
    {
        state.touched = None;
    }

    let mut env = Env {
        setter,
        help: None,
        drawn: Vec::new(),
        updating: state.touched.map(|t| t.0),
        touched: None,
        time: now,
    };
    let origin = ui.max_rect().min;
    let at = |x: f32, y: f32| origin + vec2(x, y);
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_min_max(at(x0, y0), at(x1, y1));

    ui.painter()
        .rect_filled(rect(0.0, 0.0, WIDTH, HEIGHT), 0.0, theme::BG);

    top_bar(ui, &mut env, state, params, status, &rect, &at);

    // Scope.
    let scope_panel = rect(12.0, 56.0, 282.0, 314.0);
    widgets::panel(ui, scope_panel);
    widgets::header(ui, at(24.0, 66.0), "Quadrature scope", TEXT_DIM);
    state.scope.draw(ui, at(147.0, 176.0), 80.0, dt);
    widgets::segmented(
        ui,
        &mut env,
        &params.orientation,
        "orientation",
        rect(57.0, 280.0, 237.0, 304.0),
        &["L leads", "R leads"],
        false,
        HELP_ORIENT,
    );

    // Width across frequency.
    let plot_panel = rect(290.0, 56.0, 836.0, 314.0);
    widgets::panel(ui, plot_panel);
    widgets::header(ui, at(302.0, 66.0), "Width across frequency", TEXT_DIM);
    let fs = status.map_or(48_000.0, |s| s.sample_rate);
    state
        .plot
        .draw(ui, &mut env, params, rect(330.0, 92.0, 822.0, 286.0), fs);

    // Meters.
    let meter_panel = rect(844.0, 56.0, 948.0, 314.0);
    widgets::panel(ui, meter_panel);
    widgets::header(ui, at(856.0, 66.0), "Output", TEXT_DIM);
    state.meters.draw(ui, rect(850.0, 84.0, 940.0, 306.0));

    controls(ui, &mut env, params, &rect, &at);

    if state.advanced {
        advanced(ui, &mut env, params, &rect, &at);
    } else {
        readouts(ui, params, status, correlation, &rect, &at);
    }

    status_bar(ui, &mut env, state, params, &rect, &at);

    if state.scale_menu {
        scale_menu(ui, &mut env, state, params, &rect);
    }

    if let Some(id) = env.touched {
        state.touched = Some((id, now));
    }
    // Repaint: smoothly while there is signal or an animation, otherwise a few times a second
    // (to pick up parameter changes from the host and status changes).
    let busy = state.scope.active() || state.meters.active() || state.touched.is_some();
    ui.ctx().request_repaint_after(if busy {
        std::time::Duration::from_millis(16)
    } else {
        std::time::Duration::from_millis(200)
    });
    env.drawn
}

type RectFn<'a> = dyn Fn(f32, f32, f32, f32) -> Rect + 'a;
type AtFn<'a> = dyn Fn(f32, f32) -> Pos2 + 'a;

fn top_bar(
    ui: &mut Ui,
    env: &mut Env<'_>,
    state: &mut EditorState,
    params: &OrthogonParams,
    status: Option<Status>,
    rect: &RectFn<'_>,
    at: &AtFn<'_>,
) {
    let p = ui.painter();
    widgets::hline(ui, rect(0.0, 0.0, WIDTH, 0.0).x_range(), at(0.0, 47.5).y);
    // Product mark: a right angle with its square.
    let o = at(20.0, 33.0);
    let stroke = Stroke::new(2.25, ACCENT);
    p.line_segment([o, o + vec2(0.0, -18.0)], stroke);
    p.line_segment([o, o + vec2(18.0, 0.0)], stroke);
    p.rect_stroke(
        Rect::from_min_size(o + vec2(0.0, -7.0), vec2(7.0, 7.0)),
        0.0,
        Stroke::new(1.25, TEXT_DIM),
        egui::StrokeKind::Middle,
    );
    let galley = p.layout_job(theme::caps(
        "Orthogon",
        theme::font_semibold(17.0),
        TEXT,
        3.0,
    ));
    p.galley(
        at(48.0, 24.0) - vec2(0.0, galley.size().y / 2.0),
        galley,
        TEXT,
    );

    widgets::segmented(
        ui,
        env,
        &params.engine,
        "engine",
        rect(330.0, 11.0, 630.0, 37.0),
        &["Linear phase", "Zero latency"],
        false,
        HELP_ENGINE,
    );
    let p = ui.painter();
    let latency = match status {
        Some(s) => {
            let r = s.readouts;
            format!("{} smp \u{b7} {:.1} ms", r.latency_samples, r.latency_ms)
        }
        None => "\u{2014}".into(),
    };
    p.text(
        at(646.0, 18.0),
        Align2::LEFT_CENTER,
        "LATENCY",
        theme::font(9.0),
        TEXT_FAINT,
    );
    p.text(
        at(646.0, 31.0),
        Align2::LEFT_CENTER,
        latency,
        theme::font_medium(11.5),
        TEXT,
    );
    if env.updating.is_some() {
        let a = 0.5 + 0.4 * (env.time * 7.5).sin() as f32;
        p.text(
            at(770.0, 24.0),
            Align2::LEFT_CENTER,
            "updating\u{2026}",
            theme::font_medium(10.5),
            theme::fade(ACCENT, a),
        );
    }
    let scale = params.ui_scale();
    if widgets::button(
        ui,
        env,
        rect(872.0, 12.0, 948.0, 36.0),
        &format!("{scale} %  \u{25bc}"),
        state.scale_menu,
        HELP_SCALE,
    ) {
        state.scale_menu = !state.scale_menu;
    }
}

fn controls(
    ui: &mut Ui,
    env: &mut Env<'_>,
    params: &OrthogonParams,
    rect: &RectFn<'_>,
    at: &AtFn<'_>,
) {
    let panel = rect(12.0, 322.0, 948.0, 480.0);
    widgets::panel(ui, panel);
    for x in [168.0, 448.0, 744.0, 836.0] {
        widgets::vline(ui, at(x, 0.0).x, at(0.0, 336.0).y..=at(0.0, 466.0).y);
    }

    // Width.
    widgets::knob(
        ui,
        env,
        &params.width,
        "width",
        at(90.0, 390.0),
        KnobStyle::HERO,
        "Width",
        HELP_WIDTH,
        &[],
        true,
    );

    // Level law and its presets (decision D28).
    widgets::knob(
        ui,
        env,
        &params.level_law,
        "level_law",
        at(222.0, 392.0),
        KnobStyle::NORMAL.color(COOL),
        "Level law",
        HELP_LEVEL,
        &[0.0, 0.5, 1.0],
        true,
    );
    let law = params.level_law.value();
    let presets: [(&str, f32, &'static str); 3] = [
        ("Club / Mono first", 0.0, HELP_CLUB),
        ("Balanced", 0.5, HELP_BALANCED),
        ("Headphones / Streaming first", 1.0, HELP_PHONES),
    ];
    for (i, (label, value, help)) in presets.into_iter().enumerate() {
        let y = 350.0 + 34.0 * i as f32;
        if widgets::button(
            ui,
            env,
            rect(264.0, y, 436.0, y + 26.0),
            label,
            (law - value).abs() < 0.005,
            help,
        ) {
            env.set(&params.level_law, "level_law", value);
        }
    }

    // Focus.
    let focus_on = params.focus.value();
    widgets::power(
        ui,
        env,
        &params.focus,
        "focus",
        at(474.0, 346.0),
        10.0,
        HELP_FOCUS,
        true,
    );
    widgets::header(
        ui,
        at(490.0, 340.0),
        "Focus",
        if focus_on { TEXT } else { TEXT_DIM },
    );
    let low_on = params.focus_low_on.value();
    let high_on = params.focus_high_on.value();
    widgets::knob(
        ui,
        env,
        &params.focus_low,
        "focus_low",
        at(512.0, 398.0),
        KnobStyle::NORMAL,
        "Low edge",
        HELP_LOW,
        &[],
        focus_on && low_on,
    );
    widgets::power(
        ui,
        env,
        &params.focus_low_on,
        "focus_low_on",
        at(540.0, 368.0),
        7.5,
        HELP_LOW,
        focus_on,
    );
    widgets::knob(
        ui,
        env,
        &params.focus_high,
        "focus_high",
        at(600.0, 398.0),
        KnobStyle::NORMAL,
        "High edge",
        HELP_HIGH,
        &[],
        focus_on && high_on,
    );
    widgets::power(
        ui,
        env,
        &params.focus_high_on,
        "focus_high_on",
        at(628.0, 368.0),
        7.5,
        HELP_HIGH,
        focus_on,
    );
    widgets::segmented(
        ui,
        env,
        &params.focus_slope,
        "focus_slope",
        rect(658.0, 384.0, 732.0, 410.0),
        &["12", "24"],
        false,
        HELP_SLOPE,
    );
    widgets::caption(
        ui,
        at(695.0, 423.0),
        "Slope dB/oct",
        if focus_on { TEXT_DIM } else { TEXT_FAINT },
    );

    // Output.
    widgets::knob(
        ui,
        env,
        &params.output_gain,
        "output_gain",
        at(790.0, 392.0),
        KnobStyle::NORMAL.color(TEXT_DIM).origin(24.0 / 36.0),
        "Output",
        HELP_OUTPUT,
        &[24.0 / 36.0],
        true,
    );

    // Monitor.
    widgets::header(ui, at(852.0, 333.0), "Monitor", TEXT_DIM);
    widgets::segmented(
        ui,
        env,
        &params.monitor,
        "monitor",
        rect(850.0, 350.0, 936.0, 470.0),
        &["Stereo", "Mono", "Side", "Reference"],
        true,
        HELP_MONITOR,
    );
}

fn readouts(
    ui: &mut Ui,
    params: &OrthogonParams,
    status: Option<Status>,
    measured: Option<f32>,
    rect: &RectFn<'_>,
    at: &AtFn<'_>,
) {
    let panel = rect(12.0, 488.0, 948.0, 564.0);
    widgets::panel(ui, panel);
    for x in [330.0, 640.0] {
        widgets::vline(ui, at(x, 0.0).x, at(0.0, 498.0).y..=at(0.0, 554.0).y);
    }
    let s = params.settings();
    let theta = orthogon_dsp::law::width_angle(s.auto.width);
    let lambda = s.auto.level_law;

    // Correlation.
    widgets::header(ui, at(24.0, 497.0), "Correlation", TEXT_DIM);
    let theory = theta.cos() as f32;
    meters::correlation_bar(ui, rect(24.0, 526.0, 214.0, 536.0), measured, theory);
    let p = ui.painter();
    let num = |v: f32| widgets::signed(f64::from(v));
    p.text(
        at(230.0, 520.0),
        Align2::LEFT_CENTER,
        "cos \u{3b8}",
        theme::font(10.0),
        TEXT_DIM,
    );
    p.text(
        at(316.0, 520.0),
        Align2::RIGHT_CENTER,
        num(theory),
        theme::font_medium(12.0),
        TEXT,
    );
    p.text(
        at(230.0, 540.0),
        Align2::LEFT_CENTER,
        "measured",
        theme::font(10.0),
        TEXT_DIM,
    );
    p.text(
        at(316.0, 540.0),
        Align2::RIGHT_CENTER,
        measured.map_or("\u{2014}".into(), num),
        theme::font_medium(12.0),
        ACCENT,
    );

    // In-band level changes, side by side (D28).
    widgets::header(ui, at(342.0, 497.0), "In-band level change", TEXT_DIM);
    let mono = orthogon_dsp::law::mono_gain_db(theta, lambda);
    let stereo = orthogon_dsp::law::stereo_gain_db(theta, lambda);
    let p = ui.painter();
    p.text(
        at(342.0, 521.0),
        Align2::LEFT_CENTER,
        "MONO FOLD",
        theme::font(9.5),
        COOL,
    );
    p.text(
        at(342.0, 541.0),
        Align2::LEFT_CENTER,
        widgets::signed_db(mono),
        theme::font_medium(16.0),
        TEXT,
    );
    p.text(
        at(492.0, 521.0),
        Align2::LEFT_CENTER,
        "STEREO POWER",
        theme::font(9.5),
        ACCENT,
    );
    p.text(
        at(492.0, 541.0),
        Align2::LEFT_CENTER,
        widgets::signed_db(stereo),
        theme::font_medium(16.0),
        TEXT,
    );

    // Engine figures (of the design producing the output).
    let p = ui.painter();
    match status {
        Some(st) => {
            let r = st.readouts;
            let (title, line1, line2) = match r.engine {
                Engine::LinearPhase => (
                    "Linear phase",
                    format!(
                        "FIR length {} \u{b7} tolerance {} dB",
                        r.fir_length.unwrap_or(0),
                        r.fir_tolerance_db.unwrap_or(0.0)
                    ),
                    format!(
                        "latency {} smp \u{b7} {:.1} ms",
                        r.latency_samples, r.latency_ms
                    ),
                ),
                Engine::ZeroLatency => (
                    "Zero latency",
                    format!(
                        "order {} \u{b7} quadrature error {:.3}\u{b0}",
                        r.iir_order.unwrap_or(0),
                        r.iir_eps_deg.unwrap_or(0.0)
                    ),
                    format!(
                        "channel level difference \u{2264} {:.3} dB",
                        r.ild_bound_db.unwrap_or(0.0)
                    ),
                ),
            };
            widgets::header(ui, at(652.0, 497.0), title, TEXT_DIM);
            p.text(
                at(652.0, 522.0),
                Align2::LEFT_CENTER,
                line1,
                theme::font(11.0),
                TEXT,
            );
            p.text(
                at(652.0, 541.0),
                Align2::LEFT_CENTER,
                line2,
                theme::font(11.0),
                TEXT,
            );
        }
        None => {
            widgets::header(ui, at(652.0, 497.0), "Engine", TEXT_DIM);
            p.text(
                at(652.0, 522.0),
                Align2::LEFT_CENTER,
                "not processing",
                theme::font(11.0),
                TEXT_FAINT,
            );
        }
    }
}

fn advanced(
    ui: &mut Ui,
    env: &mut Env<'_>,
    params: &OrthogonParams,
    rect: &RectFn<'_>,
    at: &AtFn<'_>,
) {
    let panel = rect(12.0, 488.0, 948.0, 564.0);
    ui.painter().rect_filled(panel, 8.0, theme::RAISED);
    ui.painter().rect_stroke(
        panel,
        8.0,
        Stroke::new(1.0, theme::fade(ACCENT, 0.35)),
        egui::StrokeKind::Inside,
    );
    const ROW: f32 = 507.0;
    const CAPTION: f32 = 530.0;
    widgets::knob(
        ui,
        env,
        &params.mono_phase,
        "mono_phase",
        at(56.0, ROW),
        KnobStyle::SMALL.origin(0.5),
        "Mono phase",
        HELP_PHASE,
        &[0.25, 0.5, 0.75],
        true,
    );
    widgets::segmented(
        ui,
        env,
        &params.source,
        "source",
        rect(104.0, ROW - 12.0, 260.0, ROW + 12.0),
        &["Mid", "Left", "Right"],
        false,
        HELP_SOURCE,
    );
    widgets::caption(ui, at(182.0, CAPTION), "Source", TEXT_DIM);
    widgets::power(
        ui,
        env,
        &params.keep_side,
        "keep_side",
        at(320.0, ROW),
        10.0,
        HELP_KEEP,
        true,
    );
    widgets::caption(ui, at(320.0, CAPTION), "Keep input side", TEXT_DIM);

    let engine = params.engine.value();
    let (edge, edge_id) = match engine {
        EngineChoice::LinearPhase => (&params.fir_edge, "fir_edge"),
        EngineChoice::ZeroLatency => (&params.iir_edge, "iir_edge"),
    };
    widgets::knob(
        ui,
        env,
        edge,
        edge_id,
        at(428.0, ROW),
        KnobStyle::SMALL.color(COOL),
        "Accuracy edge",
        HELP_EDGE,
        &[],
        true,
    );
    match engine {
        EngineChoice::LinearPhase => {
            widgets::segmented::<ToleranceChoice>(
                ui,
                env,
                &params.fir_tolerance,
                "fir_tolerance",
                rect(500.0, ROW - 12.0, 700.0, ROW + 12.0),
                &["1", "0.5", "0.1", "0.01"],
                false,
                HELP_TOL,
            );
            widgets::caption(ui, at(600.0, CAPTION), "FIR tolerance dB", TEXT_DIM);
        }
        EngineChoice::ZeroLatency => {
            let auto = params.iir_auto_order.value();
            widgets::power(
                ui,
                env,
                &params.iir_auto_order,
                "iir_auto_order",
                at(532.0, ROW),
                10.0,
                HELP_AUTO,
                true,
            );
            widgets::caption(ui, at(532.0, CAPTION), "Auto order", TEXT_DIM);
            widgets::knob(
                ui,
                env,
                &params.iir_order,
                "iir_order",
                at(622.0, ROW),
                KnobStyle::SMALL.color(COOL),
                "Order",
                HELP_ORDER,
                &[],
                !auto,
            );
        }
    }
    let classic = rect(756.0, ROW - 13.0, 936.0, ROW + 13.0);
    if widgets::button(ui, env, classic, "Classic preset", false, HELP_CLASSIC) {
        classic_preset(env, params);
    }
    widgets::caption(ui, at(846.0, CAPTION), "L = x, R = Hilbert(x)", TEXT_FAINT);
}

/// Sets the classic two-channel form (design document, corollary "Classic form").
fn classic_preset(env: &mut Env<'_>, params: &OrthogonParams) {
    use crate::params::OrientationChoice;
    env.set(&params.level_law, "level_law", 1.0);
    env.set(&params.width, "width", 100.0);
    env.set(
        &params.orientation,
        "orientation",
        OrientationChoice::LeftLeads,
    );
    env.set(&params.mono_phase, "mono_phase", 45.0);
    env.set(&params.focus, "focus", false);
}

fn status_bar(
    ui: &mut Ui,
    env: &mut Env<'_>,
    state: &mut EditorState,
    params: &OrthogonParams,
    rect: &RectFn<'_>,
    at: &AtFn<'_>,
) {
    let bar = rect(0.0, 570.0, WIDTH, HEIGHT);
    ui.painter().rect_filled(bar, 0.0, theme::PANEL);
    widgets::hline(ui, bar.x_range(), bar.top() + 0.5);
    if widgets::button(
        ui,
        env,
        rect(712.0, 575.0, 822.0, 596.0),
        if state.advanced {
            "Advanced  \u{25bc}"
        } else {
            "Advanced  \u{25b2}"
        },
        state.advanced,
        HELP_ADVANCED,
    ) {
        state.advanced = !state.advanced;
    }
    env.drawn.push("bypass");
    let bypass = params.bypass.value();
    if widgets::button(
        ui,
        env,
        rect(830.0, 575.0, 948.0, 596.0),
        "Bypass",
        bypass,
        HELP_BYPASS,
    ) {
        env.set(&params.bypass, "bypass", !bypass);
    }
    // Help text last, so it reflects this frame's hover.
    let help = env.help.unwrap_or(IDLE_HELP);
    let clip = rect(12.0, 570.0, 700.0, HEIGHT);
    let galley = ui
        .painter()
        .layout(help.to_string(), theme::font(10.5), TEXT_DIM, clip.width());
    let y = at(0.0, 585.0).y - galley.size().y / 2.0;
    ui.painter()
        .with_clip_rect(clip)
        .galley(pos2(clip.left(), y), galley, TEXT_DIM);
}

fn scale_menu(
    ui: &mut Ui,
    env: &mut Env<'_>,
    state: &mut EditorState,
    params: &OrthogonParams,
    rect: &RectFn<'_>,
) {
    let current = params.ui_scale();
    let item_h = 24.0;
    let menu = rect(
        872.0,
        40.0,
        948.0,
        40.0 + 8.0 + item_h * SCALES.len() as f32,
    );
    let area = egui::Area::new(widgets::area_id("scale-menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(menu.min);
    area.show(ui.ctx(), |ui| {
        let p = ui.painter();
        p.rect_filled(menu, 6.0, theme::RAISED);
        p.rect_stroke(
            menu,
            6.0,
            Stroke::new(1.0, theme::LINE),
            egui::StrokeKind::Inside,
        );
        for (i, &scale) in SCALES.iter().enumerate() {
            let r = Rect::from_min_size(
                menu.min + vec2(4.0, 4.0 + item_h * i as f32),
                vec2(menu.width() - 8.0, item_h),
            );
            let response = ui.interact(r, widgets::area_id("scale").with(i), Sense::click());
            if response.hovered() {
                env.help = Some(HELP_SCALE);
                ui.painter().rect_filled(r, 4.0, theme::RAISED_HOVER);
            }
            ui.painter().text(
                r.center(),
                Align2::CENTER_CENTER,
                format!("{scale} %"),
                theme::font_medium(11.0),
                if scale == current { ACCENT } else { TEXT },
            );
            if response.clicked() {
                params.ui_scale.store(scale, Ordering::Relaxed);
                ui.ctx().set_zoom_factor(scale as f32 / 100.0);
                state.scale_menu = false;
            }
        }
    });
    // A click anywhere else closes the menu.
    if ui.input(|i| i.pointer.any_click())
        && !ui
            .input(|i| i.pointer.interact_pos())
            .is_some_and(|p| menu.contains(p) || rect(872.0, 12.0, 948.0, 36.0).contains(p))
    {
        state.scale_menu = false;
    }
}
