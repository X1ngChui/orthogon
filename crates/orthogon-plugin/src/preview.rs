//! Runs the editor and the engine without a host: the preview app
//! (`cargo run -p orthogon-plugin --example preview`), the screenshot tool and the editor
//! tests use it.
//!
//! * [`PreviewContext`] stands in for the host: parameter changes from the editor are applied
//!   to the parameter objects directly;
//! * [`Signal`] is a mono test bass line;
//! * [`Host`] runs the real [`Engine`] on it and feeds the editor's [`Tap`], offline or in real
//!   time;
//! * [`Headless`] draws editor frames without a window.

use crate::editor::{self, EditorState};
use crate::engine::Engine;
use crate::params::OrthogonParams;
use crate::telemetry::{Feed, Tap};
use crate::transport::TransportInfo;
use nice_plug::context::PluginApi;
use nice_plug::context::gui::{GuiContext, GuiContextInner};
use nice_plug::prelude::{ParamPtr, ParamSetter, PluginState};
use std::f64::consts::TAU;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Host stand-in: applies parameter changes to the parameter objects.
#[derive(Debug, Default)]
pub struct PreviewContext;

impl GuiContextInner for PreviewContext {
    fn plugin_api(&self) -> PluginApi {
        PluginApi::Standalone
    }

    unsafe fn raw_begin_set_parameter(&self, _param: ParamPtr) {}

    unsafe fn raw_set_parameter_normalized(&self, param: ParamPtr, normalized: f32) {
        // Safety: `param` points into the parameter object the editor was created with, which
        // outlives the editor.
        unsafe {
            param._internal_set_normalized_value(normalized);
        }
    }

    unsafe fn raw_end_set_parameter(&self, _param: ParamPtr) {}

    fn get_state(&self) -> PluginState {
        serde_json::from_str(r#"{"version":"","params":{},"fields":{}}"#).expect("empty state")
    }

    fn set_state(&self, _state: PluginState) {}

    fn request_restart(&self) {}
}

/// A [`GuiContext`] backed by [`PreviewContext`].
pub fn gui_context() -> GuiContext {
    GuiContext::new(Arc::new(PreviewContext))
}

/// A mono test bass line: eight half-second notes between 41 and 65 Hz, a sine with a little
/// second harmonic, about −6 dBFS peak.
#[derive(Debug)]
pub struct Signal {
    sample_rate: f64,
    n: u64,
    phase: f64,
}

const NOTES_HZ: [f64; 8] = [55.0, 55.0, 65.41, 49.0, 43.65, 43.65, 49.0, 41.2];
const NOTE_SECONDS: f64 = 0.5;

impl Signal {
    /// A new signal at `sample_rate`.
    pub fn new(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            n: 0,
            phase: 0.0,
        }
    }

    /// Fills both channels with the next samples (left = right).
    pub fn fill(&mut self, left: &mut [f32], right: &mut [f32]) {
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let t = self.n as f64 / self.sample_rate;
            let note = (t / NOTE_SECONDS) as usize % NOTES_HZ.len();
            let u = t % NOTE_SECONDS;
            let env = (u / 0.01).min(1.0)
                * (1.0 - 0.4 * (u / 0.4).min(1.0))
                * ((NOTE_SECONDS - u) / 0.05).min(1.0);
            self.phase = (self.phase + TAU * NOTES_HZ[note] / self.sample_rate) % TAU;
            let x = 0.4 * env * (self.phase.sin() + 0.25 * (2.0 * self.phase).sin());
            *l = x as f32;
            *r = x as f32;
            self.n += 1;
        }
    }
}

/// Runs the engine on the test signal and feeds the editor's tap.
#[derive(Debug)]
pub struct Host {
    params: Arc<OrthogonParams>,
    engine: Engine,
    tap: Tap,
    signal: Signal,
    pos: i64,
    left: Vec<f32>,
    right: Vec<f32>,
}

/// Block size of the preview host.
const BLOCK: usize = 256;

impl Host {
    /// A host at `sample_rate` for the current parameter values.
    pub fn new(params: Arc<OrthogonParams>, tap: Tap, sample_rate: f64) -> Self {
        let engine = Engine::new(sample_rate, &params.settings());
        Self {
            params,
            engine,
            tap,
            signal: Signal::new(sample_rate),
            pos: 0,
            left: vec![0.0; BLOCK],
            right: vec![0.0; BLOCK],
        }
    }

