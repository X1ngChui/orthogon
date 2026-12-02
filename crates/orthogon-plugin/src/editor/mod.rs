//! The editor (egui through `nice-plug-egui`).
//!
//! One fixed canvas of 960 × 480 points, enlarged as a whole by the UI scale (75–250 %, on
//! top of the system's display scale; decision D35):
//!
//! * top bar: product mark, preset browser (previous/next, list, save, more), the monitoring
//!   label while a listening aid or Phase match is on, latency (phase-exact mode only) or
//!   "Updating…", the settings (gear) menu with the editor size;
//! * three sections, each a display above the controls it reflects:
//!   - stereo image: quadrature scope and correlation; width and mono/stereo priority;
//!   - width across frequency: the plot; the focus band;
//!   - output: meters; output level and monitor;
//! * the advanced drawer covers the controls row while open (the displays stay visible):
//!   engine (phase-exact mode, accurate down to, precision), stereo (swap sides, keep
//!   original stereo, source, phase rotation), companion tracks (phase match);
//! * status bar: hover help (empty unless a control is hovered), advanced, bypass.
//!
//! No theoretical or derived values are shown, only controls, meters and plain-language
//! labels (decision D44). The editor only reads parameters and the [`Feed`]; every change goes
//! to the host as an automation gesture.

mod meters;
mod plot;
mod scope;
pub mod theme;
mod widgets;

use crate::params::{
    EngineChoice, MonitorChoice, OrientationChoice, OrthogonParams, PresetRef, ToleranceChoice,
    description, level_law_text,
};
use crate::presets::{self, Library, Musical, Preset};
use crate::telemetry::{Feed, Status};
use egui::{Align2, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use nice_plug::context::gui::GuiContext;
use nice_plug::prelude::ParamSetter;
use nice_plug_egui::{EguiEditor, EguiEditorState, EguiNiceSettings, NiceEguiApp, RepaintNotifier};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use theme::{ACCENT, COOL, TEXT, TEXT_DIM, TEXT_FAINT};
use widgets::{Env, KnobStyle, SegStyle};

/// Canvas width in points at 100 %.
pub const WIDTH: f32 = 960.0;
/// Canvas height in points at 100 %.
pub const HEIGHT: f32 = 480.0;
/// UI scales offered, in percent.
pub const SCALES: [u32; 7] = [75, 100, 125, 150, 175, 200, 250];

const TOP: f32 = 48.0;
const SECTION_TOP: f32 = 56.0;
const SECTION_BOTTOM: f32 = 444.0;
/// Divider between the displays and the controls.
const DIVIDER: f32 = 300.0;
const STATUS_TOP: f32 = 452.0;
const A: (f32, f32) = (12.0, 308.0);
const B: (f32, f32) = (316.0, 748.0);
const C: (f32, f32) = (756.0, 948.0);

/// The layout regions in points: top bar, the three sections, status bar. Every text lies
/// inside one of them (the layout test checks this).
pub fn regions() -> [Rect; 5] {
    let r = |x0, y0, x1, y1| Rect::from_min_max(pos2(x0, y0), pos2(x1, y1));
    [
        r(0.0, 0.0, WIDTH, TOP),
        r(A.0, SECTION_TOP, A.1, SECTION_BOTTOM),
        r(B.0, SECTION_TOP, B.1, SECTION_BOTTOM),
        r(C.0, SECTION_TOP, C.1, SECTION_BOTTOM),
        r(0.0, STATUS_TOP, WIDTH, HEIGHT),
    ]
}

/// Open pop-up menu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Menu {
    #[default]
    None,
    Presets,
    Actions,
    Settings,
}

/// What the modal dialog does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DialogKind {
    SaveAs,
    Rename,
    Delete,
}

#[derive(Clone, Debug)]
struct Dialog {
    kind: DialogKind,
    text: String,
    error: Option<String>,
    focused: bool,
}

/// Editor state that lives as long as the plug-in instance (the window may open and close).
#[derive(Debug, Default)]
pub struct EditorState {
    advanced: bool,
    menu: Menu,
    dialog: Option<Dialog>,
    scope: scope::Scope,
    plot: plot::Plot,
    meters: meters::Meters,
    status: Option<Status>,
    /// Structural parameter changed last by the user, and when.
    touched: Option<(&'static str, f64)>,
    /// Since when the engine has been reporting "updating".
    updating_since: Option<f64>,
    last_time: Option<f64>,
    /// The user preset folder (looked up on first use).
    library: Option<Library>,
    library_checked: bool,
    user_presets: Vec<Preset>,
    /// An error to show in the status bar, until the given time.
    message: Option<(String, f64)>,
}

impl EditorState {
    /// Opens or closes the advanced drawer.
    pub fn toggle_advanced(&mut self) {
        self.advanced = !self.advanced;
    }

    /// Opens the preset list.
    pub fn open_preset_list(&mut self) {
        self.menu = Menu::Presets;
    }

    /// Uses `library` for user presets instead of the per-user folder (tests, screenshots).
    pub fn set_library(&mut self, library: Library) {
        self.user_presets = library.list();
        self.library = Some(library);
        self.library_checked = true;
    }

    fn library(&mut self) -> Option<&Library> {
        if !self.library_checked {
            self.library_checked = true;
            self.library = Library::user();
            self.rescan();
        }
        self.library.as_ref()
    }

    fn rescan(&mut self) {
        self.user_presets = self.library.as_ref().map(Library::list).unwrap_or_default();
    }

    fn all_presets(&mut self) -> Vec<Preset> {
        let _ = self.library();
        let mut all = presets::factory();
        all.extend(self.user_presets.iter().cloned());
        all
    }

