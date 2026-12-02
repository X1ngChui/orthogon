//! The plug-in's audio engine, independent of the plug-in API: the DSP processor, the kernel
//! designer, transport-driven resets and the bypass. The nice-plug wrapper (`lib.rs`) only maps
//! host calls onto it, so everything here is testable without a host.
//!
//! Host block sizes: the processor cuts host buffers at its own block (`B`) and fade
//! boundaries, so the output does not depend on how the host splits the audio (test-matrix
//! row 12).
//!
//! Bypass is latency-compensated: it crossfades (20 ms) to the reference path, a pure delay by
//! the reported latency, with the output gain ramped to 0 dB. The bypassed signal is the input,
//! time-aligned with the rest of the mix, and the latency never changes.
//!
//! Low reach is structural (decision D51): a new value needs a new kernel set, designed by the
//! worker thread and applied with the processor's crossfade or fade-out/in. While the knob is
//! dragged the value changes on every frame, so a change is only acted on once the value has
//! been unchanged for [`SETTLE_S`]: only the settled value is designed, a finished design that
//! is no longer wanted is discarded, and the latency (reported to the host) changes once.

use crate::designer::Designer;
use crate::params::Settings;
use crate::telemetry::Status;
use crate::transport::{ResetCause, TransportInfo, TransportWatch};
use orthogon_dsp::{FirDesignSpec, FirKernelSet, Monitor, Processor, ProcessorConfig, ReadOuts};

/// How long a structural value must stay unchanged before it is designed, in seconds.
pub const SETTLE_S: f64 = 0.25;

/// See the module documentation.
#[derive(Debug)]
pub struct Engine {
    sample_rate: f64,
    processor: Processor,
    designer: Designer,
    /// Newest kernel set requested (or installed initially).
    wanted: FirDesignSpec,
    /// A changed specification that has not settled yet, and for how many samples it has been
    /// unchanged.
    pending: Option<(FirDesignSpec, usize)>,
    /// Samples a change must stay unchanged before it is requested.
    settle: usize,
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
        let set = Box::new(FirKernelSet::design(&wanted));
        let (auto, monitor) = effective(settings);
        let processor = Processor::new(ProcessorConfig::new(sample_rate), set, auto, monitor);
        Self {
            sample_rate,
            processor,
            designer: Designer::spawn(),
            wanted,
            pending: None,
            settle: (SETTLE_S * sample_rate).round() as usize,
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
            if set.spec == self.wanted {
                self.processor.submit(set);
            } else if let Err(stale) = self.designer.retire(set) {
                drop(stale);
            }
        }
        self.apply(settings, left.len());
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
    /// still being designed or crossfaded. Real-time safe.
    pub fn status(&self) -> Status {
        Status {
            readouts: self.processor.readouts(),
            updating: self.pending.is_some()
                || self.unsent
                || self.processor.is_transitioning()
                || self.processor.active_set().spec != self.wanted,
            sample_rate: self.sample_rate,
        }
    }

    /// The most recent transport-driven reset, if any.
    pub fn last_reset(&self) -> Option<ResetCause> {
        self.last_reset
    }

    /// Blocks until the designer has finished every request made so far; the results are
    /// applied by the next [`Engine::process`] call. For tests and offline use only.
    pub fn wait_for_designer(&self) {
        self.designer.wait_idle();
    }

    /// Number of kernel sets requested from the designer so far (tests).
    pub fn design_requests(&self) -> u64 {
        self.designer.requests()
    }

    /// Applies `settings` to the next `frames` samples.
    fn apply(&mut self, settings: &Settings, frames: usize) {
        let (auto, monitor) = effective(settings);
        self.processor.set_params(auto);
        self.processor.set_monitor(monitor);
        let spec = settings.design_spec(self.sample_rate);
        self.pending = if spec == self.wanted {
            None
        } else {
            match self.pending {
                Some((p, age)) if p == spec => Some((p, age + frames)),
                _ => Some((spec, frames)),
            }
        };
        if let Some((p, age)) = self.pending
            && age >= self.settle
        {
            self.wanted = p;
            self.pending = None;
            self.unsent = true;
        }
        if self.unsent && self.designer.request(self.wanted) {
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