    /// Processes one block.
    pub fn block(&mut self) {
        self.signal.fill(&mut self.left, &mut self.right);
        let transport = TransportInfo {
            playing: true,
            pos_samples: Some(self.pos),
            loop_range: None,
        };
        let mut settings = self.params.settings();
        settings.monitor = self.tap.audition();
        self.engine
            .process(&mut self.left, &mut self.right, &settings, &transport);
        self.tap
            .feed(&self.left, &self.right, self.engine.sample_rate());
        self.tap.status(self.engine.status());
        self.pos += BLOCK as i64;
    }

    /// Processes `seconds` of audio as fast as possible, waiting for the designer so that
    /// structural changes are applied.
    pub fn run_offline(&mut self, seconds: f64) {
        let blocks = (seconds * self.engine.sample_rate() / BLOCK as f64).ceil() as usize;
        for _ in 0..blocks {
            self.engine.wait_for_designer();
            self.block();
        }
    }

    /// Latency of the engine in samples.
    pub fn latency_samples(&self) -> u32 {
        self.engine.latency()
    }

    /// The monitor mode the audio side applies (the editor's audition).
    pub fn monitor(&self) -> orthogon_dsp::Monitor {
        self.tap.audition()
    }

    /// Runs in real time on a new thread until `stop` is set.
    pub fn spawn_realtime(mut self, stop: Arc<AtomicBool>) -> std::thread::JoinHandle<()> {
        std::thread::Builder::new()
            .name("orthogon-preview-audio".into())
            .spawn(move || {
                let period = Duration::from_secs_f64(BLOCK as f64 / self.engine.sample_rate());
                let mut next = Instant::now();
                while !stop.load(Ordering::Relaxed) {
                    self.block();
                    next += period;
                    let now = Instant::now();
                    if next > now {
                        std::thread::sleep(next - now);
                    } else {
                        next = now;
                    }
                }
            })
            .expect("spawn preview audio thread")
    }
}

/// Draws editor frames without a window.
pub struct Headless {
    ctx: egui::Context,
    state: EditorState,
    params: Arc<OrthogonParams>,
    feed: Feed,
    gui: GuiContext,
    time: f64,
}

impl std::fmt::Debug for Headless {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Headless").finish_non_exhaustive()
    }
}

impl Headless {
    /// A headless editor for `params`, fed by `feed`.
    pub fn new(params: Arc<OrthogonParams>, feed: Feed) -> Self {
        let ctx = egui::Context::default();
        editor::theme::install(&ctx);
        feed.set_open(true);
        Self {
            ctx,
            state: EditorState::default(),
            params,
            feed,
            gui: gui_context(),
            time: 0.0,
        }
    }

    /// Closes the editor, as when the host closes its window.
    pub fn close(&mut self) {
        editor::closed(&mut self.state, &self.feed);
    }

    /// Reopens the editor after [`Headless::close`].
    pub fn reopen(&mut self) {
        self.feed.set_open(true);
    }

    /// The editor state (e.g. to open the advanced drawer).
    pub fn state_mut(&mut self) -> &mut EditorState {
        &mut self.state
    }

    /// Runs one frame `dt` seconds after the previous one at `pixels_per_point`, with the
    /// given input events. Returns egui's output and the IDs of the parameters with a control.
    pub fn frame(
        &mut self,
        pixels_per_point: f32,
        dt: f64,
        events: Vec<egui::Event>,
    ) -> (egui::FullOutput, Vec<&'static str>) {
        self.time += dt;
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(editor::WIDTH, editor::HEIGHT),
            )),
            time: Some(self.time),
            predicted_dt: dt as f32,
            events,
            focused: true,
            ..Default::default()
        };
        input
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .native_pixels_per_point = Some(pixels_per_point);
        let mut drawn = Vec::new();
        let (state, params, feed, gui) = (&mut self.state, &self.params, &mut self.feed, &self.gui);
        let output = self.ctx.run_ui(input, |ui| {
            drawn = editor::draw(ui, state, params, feed, ParamSetter::new(gui_inner(gui)));
        });
        (output, drawn)
    }

    /// Runs one frame like [`Headless::frame`] for its effects only (input, parameter
    /// changes); discards the drawing. Returns the IDs of the parameters with a control.
    pub fn step(&mut self, dt: f64, events: Vec<egui::Event>) -> Vec<&'static str> {
        let (mut out, drawn) = self.frame(1.0, dt, events);
        out.textures_delta.clear();
        drawn
    }

    /// The egui context (for tessellation).
    pub fn context(&self) -> &egui::Context {
        &self.ctx
    }
}

fn gui_inner(gui: &GuiContext) -> &dyn GuiContextInner {
    gui.param_setter().raw_context
}