    fn find(&mut self, r: &PresetRef) -> Option<Preset> {
        self.all_presets()
            .into_iter()
            .find(|p| p.factory == r.factory && p.name == r.name)
    }

    fn error(&mut self, text: String, now: f64) {
        self.message = Some((text, now + 4.0));
    }
}

const HELP_PREV: &str = "Previous preset.";
const HELP_NEXT: &str = "Next preset.";
const HELP_LIST: &str = "Choose a preset. An asterisk means the settings were changed since it \
    was loaded.";
const HELP_SAVE: &str = "Save the settings to the current user preset (factory presets: save as \
    a new user preset).";
const HELP_MORE: &str = "Save as, rename or delete a user preset, or open the preset folder.";
const HELP_GEAR: &str = "Settings: editor size.";
const HELP_SCALE: &str = "Editor size, on top of the system's display scale.";
const HELP_ADVANCED: &str = "Expert settings: phase-exact mode, precision, swap sides, source, \
    phase rotation and phase match.";
const HELP_SCOPE: &str = "The low end of the output: a vertical line is mono, a circle is the \
    full effect.";
const HELP_CORRELATION: &str = "How alike the two channels are: +1 is mono, 0 is fully wide; \
    red below zero means the mono sum is losing level.";
const HELP_METERS: &str = "Output level of the left and right channels and of the mono sum (M).";
const HELP_LATENCY: &str = "Latency of phase-exact mode; the host compensates it.";
const HELP_LISTENING: &str = "A listening aid is on: this is not the normal output. It returns \
    to Stereo when the project is loaded.";
const HELP_PHASE_MATCH_LABEL: &str = "Phase match is on: this track is not widened, only \
    phase-matched to widened tracks.";
const HELP_PHASE_MATCH: &str = "For other tracks such as a kick: no widening, only matches the \
    phase of widened tracks in zero-latency mode.";
const HELP_ENGINE_LATENCY: &str = "Exact phase for mixing and rendering, at the cost of the \
    latency shown; off means zero latency for recording and playing live.";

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
        // Pick up presets saved by other instances while this editor was closed.
        self.state.rescan();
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

type RectFn<'a> = dyn Fn(f32, f32, f32, f32) -> Rect + 'a;
type AtFn<'a> = dyn Fn(f32, f32) -> Pos2 + 'a;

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
    let status = state.status;
    let fs = status.map_or(48_000.0, |s| s.sample_rate);
    let settings = params.settings();
    let scope_fc = match settings.focus.effective().high_hz {
        Some(h) => h.min(scope::LOWPASS_HZ),
        None => scope::LOWPASS_HZ,
    };
    state.scope.update(feed, fs, scope_fc);
    state.meters.update(feed.take_peaks(), now, dt);
    let correlation = feed.correlation();
    let updating = status.is_some_and(|s| s.updating);
    state.updating_since = if updating {
        state.updating_since.or(Some(now))
    } else {
        None
    };
    if let Some((_, t)) = state.touched
        && !updating
        && now - t > 0.25
    {
        state.touched = None;
    }
    if state.message.as_ref().is_some_and(|m| now > m.1) {
        state.message = None;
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

    let show_updating =
        env.updating.is_some() || state.updating_since.is_some_and(|t| now - t >= 0.1);
    top_bar(
        ui,
        &mut env,
        state,
        params,
        status,
        show_updating,
        &rect,
        &at,
    );

    // Sections: displays.
    let monitor = params.monitor.value();
    stereo_image(ui, &mut env, state, correlation, dt, &rect, &at);
    widgets::panel(ui, rect(B.0, SECTION_TOP, B.1, SECTION_BOTTOM));
    widgets::header(ui, at(B.0 + 12.0, 66.0), "Width across frequency", TEXT_DIM);
    state
        .plot
        .draw(ui, &mut env, params, rect(360.0, 100.0, 736.0, 240.0), fs);
    let out = rect(C.0, SECTION_TOP, C.1, SECTION_BOTTOM);
    widgets::panel(ui, out);
    widgets::header(ui, at(C.0 + 12.0, 66.0), "Output", TEXT_DIM);
    let meter_rect = rect(C.0 + 6.0, 80.0, C.1 - 8.0, 292.0);
    state.meters.draw(ui, meter_rect);
    let r = ui.interact(meter_rect, ui.scope_id().with("meters"), Sense::hover());
    env.hover_help(&r, HELP_METERS);
    if matches!(monitor, MonitorChoice::Mono | MonitorChoice::Side) {
        ui.painter()
            .rect_stroke(out, 8.0, Stroke::new(1.5, ACCENT), StrokeKind::Inside);
    }
    for (x0, x1) in [A, B, C] {
        let p = ui.painter();
        p.hline(
            at(x0 + 12.0, 0.0).x..=at(x1 - 12.0, 0.0).x,
            p.round_to_pixel_center(at(0.0, DIVIDER).y),
            Stroke::new(1.0, theme::GRID),
        );
    }

    // Controls row, or the advanced drawer in its place.
    if state.advanced {
        advanced(ui, &mut env, params, status, fs, &rect, &at);
    } else {
        controls(ui, &mut env, params, &rect, &at);
    }

    status_bar(ui, &mut env, state, params, &rect, &at);

    // Overlays.
    match state.menu {
        Menu::Presets => preset_list(ui, &mut env, state, params, &rect),
        Menu::Actions => actions_menu(ui, state, params, &rect),
        Menu::Settings => settings_menu(ui, &mut env, state, params, &rect),
        Menu::None => {}
    }
    if state.dialog.is_some() {
        dialog(ui, &mut env, state, params, &rect);
    }

    if let Some(id) = env.touched {
        state.touched = Some((id, now));
    }
    // Repaint: smoothly while there is signal or an animation, otherwise a few times a second
    // (to pick up parameter changes from the host and status changes).
    let busy = state.scope.active()
        || state.meters.active()
        || state.touched.is_some()
        || state.updating_since.is_some();
    ui.ctx().request_repaint_after(if busy {
        std::time::Duration::from_millis(16)
    } else {
        std::time::Duration::from_millis(200)
    });
    env.drawn
}

#[allow(clippy::too_many_arguments)]
fn top_bar(
    ui: &mut Ui,
    env: &mut Env<'_>,
    state: &mut EditorState,
    params: &OrthogonParams,
    status: Option<Status>,
    show_updating: bool,
    rect: &RectFn<'_>,
    at: &AtFn<'_>,
) {
    widgets::hline(
        ui,
        rect(0.0, 0.0, WIDTH, 0.0).x_range(),
        at(0.0, TOP - 0.5).y,
    );
    // Product mark: a right angle with its square.
    let p = ui.painter();
    let o = at(20.0, 33.0);
    let stroke = Stroke::new(2.25, ACCENT);
    p.line_segment([o, o + vec2(0.0, -18.0)], stroke);
    p.line_segment([o, o + vec2(18.0, 0.0)], stroke);
    p.rect_stroke(
        Rect::from_min_size(o + vec2(0.0, -7.0), vec2(7.0, 7.0)),
        0.0,
        Stroke::new(1.25, TEXT_DIM),
        StrokeKind::Middle,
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

    // Preset browser.
    let current = params.preset_ref();
    let found = state.find(&current);
    let modified = found
        .as_ref()
        .is_none_or(|p| !p.values.matches(&Musical::capture(params)));
    let chevron = |dir: i8| move |ui: &Ui, c: Pos2, col| widgets::chevron(ui, c, dir, col);
    let prev = rect(296.0, 12.0, 320.0, 36.0);
    if widgets::icon_button(ui, env, "prev", prev, true, HELP_PREV, chevron(-1)) {
        step_preset(env, state, params, -1);
    }
    let next = rect(324.0, 12.0, 348.0, 36.0);
    if widgets::icon_button(ui, env, "next", next, true, HELP_NEXT, chevron(1)) {
        step_preset(env, state, params, 1);
    }
    let name_box = rect(354.0, 12.0, 590.0, 36.0);
    let response = ui.interact(name_box, ui.scope_id().with("preset-name"), Sense::click());
    env.hover_help(&response, HELP_LIST);
    if response.clicked() {
        state.menu = if state.menu == Menu::Presets {
            Menu::None
        } else {
            Menu::Presets
        };
    }
    let p = ui.painter();
    let open = state.menu == Menu::Presets;
    p.rect_filled(name_box, 5.0, theme::TRACK);
    p.rect_stroke(
        name_box,
        5.0,
        Stroke::new(
            1.0,
            if open || response.hovered() {
                TEXT_DIM
            } else {
                theme::LINE
            },
        ),
        StrokeKind::Inside,
    );
    let name = format!("{}{}", current.name, if modified { " *" } else { "" });
    let clip = Rect::from_min_max(
        name_box.min + vec2(10.0, 0.0),
        name_box.max - vec2(24.0, 0.0),
    );
    p.with_clip_rect(clip).text(
        pos2(clip.left(), name_box.center().y),
        Align2::LEFT_CENTER,
        name,
        theme::font_medium(12.0),
        TEXT,
    );
    widgets::chevron(
        ui,
        pos2(name_box.right() - 13.0, name_box.center().y),
        0,
        TEXT_DIM,
    );
    if widgets::button(
        ui,
        env,
        rect(596.0, 12.0, 646.0, 36.0),
        "Save",
        false,
        HELP_SAVE,
    ) {
        save_preset(state, params, now(ui));
    }
    let more = rect(652.0, 12.0, 680.0, 36.0);
    if widgets::icon_button(ui, env, "more", more, true, HELP_MORE, |ui, c, col| {
        for dx in [-5.0, 0.0, 5.0] {
            ui.painter().circle_filled(c + vec2(dx, 0.0), 1.4, col);
        }
    }) {
        state.menu = if state.menu == Menu::Actions {
            Menu::None
        } else {
            Menu::Actions
        };
    }

    // Monitoring label.
    let label = match params.monitor.value() {
        MonitorChoice::Mono => Some(("Monitoring: Mono", ACCENT, HELP_LISTENING)),
        MonitorChoice::Side => Some(("Monitoring: Side", ACCENT, HELP_LISTENING)),
        MonitorChoice::Reference => Some(("Phase match", COOL, HELP_PHASE_MATCH_LABEL)),
        MonitorChoice::Stereo => None,
    };
    if let Some((text, color, help)) = label {
        let galley =
            ui.painter()
                .layout_no_wrap(text.to_string(), theme::font_semibold(10.5), color);
        let pill = Rect::from_min_size(at(694.0, 14.0), vec2(galley.size().x + 20.0, 20.0));
        let r = ui.interact(pill, ui.scope_id().with("monitor-pill"), Sense::hover());
        env.hover_help(&r, help);
        let p = ui.painter();
        p.rect_filled(pill, 10.0, theme::fade(color, 0.16));
        p.rect_stroke(pill, 10.0, Stroke::new(1.0, color), StrokeKind::Inside);
        p.galley(pill.center() - galley.size() / 2.0, galley, color);
    }

    // Latency (phase-exact mode) or "Updating…".
    let right = at(904.0, 24.0);
    if show_updating {
        let a = 0.55 + 0.35 * (env.time * 7.5).sin() as f32;
        ui.painter().text(
            right,
            Align2::RIGHT_CENTER,
            "Updating\u{2026}",
            theme::font_medium(11.0),
            theme::fade(ACCENT, a),
        );
    } else if let Some(s) = status
        && s.readouts.latency_samples > 0
    {
        let galley = ui.painter().layout_no_wrap(
            format!("{:.1} ms", s.readouts.latency_ms),
            theme::font_medium(11.5),
            TEXT_DIM,
        );
        let r = Rect::from_min_size(
            right - vec2(galley.size().x, galley.size().y / 2.0),
            galley.size(),
        );
        let resp = ui.interact(r, ui.scope_id().with("latency"), Sense::hover());
        env.hover_help(&resp, HELP_LATENCY);
        ui.painter().galley(r.min, galley, TEXT_DIM);
    }
    let gear = rect(912.0, 12.0, 940.0, 36.0);
    if widgets::icon_button(ui, env, "gear", gear, true, HELP_GEAR, |ui, c, col| {
        widgets::gear(ui, c, 7.0, col)
    }) {
        state.menu = if state.menu == Menu::Settings {
            Menu::None
        } else {
            Menu::Settings
        };
    }
}

fn now(ui: &Ui) -> f64 {
    ui.input(|i| i.time)
}

fn load_preset(env: &mut Env<'_>, params: &OrthogonParams, preset: &Preset) {
    preset.values.apply(params, &env.setter);
    params.set_preset_ref(PresetRef {
        factory: preset.factory,
        name: preset.name.clone(),
    });
}

fn step_preset(env: &mut Env<'_>, state: &mut EditorState, params: &OrthogonParams, dir: i32) {
    let all = state.all_presets();
    if all.is_empty() {
        return;
    }
    let current = params.preset_ref();
    let i = all
        .iter()
        .position(|p| p.factory == current.factory && p.name == current.name)
        .map_or(0, |i| {
            (i as i32 + dir).rem_euclid(all.len() as i32) as usize
        });
    load_preset(env, params, &all[i]);
    state.menu = Menu::None;
}

fn save_preset(state: &mut EditorState, params: &OrthogonParams, now: f64) {
    let current = params.preset_ref();
    if current.factory {
        open_dialog(state, DialogKind::SaveAs, String::new());
        return;
    }
    let Some(lib) = state.library().cloned() else {
        state.error("No preset folder is available.".into(), now);
        return;
    };
    match lib.save(&current.name, &Musical::capture(params)) {
        Ok(()) => state.rescan(),
        Err(e) => state.error(e, now),
    }
}

fn open_dialog(state: &mut EditorState, kind: DialogKind, text: String) {
    state.menu = Menu::None;
    state.dialog = Some(Dialog {
        kind,
        text,
        error: None,
        focused: false,
    });
}

#[allow(clippy::too_many_arguments)]
fn stereo_image(
    ui: &mut Ui,
    env: &mut Env<'_>,
    state: &mut EditorState,
    correlation: Option<f32>,
    dt: f32,
    rect: &RectFn<'_>,
    at: &AtFn<'_>,
) {
    widgets::panel(ui, rect(A.0, SECTION_TOP, A.1, SECTION_BOTTOM));
    widgets::header(ui, at(A.0 + 12.0, 66.0), "Stereo image", TEXT_DIM);
    let center = at(160.0, 172.0);
    state.scope.draw(ui, center, 70.0, dt);
    let r = ui.interact(
        Rect::from_center_size(center, vec2(150.0, 150.0)),
        ui.scope_id().with("scope"),
        Sense::hover(),
    );
    env.hover_help(&r, HELP_SCOPE);
    let bar = rect(76.0, 262.0, 244.0, 270.0);
    meters::correlation_bar(ui, bar, correlation);
    widgets::caption(ui, at(160.0, 278.0), "Correlation", TEXT_FAINT);
    let r = ui.interact(
        bar.expand2(vec2(24.0, 8.0)),
        ui.scope_id().with("corr"),
        Sense::hover(),
    );
    env.hover_help(&r, HELP_CORRELATION);
}

fn controls(
    ui: &mut Ui,
    env: &mut Env<'_>,
    params: &OrthogonParams,
    rect: &RectFn<'_>,
    at: &AtFn<'_>,
) {
    // Stereo image: width and mono/stereo priority.
    widgets::knob(
        ui,
        env,
        &params.width,
        "width",
        at(74.0, 360.0),
        KnobStyle::HERO,
        "Width",
        description("width"),
        &[],
        true,
    );
    let p = ui.painter();
    p.text(
        at(142.0, 334.0),
        Align2::LEFT_CENTER,
        "Mono priority",
        theme::font(10.5),
        COOL,
    );
    p.text(
        at(292.0, 334.0),
        Align2::RIGHT_CENTER,
        "Stereo priority",
        theme::font(10.5),
        ACCENT,
    );
    widgets::hslider(
        ui,
        env,
        &params.level_law,
        "level_law",
        at(150.0, 360.0),
        at(284.0, 360.0),
        0.5,
        [COOL, ACCENT],
        &[0.5],
        true,
        description("level_law"),
    );
    ui.painter().text(
        at(217.0, 388.0),
        Align2::CENTER_CENTER,
        level_law_text(params.level_law.value()),
        theme::font_medium(12.5),
        TEXT,
    );

    // Focus band.
    let focus_on = params.focus.value();
    widgets::power(
        ui,
        env,
        &params.focus,
        "focus",
        at(B.0 + 22.0, 322.0),
        10.0,
        description("focus"),
        true,
    );
    widgets::header(
        ui,
        at(B.0 + 38.0, 316.0),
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
        at(424.0, 374.0),
        KnobStyle::NORMAL,
        "Low edge",
        description("focus_low"),
        &[],
        focus_on && low_on,
    );
    widgets::power(
        ui,
        env,
        &params.focus_low_on,
        "focus_low_on",
        at(452.0, 344.0),
        7.5,
        description("focus_low_on"),
        focus_on,
    );
    widgets::knob(
        ui,
        env,
        &params.focus_high,
        "focus_high",
        at(528.0, 374.0),
        KnobStyle::NORMAL,
        "High edge",
        description("focus_high"),
        &[],
        focus_on && high_on,
    );
    widgets::power(
        ui,
        env,
        &params.focus_high_on,
        "focus_high_on",
        at(556.0, 344.0),
        7.5,
        description("focus_high_on"),
        focus_on,
    );
    widgets::segmented(
        ui,
        env,
        &params.focus_slope,
        "focus_slope",
        rect(604.0, 362.0, 704.0, 388.0),
        &["12", "24"],
        false,
        SegStyle::Caps,
        true,
        description("focus_slope"),
    );
    widgets::caption(
        ui,
        at(654.0, 398.0),
        "Slope dB/oct",
        if focus_on { TEXT_DIM } else { TEXT_FAINT },
    );

    // Output and monitor.
    widgets::knob(
        ui,
        env,
        &params.output_gain,
        "output_gain",
        at(C.0 + 48.0, 370.0),
        KnobStyle::NORMAL.color(TEXT_DIM).origin(24.0 / 36.0),
        "Output",
        description("output_gain"),
        &[24.0 / 36.0],
        true,
    );
    let phase_match = params.monitor.value() == MonitorChoice::Reference;
    widgets::header(ui, at(860.0, 310.0), "Monitor", TEXT_DIM);
    widgets::segmented(
        ui,
        env,
        &params.monitor,
        "monitor",
        rect(858.0, 328.0, 940.0, 424.0),
        &["Stereo", "Mono", "Side"],
        true,
        SegStyle::Caps,
        !phase_match,
        description("monitor"),
    );
}

#[allow(clippy::too_many_arguments)]
fn advanced(
    ui: &mut Ui,
    env: &mut Env<'_>,
    params: &OrthogonParams,
    status: Option<Status>,
    fs: f64,
    rect: &RectFn<'_>,
    at: &AtFn<'_>,
) {
    let drawer = rect(A.0, DIVIDER, C.1, SECTION_BOTTOM);
    let p = ui.painter();
    p.rect_filled(drawer, 8.0, theme::PANEL);
    p.rect_stroke(
        drawer,
        8.0,
        Stroke::new(1.0, theme::fade(ACCENT, 0.35)),
        StrokeKind::Inside,
    );
    for x in [312.0, 752.0] {
        widgets::vline(
            ui,
            at(x, 0.0).x,
            at(0.0, DIVIDER + 10.0).y..=at(0.0, SECTION_BOTTOM - 10.0).y,
        );
    }
    let text = |ui: &Ui, x: f32, y: f32, s: &str, color| {
        ui.painter()
            .text(at(x, y), Align2::LEFT_CENTER, s, theme::font(11.0), color);
    };

    // Engine.
    widgets::header(ui, at(24.0, 310.0), "Engine", TEXT_DIM);
    let exact = widgets::enum_switch(
        ui,
        env,
        &params.engine,
        "engine",
        at(36.0, 340.0),
        10.0,
        EngineChoice::LinearPhase,
        EngineChoice::ZeroLatency,
        HELP_ENGINE_LATENCY,
    );
    text(ui, 54.0, 334.0, "Phase-exact mode", TEXT);
    let s = params.settings();
    let fir_ms = match status {
        Some(st) if exact && st.readouts.latency_samples > 0 => st.readouts.latency_ms,
        _ => {
            let d = orthogon_dsp::design::HilbertDesign::new(fs, s.fir_edge_hz, s.fir_tolerance).d;
            1000.0 * (d + orthogon_dsp::params::DEFAULT_BLOCK_SIZE) as f64 / fs
        }
    };
    ui.painter().text(
        at(54.0, 349.0),
        Align2::LEFT_CENTER,
        format!("adds {fir_ms:.1} ms latency"),
        theme::font(10.0),
        TEXT_DIM,
    );
    let (edge, edge_id) = if exact {
        (&params.fir_edge, "fir_edge")
    } else {
        (&params.iir_edge, "iir_edge")
    };
    widgets::knob(
        ui,
        env,
        edge,
        edge_id,
        at(72.0, 386.0),
        KnobStyle::SMALL.color(COOL),
        "Accurate down to",
        description(edge_id),
        &[],
        true,
    );
    ui.painter().text(
        at(136.0, 372.0),
        Align2::LEFT_CENTER,
        "PRECISION",
        theme::font(9.5),
        TEXT_DIM,
    );
    if exact {
        widgets::segmented::<ToleranceChoice>(
            ui,
            env,
            &params.fir_tolerance,
            "fir_tolerance",
            rect(132.0, 384.0, 302.0, 408.0),
            &["Low", "Normal", "High", "Highest"],
            false,
            SegStyle::Plain,
            true,
            description("fir_tolerance"),
        );
    } else {
        let auto = widgets::power(
            ui,
            env,
            &params.iir_auto_order,
            "iir_auto_order",
            at(146.0, 396.0),
            9.0,
            description("iir_auto_order"),
            true,
        );
        text(ui, 160.0, 396.0, "Auto", if auto { TEXT } else { TEXT_DIM });
        widgets::hslider(
            ui,
            env,
            &params.iir_order,
            "iir_order",
            at(204.0, 396.0),
            at(296.0, 396.0),
            0.0,
            [COOL, COOL],
            &[],
            !auto,
            description("iir_order"),
        );
        let p = ui.painter();
        p.text(
            at(198.0, 418.0),
            Align2::LEFT_CENTER,
            "Lighter",
            theme::font(9.5),
            TEXT_FAINT,
        );
        p.text(
            at(302.0, 418.0),
            Align2::RIGHT_CENTER,
            "More precise",
            theme::font(9.5),
            TEXT_FAINT,
        );
    }

    // Stereo.
    widgets::header(ui, at(328.0, 310.0), "Stereo", TEXT_DIM);
    widgets::enum_switch(
        ui,
        env,
        &params.orientation,
        "orientation",
        at(340.0, 340.0),
        10.0,
        OrientationChoice::RightLeads,
        OrientationChoice::LeftLeads,
        description("orientation"),
    );
    text(ui, 358.0, 340.0, "Swap sides", TEXT);
    widgets::power(
        ui,
        env,
        &params.keep_side,
        "keep_side",
        at(340.0, 376.0),
        10.0,
        description("keep_side"),
        true,
    );
    text(ui, 358.0, 376.0, "Keep original stereo", TEXT);
    widgets::segmented(
        ui,
        env,
        &params.source,
        "source",
        rect(476.0, 328.0, 656.0, 352.0),
        &["Both", "Left", "Right"],
        false,
        SegStyle::Caps,
        true,
        description("source"),
    );
    widgets::caption(ui, at(566.0, 358.0), "Source", TEXT_DIM);
    widgets::knob(
        ui,
        env,
        &params.mono_phase,
        "mono_phase",
        at(696.0, 352.0),
        KnobStyle::SMALL.origin(0.5),
        "Phase rotation",
        description("mono_phase"),
        &[0.25, 0.5, 0.75],
        true,
    );

    // Companion tracks.
    widgets::header(ui, at(764.0, 310.0), "Companion tracks", TEXT_DIM);
    widgets::enum_switch(
        ui,
        env,
        &params.monitor,
        "monitor",
        at(776.0, 340.0),
        10.0,
        MonitorChoice::Reference,
        MonitorChoice::Stereo,
        HELP_PHASE_MATCH,
    );
    text(ui, 794.0, 340.0, "Phase match", TEXT);
    let galley = ui.painter().layout(
        HELP_PHASE_MATCH.to_string(),
        theme::font(10.0),
        TEXT_DIM,
        172.0,
    );
    ui.painter().galley(at(764.0, 360.0), galley, TEXT_DIM);
}

fn status_bar(
    ui: &mut Ui,
    env: &mut Env<'_>,
    state: &mut EditorState,
    params: &OrthogonParams,
    rect: &RectFn<'_>,
    at: &AtFn<'_>,
) {
    let bar = rect(0.0, STATUS_TOP, WIDTH, HEIGHT);
    ui.painter().rect_filled(bar, 0.0, theme::PANEL);
    widgets::hline(ui, bar.x_range(), bar.top() + 0.5);
    if widgets::button(
        ui,
        env,
        rect(712.0, 456.0, 822.0, 476.0),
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
        rect(830.0, 456.0, 948.0, 476.0),
        "Bypass",
        bypass,
        description("bypass"),
    ) {
        env.set(&params.bypass, "bypass", !bypass);
    }
    // Hover help, or an error message; empty otherwise.
    let (text, color) = match (env.help, &state.message) {
        (Some(h), _) => (h.to_string(), TEXT_DIM),
        (None, Some((m, _))) => (m.clone(), theme::RED),
        (None, None) => return,
    };
    let clip = rect(12.0, STATUS_TOP, 704.0, HEIGHT);
    let galley = ui
        .painter()
        .layout(text, theme::font(10.5), color, clip.width());
    let y = at(0.0, 466.0).y - galley.size().y / 2.0;
    ui.painter()
        .with_clip_rect(clip)
        .galley(pos2(clip.left(), y), galley, color);
}

/// Closes the open menu when the pointer clicks outside `menu` and `trigger`.
fn close_on_outside_click(ui: &Ui, state: &mut EditorState, menu: Rect, trigger: Rect) {
    if ui.input(|i| i.pointer.any_click())
        && !ui
            .input(|i| i.pointer.interact_pos())
            .is_some_and(|p| menu.contains(p) || trigger.contains(p))
    {
        state.menu = Menu::None;
    }
}

/// One clickable row of a pop-up menu. Returns whether it was clicked.
fn menu_row(
    ui: &mut Ui,
    key: (&str, usize),
    row: Rect,
    label: &str,
    selected: bool,
    enabled: bool,
) -> bool {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(row, widgets::area_id(key.0).with(key.1), sense);
    let p = ui.painter();
    if enabled && response.hovered() {
        p.rect_filled(row, 4.0, theme::RAISED_HOVER);
    }
    let color = match (enabled, selected) {
        (false, _) => TEXT_FAINT,
        (true, true) => ACCENT,
        (true, false) => TEXT,
    };
    p.with_clip_rect(row.shrink(2.0)).text(
        pos2(row.left() + 10.0, row.center().y),
        Align2::LEFT_CENTER,
        label,
        theme::font_medium(11.0),
        color,
    );
    enabled && response.clicked()
}

fn menu_frame(ui: &Ui, rect: Rect) {
    let p = ui.painter();
    p.rect_filled(rect, 6.0, theme::RAISED);
    p.rect_stroke(rect, 6.0, Stroke::new(1.0, theme::LINE), StrokeKind::Inside);
}

fn preset_list(
    ui: &mut Ui,
    env: &mut Env<'_>,
    state: &mut EditorState,
    params: &OrthogonParams,
    rect: &RectFn<'_>,
) {
    let all = state.all_presets();
    let current = params.preset_ref();
    let row_h = 22.0;
    let user = all.iter().filter(|p| !p.factory).count();
    let factory_count = all.len() - user;
    let content = 2.0 * 22.0 + (factory_count + user.max(1)) as f32 * row_h + 8.0;
    let height = content.min(HEIGHT - 50.0);
    let frame = rect(354.0, 40.0, 590.0, 40.0 + height);
    let mut chosen = None;
    egui::Area::new(widgets::area_id("preset-list"))
        .order(egui::Order::Foreground)
        .fixed_pos(frame.min)
        .show(ui.ctx(), |ui| {
            menu_frame(ui, frame);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(frame.shrink(4.0)));
            let row_w = frame.width() - 8.0;
            egui::ScrollArea::vertical()
                .max_height(height - 8.0)
                .show(&mut child, |ui| {
                    let section = |ui: &mut Ui, title: &str| {
                        let (r, _) = ui.allocate_exact_size(vec2(row_w, 22.0), Sense::hover());
                        ui.painter().text(
                            pos2(r.left() + 10.0, r.center().y + 2.0),
                            Align2::LEFT_CENTER,
                            title,
                            theme::font_semibold(9.0),
                            TEXT_FAINT,
                        );
                    };
                    section(ui, "FACTORY");
                    for (i, p) in all.iter().enumerate() {
                        if i == factory_count {
                            section(ui, "USER");
                        }
                        let (r, _) = ui.allocate_exact_size(vec2(row_w, row_h), Sense::hover());
                        let selected = p.factory == current.factory && p.name == current.name;
                        if menu_row(ui, ("preset", i), r, &p.name, selected, true) {
                            chosen = Some(i);
                        }
                    }
                    if user == 0 {
                        section(ui, "USER");
                        let (r, _) = ui.allocate_exact_size(vec2(row_w, row_h), Sense::hover());
                        ui.painter().text(
                            pos2(r.left() + 10.0, r.center().y),
                            Align2::LEFT_CENTER,
                            "No user presets yet",
                            theme::font(11.0),
                            TEXT_FAINT,
                        );
                    }
                });
        });
    if let Some(i) = chosen {
        load_preset(env, params, &all[i]);
        state.menu = Menu::None;
        return;
    }
    close_on_outside_click(ui, state, frame, rect(354.0, 12.0, 590.0, 36.0));
}

fn actions_menu(ui: &mut Ui, state: &mut EditorState, params: &OrthogonParams, rect: &RectFn<'_>) {
    let current = params.preset_ref();
    let user = !current.factory && state.library().is_some_and(|l| l.exists(&current.name));
    let folder = state.library().is_some();
    let items = [
        ("Save as\u{2026}", true),
        ("Rename\u{2026}", user),
        ("Delete\u{2026}", user),
        ("Show preset folder", folder),
    ];
    let frame = rect(652.0, 40.0, 832.0, 40.0 + 8.0 + 24.0 * items.len() as f32);
    let mut clicked = None;
    egui::Area::new(widgets::area_id("actions"))
        .order(egui::Order::Foreground)
        .fixed_pos(frame.min)
        .show(ui.ctx(), |ui| {
            menu_frame(ui, frame);
            for (i, (label, enabled)) in items.iter().enumerate() {
                let r = Rect::from_min_size(
                    frame.min + vec2(4.0, 4.0 + 24.0 * i as f32),
                    vec2(frame.width() - 8.0, 24.0),
                );
                if menu_row(ui, ("action", i), r, label, false, *enabled) {
                    clicked = Some(i);
                }
            }
        });
    let t = now(ui);
    match clicked {
        Some(0) => {
            let suggestion = if current.factory {
                String::new()
            } else {
                current.name.clone()
            };
            open_dialog(state, DialogKind::SaveAs, suggestion);
        }
        Some(1) => open_dialog(state, DialogKind::Rename, current.name.clone()),
        Some(2) => open_dialog(state, DialogKind::Delete, current.name.clone()),
        Some(_) => {
            state.menu = Menu::None;
            if let Some(lib) = state.library().cloned() {
                let opened = std::fs::create_dir_all(lib.dir()).and_then(|_| {
                    std::process::Command::new("explorer")
                        .arg(lib.dir())
                        .spawn()
                        .map(|_| ())
                });
                if let Err(e) = opened {
                    state.error(format!("Could not open the preset folder ({e})."), t);
                }
            }
        }
        None => close_on_outside_click(ui, state, frame, rect(652.0, 12.0, 680.0, 36.0)),
    }
}

fn settings_menu(
    ui: &mut Ui,
    env: &mut Env<'_>,
    state: &mut EditorState,
    params: &OrthogonParams,
    rect: &RectFn<'_>,
) {
    let current = params.ui_scale();
    let frame = rect(808.0, 40.0, 940.0, 40.0 + 30.0 + 24.0 * SCALES.len() as f32);
    let mut chosen = None;
    egui::Area::new(widgets::area_id("settings"))
        .order(egui::Order::Foreground)
        .fixed_pos(frame.min)
        .show(ui.ctx(), |ui| {
            menu_frame(ui, frame);
            ui.painter().text(
                frame.min + vec2(14.0, 15.0),
                Align2::LEFT_CENTER,
                "EDITOR SIZE",
                theme::font_semibold(9.0),
                TEXT_FAINT,
            );
            for (i, &scale) in SCALES.iter().enumerate() {
                let r = Rect::from_min_size(
                    frame.min + vec2(4.0, 26.0 + 24.0 * i as f32),
                    vec2(frame.width() - 8.0, 24.0),
                );
                if menu_row(
                    ui,
                    ("scale", i),
                    r,
                    &format!("{scale} %"),
                    scale == current,
                    true,
                ) {
                    chosen = Some(scale);
                }
                if ui.rect_contains_pointer(r) {
                    env.help = Some(HELP_SCALE);
                }
            }
        });
    if let Some(scale) = chosen {
        params.ui_scale.store(scale, Ordering::Relaxed);
        ui.ctx().set_zoom_factor(scale as f32 / 100.0);
        state.menu = Menu::None;
        return;
    }
    close_on_outside_click(ui, state, frame, rect(912.0, 12.0, 940.0, 36.0));
}

fn dialog(
    ui: &mut Ui,
    env: &mut Env<'_>,
    state: &mut EditorState,
    params: &OrthogonParams,
    rect: &RectFn<'_>,
) {
    let Some(mut d) = state.dialog.take() else {
        return;
    };
    let t = now(ui);
    let screen = rect(0.0, 0.0, WIDTH, HEIGHT);
    let panel = Rect::from_center_size(screen.center(), vec2(340.0, 150.0));
    let (title, confirm) = match d.kind {
        DialogKind::SaveAs => ("Save preset as", "Save"),
        DialogKind::Rename => ("Rename preset", "Rename"),
        DialogKind::Delete => ("Delete preset", "Delete"),
    };
    let mut result: Option<bool> = None;
    egui::Area::new(widgets::area_id("dialog"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .show(ui.ctx(), |ui| {
            // Modal: the dimmed background takes every click.
            let _ = ui.interact(screen, widgets::area_id("dialog-bg"), Sense::click());
            let p = ui.painter();
            p.rect_filled(screen, 0.0, theme::fade(egui::Color32::BLACK, 0.55));
            p.rect_filled(panel, 8.0, theme::RAISED);
            p.rect_stroke(
                panel,
                8.0,
                Stroke::new(1.0, theme::LINE),
                StrokeKind::Inside,
            );
            widgets::header(ui, panel.min + vec2(18.0, 16.0), title, TEXT_DIM);
            if d.kind == DialogKind::Delete {
                let galley = ui.painter().layout(
                    format!(
                        "Delete the preset \u{201c}{}\u{201d}? This cannot be undone.",
                        d.text
                    ),
                    theme::font(11.5),
                    TEXT,
                    panel.width() - 36.0,
                );
                ui.painter()
                    .galley(panel.min + vec2(18.0, 44.0), galley, TEXT);
            } else {
                let field = Rect::from_min_size(panel.min + vec2(18.0, 44.0), vec2(304.0, 28.0));
                ui.visuals_mut().extreme_bg_color = theme::TRACK;
                ui.visuals_mut().selection.bg_fill = theme::fade(ACCENT, 0.35);
                ui.visuals_mut().selection.stroke = Stroke::new(1.0, ACCENT);
                ui.visuals_mut().text_cursor.stroke = Stroke::new(1.5, ACCENT);
                let edit = egui::TextEdit::singleline(&mut d.text)
                    .font(theme::font(12.5))
                    .text_color(TEXT)
                    .hint_text("Preset name")
                    .desired_width(field.width() - 12.0)
                    .margin(vec2(6.0, 5.0));
                let response = ui.put(field, edit);
                if !d.focused {
                    response.request_focus();
                    d.focused = true;
                }
                if let Some(e) = &d.error {
                    ui.painter().text(
                        panel.min + vec2(18.0, 88.0),
                        Align2::LEFT_CENTER,
                        e,
                        theme::font(10.5),
                        theme::RED,
                    );
                }
            }
            let cancel = Rect::from_min_size(panel.min + vec2(142.0, 110.0), vec2(84.0, 24.0));
            let ok = Rect::from_min_size(panel.min + vec2(234.0, 110.0), vec2(88.0, 24.0));
            if widgets::button(ui, env, cancel, "Cancel", false, "") {
                result = Some(false);
            }
            if widgets::button(ui, env, ok, confirm, true, "") {
                result = Some(true);
            }
        });
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        result = Some(false);
    }
    if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        result = Some(true);
    }
    match result {
        Some(false) => {}
        Some(true) => {
            let Some(lib) = state.library().cloned() else {
                state.error("No preset folder is available.".into(), t);
                return;
            };
            let current = params.preset_ref();
            let outcome = match d.kind {
                DialogKind::SaveAs => presets::validate_name(&d.text).and_then(|name| {
                    if lib.exists(&name) {
                        Err(format!(
                            "\u{201c}{name}\u{201d} already exists; choose another name."
                        ))
                    } else {
                        lib.save(&name, &Musical::capture(params)).map(|()| name)
                    }
                }),
                DialogKind::Rename => presets::validate_name(&d.text)
                    .and_then(|name| lib.rename(&current.name, &name).map(|()| name)),
                DialogKind::Delete => lib.delete(&d.text).map(|()| d.text.clone()),
            };
            match outcome {
                Ok(name) => {
                    if d.kind != DialogKind::Delete {
                        params.set_preset_ref(PresetRef {
                            factory: false,
                            name,
                        });
                    }
                    state.rescan();
                }
                Err(e) if d.kind == DialogKind::Delete => state.error(e, t),
                Err(e) => {
                    d.error = Some(e);
                    state.dialog = Some(d);
                }
            }
        }
        None => state.dialog = Some(d),
    }
}
