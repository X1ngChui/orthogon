//! The plug-in's audio engine, independent of the plug-in API: the DSP processor, the kernel
//! designer, transport-driven resets and the bypass. The nice-plug wrapper (`lib.rs`) only maps
//! host calls onto it, so everything here is testable without a host.
//!
//! Host block sizes: the processor cuts host buffers at its own block (`B`) and fade
//! boundaries, so the output does not depend on how the host splits the audio (test-matrix
//! row 12).
//!
//! Bypass is latency-compensated: it crossfades (20 ms) to the reference path with the output
//! gain ramped to 0 dB, so the latency never changes. In the linear-phase engine the reference
//! path is a pure delay by the reported latency (the bypassed signal is the input, time-aligned);
//! in the zero-latency engine it is the engine's all-pass, so a bypassed track stays phase-aligned
//! with companion tracks in reference mode.

use crate::designer::Designer;
use crate::params::Settings;
use crate::telemetry::Status;
use crate::transport::{ResetCause, TransportInfo, TransportWatch};
use orthogon_dsp::{
    DesignSpec, Engine as EngineKind, Monitor, Processor, ProcessorConfig, ReadOuts,
};

/// See the module documentation.
#[derive(Debug)]
pub struct Engine {
    sample_rate: f64,
    processor: Processor,
    designer: Designer,
    /// Newest design requested (or installed initially).
    wanted: DesignSpec,
    /// `wanted` could not be queued yet (queue full).
    unsent: bool,
    transport: TransportWatch,
    last_reset: Option<ResetCause>,
}

impl Engine {
    /// Designs the initial kernel set and starts the designer thread. Allocates: call off the
    /// audio thread (the host's activation).
    pub fn new(sample_rate: f64, settings: &Settings) -> Self {
        let wanted = settings.design_spec(sample_rate);
        let set = wanted.design();
        let (auto, monitor) = effective(settings);
        let processor = Processor::new(
            ProcessorConfig::new(sample_rate),
            set,
            auto,
            settings.source,
            monitor,
        );
        Self {
            sample_rate,
            processor,
            designer: Designer::spawn(),
            wanted,
            unsent: false,
            transport: TransportWatch::default(),
            last_reset: None,
        }
    }

    /// Sample rate in Hz.
    pub fn sample_rate(&self) -> f64 {
        self.sample_rate
    }

    /// Processes one host buffer (any length, including 0 and 1) in place with the given
    /// settings and transport state. Real-time safe.
    pub fn process(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        settings: &Settings,
        transport: &TransportInfo,
    ) {
        if let Some(cause) = self.transport.observe(transport, left.len()) {
            self.processor.reset();
            self.last_reset = Some(cause);
        }
        while let Some(set) = self.designer.poll() {
            self.processor.submit(set);
        }
        self.apply(settings);
        self.processor.process_f32_in_place(left, right);
        while let Some(old) = self.processor.take_retired() {
            if let Err(old) = self.designer.retire(old) {
                // Only if the designer thread has stopped consuming: drop here as a last resort.
                drop(old);
            }
        }
    }

    /// Clears all signal state (the host's reset): delay lines, convolution history, fades and
    /// parameter ramps. Real-time safe.
    pub fn reset(&mut self) {
        self.processor.reset();
    }

    /// Latency in samples to report to the host.
    pub fn latency(&self) -> u32 {
        self.processor.latency_samples() as u32
    }

    /// Tail length in samples to report to the host: after this many samples of silent input
    /// the output is exactly zero (latency included).
    pub fn tail(&self) -> u32 {
        self.processor.tail_samples() as u32
    }

    /// Closed-form read-outs for the display.
    pub fn readouts(&self) -> ReadOuts {
        self.processor.readouts()
    }

    /// What the editor shows: the read-outs, and whether a requested structural change is
    /// still being designed, warmed up or crossfaded. Real-time safe.
    pub fn status(&self) -> Status {
        Status {
            readouts: self.processor.readouts(),
            updating: self.unsent
                || self.processor.is_transitioning()
                || self.processor.active_set().spec() != self.wanted,
            sample_rate: self.sample_rate,
        }
    }

    /// The most recent transport-driven reset, if any.
    pub fn last_reset(&self) -> Option<ResetCause> {
        self.last_reset
    }

    /// Engine currently producing the output.
    pub fn engine(&self) -> EngineKind {
        self.processor.engine()
    }

    /// Blocks until the designer has finished every request made so far; the results are
    /// applied by the next [`Engine::process`] call. For tests and offline use only.
    pub fn wait_for_designer(&self) {
        self.designer.wait_idle();
    }

    fn apply(&mut self, settings: &Settings) {
        let (auto, monitor) = effective(settings);
        self.processor.set_params(auto);
        self.processor.set_source(settings.source);
        self.processor.set_monitor(monitor);
        let spec = settings.design_spec(self.sample_rate);
        if spec != self.wanted {
            self.wanted = spec;
            self.unsent = true;
        }
        if self.unsent && self.designer.request(spec) {
            self.unsent = false;
        }
    }
}

/// Automatable parameters and monitor mode actually applied: bypass selects the reference
/// path at unity gain.
fn effective(settings: &Settings) -> (orthogon_dsp::AutoParams, Monitor) {
    if settings.bypass {
        let mut auto = settings.auto;
        auto.output_gain_db = 0.0;
        (auto, Monitor::Reference)
    } else {
        (settings.auto, settings.monitor)
    }
}
