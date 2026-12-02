//! # orthogon-plugin
//!
//! The Orthogon VST3 plug-in: a thin nice-plug wrapper around [`engine::Engine`], which holds
//! everything that runs on the audio thread and is tested without a host. Test builds also export
//! a CLAP entry point (feature `clap-test-host`), through which the test suite drives the real
//! wrapper in-process; the shipped plug-in is VST3 only.
//!
//! * [`brand`] – vendor and product identity (one constant, all IDs derived from it);
//! * [`params`] – host parameters with frozen IDs, and their DSP snapshot;
//! * [`engine`] – processor, kernel designer thread, transport resets, bypass;
//! * [`editor`] – the egui editor; [`telemetry`] – display data from the audio thread;
//! * [`preview`] – runs the editor and the engine without a host (preview app, screenshots,
//!   editor tests);
//! * [`designer`] – the worker thread that designs kernel sets;
//! * [`transport`] – when playback changes require clearing the state;
//! * [`state`] – saved-state versioning and migration;
//! * [`presets`] – factory and user presets.

pub mod brand;
pub mod designer;
pub mod editor;
pub mod engine;
pub mod params;
pub mod presets;
pub mod preview;
pub mod state;
pub mod telemetry;
pub mod transport;

use engine::Engine;
use nice_plug::prelude::*;
use params::OrthogonParams;
use state::Migrated;
use std::sync::Arc;
use telemetry::{Feed, Tap};
use transport::TransportInfo;

/// The plug-in instance.
#[derive(Debug)]
pub struct Orthogon {
    params: Arc<OrthogonParams>,
    engine: Option<Engine>,
    reported_latency: u32,
    /// Display data for the editor (audio-thread end).
    tap: Tap,
    /// Editor end of the display data, moved into the editor when it is created.
    feed: Option<Feed>,
}

impl Default for Orthogon {
    fn default() -> Self {
        let (tap, feed) = telemetry::channel();
        Self {
            params: Arc::new(OrthogonParams::default()),
            engine: None,
            reported_latency: 0,
            tap,
            feed: Some(feed),
        }
    }
}

impl Plugin for Orthogon {
    const NAME: &'static str = brand::PRODUCT;
    const VENDOR: &'static str = brand::VENDOR;
    const URL: &'static str = brand::URL;
    const EMAIL: &'static str = brand::EMAIL;
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: NonZeroU32::new(2),
        main_output_channels: NonZeroU32::new(2),
        ..AudioIOLayout::const_default()
    }];

    /// Parameter changes split the host buffer, so automation is applied at the exact sample.
    const SAMPLE_ACCURATE_AUTOMATION: bool = true;

    type SysExMessage = ();
    type BackgroundTask = ();
    type Editor = nice_plug_egui::EguiEditor<editor::OrthogonEditor>;

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        editor::create(self.params.clone(), self.feed.take()?)
    }

    fn filter_state(state: &mut PluginState) {
        match state::migrate(state) {
            Migrated::Current => {}
            Migrated::From(v) => nice_log!(
                "upgraded saved state from version {v} to {}",
                state::STATE_VERSION
            ),
            Migrated::Newer(v) => nice_warn!(
                "saved state has version {v}, newer than {}; loading what is known",
                state::STATE_VERSION
            ),
        }
    }

    fn activate(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        context: &mut impl ActivateContext<Self>,
    ) -> bool {
        // A new engine designs its kernels for the current (possibly just restored) settings
        // synchronously, so processing starts in the right configuration.
        let fs = f64::from(buffer_config.sample_rate);
        let engine = Engine::new(fs, &self.params.settings());
        let latency = engine.latency();
        self.engine = Some(engine);
        context.set_latency_samples(latency);
        self.reported_latency = latency;
        true
    }

    fn reset(&mut self) {
        if let Some(engine) = self.engine.as_mut() {
            engine.reset();
        }
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let Some(engine) = self.engine.as_mut() else {
            return ProcessStatus::Error("process called before activate");
        };
        let t = context.transport();
        let transport = TransportInfo {
            playing: t.playing,
            pos_samples: t.pos_samples(),
            loop_range: t.loop_range_samples(),
        };
        let mut settings = self.params.settings();
        settings.monitor = self.tap.audition();
        let [left, right] = buffer.as_slice() else {
            return ProcessStatus::Error("expected a stereo buffer");
        };
        engine.process(left, right, &settings, &transport);
        self.tap.feed(left, right, engine.sample_rate());
        self.tap.status(engine.status());
        let latency = engine.latency();
        if latency != self.reported_latency {
            context.set_latency_samples(latency);
            self.reported_latency = latency;
        }
        ProcessStatus::Tail(engine.tail())
    }

    fn deactivate(&mut self) {
        // Dropping the engine stops and joins the designer thread (main thread).
        self.engine = None;
    }
}

/// CLAP metadata, for the in-process test host only (feature `clap-test-host`); the shipped
/// plug-in is VST3 only (decision D27).
#[cfg(feature = "clap-test-host")]
impl ClapPlugin for Orthogon {
    const CLAP_ID: &'static str = brand::CLAP_ID;
    const CLAP_DESCRIPTION: Option<&'static str> = Some(brand::DESCRIPTION);
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[ClapFeature::AudioEffect, ClapFeature::Stereo];
}

impl Vst3Plugin for Orthogon {
    const VST3_CLASS_ID: [u8; 16] = brand::VST3_CLASS_ID;
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[
        Vst3SubCategory::Fx,
        Vst3SubCategory::Spatial,
        Vst3SubCategory::Stereo,
    ];
}

nice_export_vst3!(Orthogon);
#[cfg(feature = "clap-test-host")]
nice_export_clap!(Orthogon);
