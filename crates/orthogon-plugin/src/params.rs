//! Host-visible parameters (design document, table "Parameters").
//!
//! The string IDs (`#[id = "…"]`) and the enum variant IDs are what hosts store in projects and
//! automation; the VST3 and CLAP parameter numbers are hashes of them. They are frozen by the
//! test `tests/frozen_ids.rs` and must never change once released: add new parameters with new
//! IDs, and use the state migration (`state.rs`) to map old values.

use crate::state;
use nice_plug::prelude::*;
use orthogon_dsp::design::{FirTolerance, FocusSlope, FocusSpec};
use orthogon_dsp::iir::{IIR_ORDER_MAX, IIR_ORDER_MIN};
use orthogon_dsp::params as dsp;
use orthogon_dsp::{
    AutoParams, DesignSpec, Engine, FirDesignSpec, IirOrder, IirSpec, Monitor, Orientation, Source,
};
use std::sync::atomic::{AtomicU32, Ordering};

/// Engine choice.
#[derive(Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineChoice {
    #[id = "linear-phase"]
    #[name = "Linear phase"]
    LinearPhase,
    #[id = "zero-latency"]
    #[name = "Zero latency"]
    ZeroLatency,
}

/// Orientation choice.
#[derive(Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrientationChoice {
    #[id = "left-leads"]
    #[name = "L leads"]
    LeftLeads,
    #[id = "right-leads"]
    #[name = "R leads"]
    RightLeads,
}

/// FIR tolerance choice.
#[derive(Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToleranceChoice {
    #[id = "1db"]
    #[name = "1 dB"]
    Db1,
    #[id = "0.5db"]
    #[name = "0.5 dB"]
    Db0p5,
    #[id = "0.1db"]
    #[name = "0.1 dB"]
    Db0p1,
    #[id = "0.01db"]
    #[name = "0.01 dB"]
    Db0p01,
}

/// Focus slope choice.
#[derive(Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlopeChoice {
    #[id = "12db"]
    #[name = "12 dB/oct"]
    Db12,
    #[id = "24db"]
    #[name = "24 dB/oct"]
    Db24,
}

/// Source choice.
#[derive(Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceChoice {
    #[id = "mid"]
    #[name = "Mid"]
    Mid,
    #[id = "left"]
    #[name = "Left"]
    Left,
    #[id = "right"]
    #[name = "Right"]
    Right,
}

/// Monitor choice.
#[derive(Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum MonitorChoice {
    #[id = "stereo"]
    #[name = "Stereo"]
    Stereo,
    #[id = "mono"]
    #[name = "Mono"]
    Mono,
    #[id = "side"]
    #[name = "Side"]
    Side,
    #[id = "reference"]
    #[name = "Reference"]
    Reference,
}

/// All parameters. Automatable parameters are smoothed by the DSP core (20 ms linear ramps),
/// not by the framework; structural ones are not automatable and trigger a kernel redesign.
#[derive(Params, Debug)]
pub struct OrthogonParams {
    /// Saved-state format version (see `state.rs`).
    #[persist = "state_version"]
    pub state_version: AtomicU32,
    /// Editor size in percent of the 960 × 600 point canvas (75–250), saved with the project.
    #[persist = "ui_scale"]
    pub ui_scale: AtomicU32,

    #[id = "width"]
    pub width: FloatParam,
    #[id = "level_law"]
    pub level_law: FloatParam,
    #[id = "mono_phase"]
    pub mono_phase: FloatParam,
    #[id = "orientation"]
    pub orientation: EnumParam<OrientationChoice>,
    #[id = "keep_side"]
    pub keep_side: BoolParam,
    #[id = "output_gain"]
    pub output_gain: FloatParam,

    #[id = "fir_edge"]
    pub fir_edge: FloatParam,
    #[id = "fir_tolerance"]
    pub fir_tolerance: EnumParam<ToleranceChoice>,
    #[id = "focus"]
    pub focus: BoolParam,
    #[id = "focus_low_on"]
    pub focus_low_on: BoolParam,
    #[id = "focus_low"]
    pub focus_low: FloatParam,
    #[id = "focus_high_on"]
    pub focus_high_on: BoolParam,
    #[id = "focus_high"]
    pub focus_high: FloatParam,
    #[id = "focus_slope"]
    pub focus_slope: EnumParam<SlopeChoice>,
    #[id = "source"]
    pub source: EnumParam<SourceChoice>,
    #[id = "monitor"]
    pub monitor: EnumParam<MonitorChoice>,

    #[id = "bypass"]
    pub bypass: BoolParam,

    #[id = "engine"]
    pub engine: EnumParam<EngineChoice>,
    #[id = "iir_edge"]
    pub iir_edge: FloatParam,
    #[id = "iir_auto_order"]
    pub iir_auto_order: BoolParam,
    #[id = "iir_order"]
    pub iir_order: IntParam,
}

/// Default editor size in percent.
pub const UI_SCALE_DEFAULT: u32 = 100;
/// Smallest editor size in percent.
pub const UI_SCALE_MIN: u32 = 75;
/// Largest editor size in percent.
pub const UI_SCALE_MAX: u32 = 250;

fn hz(name: &str, default: f32, min: f32, max: f32) -> FloatParam {
    FloatParam::new(
        name,
        default,
        FloatRange::Skewed {
            min,
            max,
            factor: FloatRange::skew_factor(-1.0),
        },
    )
    .with_unit(" Hz")
    .with_step_size(0.1)
    .with_value_to_string(formatters::v2s_f32_rounded(1))
    .non_automatable()
}

impl Default for OrthogonParams {
    fn default() -> Self {
        Self {
            state_version: AtomicU32::new(state::STATE_VERSION),
            ui_scale: AtomicU32::new(UI_SCALE_DEFAULT),
            width: FloatParam::new(
                "Width",
                100.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 100.0,
                },
            )
            .with_unit(" %")
            .with_step_size(0.1)
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            level_law: FloatParam::new(
                "Level law",
                dsp::LEVEL_LAW_DEFAULT as f32,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_step_size(0.01)
            .with_value_to_string(formatters::v2s_f32_rounded(2)),
            mono_phase: FloatParam::new(
                "Mono phase",
                0.0,
                FloatRange::Linear {
                    min: -180.0,
                    max: 180.0,
                },
            )
            .with_unit("°")
            .with_step_size(0.1)
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            orientation: EnumParam::new("Orientation", OrientationChoice::LeftLeads),
            keep_side: BoolParam::new("Keep input side", true),
            output_gain: FloatParam::new(
                "Output gain",
                0.0,
                FloatRange::Linear {
                    min: -24.0,
                    max: 12.0,
                },
            )
            .with_unit(" dB")
            .with_step_size(0.1)
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            fir_edge: hz(
                "Accuracy edge (linear phase)",
                dsp::ACCURACY_EDGE_FIR_DEFAULT_HZ as f32,
                dsp::ACCURACY_EDGE_MIN_HZ as f32,
                dsp::ACCURACY_EDGE_MAX_HZ as f32,
            ),
            fir_tolerance: EnumParam::new("FIR tolerance", ToleranceChoice::Db0p1)
                .non_automatable(),
            focus: BoolParam::new("Focus", false).non_automatable(),
            focus_low_on: BoolParam::new("Focus low edge on", true).non_automatable(),
            focus_low: hz("Focus low edge", 30.0, 15.0, 200.0),
            focus_high_on: BoolParam::new("Focus high edge on", true).non_automatable(),
            focus_high: hz("Focus high edge", 250.0, 60.0, 2000.0),
            focus_slope: EnumParam::new("Focus slope", SlopeChoice::Db24).non_automatable(),
            source: EnumParam::new("Source", SourceChoice::Mid).non_automatable(),
            monitor: EnumParam::new("Monitor", MonitorChoice::Stereo).non_automatable(),
            bypass: BoolParam::new("Bypass", false)
                .with_value_to_string(formatters::v2s_bool_bypass())
                .with_string_to_value(formatters::s2v_bool_bypass())
                .make_bypass(),
            engine: EnumParam::new("Engine", EngineChoice::LinearPhase).non_automatable(),
            iir_edge: hz(
                "Accuracy edge (zero latency)",
                dsp::ACCURACY_EDGE_IIR_DEFAULT_HZ as f32,
                dsp::ACCURACY_EDGE_MIN_HZ as f32,
                dsp::ACCURACY_EDGE_MAX_HZ as f32,
            ),
            iir_auto_order: BoolParam::new("IIR order auto", true).non_automatable(),
            iir_order: IntParam::new(
                "IIR order",
                12,
                IntRange::Linear {
                    min: IIR_ORDER_MIN as i32,
                    max: IIR_ORDER_MAX as i32,
                },
            )
            .non_automatable(),
        }
    }
}

/// A plain snapshot of every parameter, in DSP units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// Automatable parameters.
    pub auto: AutoParams,
    /// Source.
    pub source: Source,
    /// Monitor mode.
    pub monitor: Monitor,
    /// Host or user bypass (latency-compensated, see `engine.rs`).
    pub bypass: bool,
    /// Accuracy edge of the linear-phase engine in Hz.
    pub fir_edge_hz: f64,
    /// FIR tolerance.
    pub fir_tolerance: FirTolerance,
    /// Focus band (`FocusSpec::OFF` when off).
    pub focus: FocusSpec,
    /// Engine.
    pub engine: Engine,
    /// Accuracy edge of the zero-latency engine in Hz.
    pub iir_edge_hz: f64,
    /// Order of the zero-latency engine's quadrature pair.
    pub iir_order: IirOrder,
}

impl Default for Settings {
    fn default() -> Self {
        OrthogonParams::default().settings()
    }
}

impl Settings {
    /// Design for these settings (the selected engine's).
    pub fn design_spec(&self, sample_rate: f64) -> DesignSpec {
        match self.engine {
            Engine::LinearPhase => DesignSpec::Fir(FirDesignSpec {
                sample_rate,
                accuracy_edge_hz: self.fir_edge_hz,
                tolerance: self.fir_tolerance,
                focus: self.focus,
                block_size: dsp::DEFAULT_BLOCK_SIZE,
            }),
            Engine::ZeroLatency => DesignSpec::Iir(IirSpec {
                sample_rate,
                accuracy_edge_hz: self.iir_edge_hz,
                order: self.iir_order,
                focus: self.focus,
            }),
        }
    }
}

impl OrthogonParams {
    /// Current values as DSP settings. Real-time safe (atomic loads only).
    pub fn settings(&self) -> Settings {
        let focus = if self.focus.value() {
            FocusSpec {
                low_hz: self
                    .focus_low_on
                    .value()
                    .then(|| f64::from(self.focus_low.value())),
                high_hz: self
                    .focus_high_on
                    .value()
                    .then(|| f64::from(self.focus_high.value())),
                slope: match self.focus_slope.value() {
                    SlopeChoice::Db12 => FocusSlope::Db12,
                    SlopeChoice::Db24 => FocusSlope::Db24,
                },
            }
        } else {
            FocusSpec::OFF
        };
        Settings {
            auto: AutoParams {
                width: f64::from(self.width.value()) / 100.0,
                level_law: f64::from(self.level_law.value()),
                mono_phase_deg: f64::from(self.mono_phase.value()),
                orientation: match self.orientation.value() {
                    OrientationChoice::LeftLeads => Orientation::LeftLeads,
                    OrientationChoice::RightLeads => Orientation::RightLeads,
                },
                keep_input_side: self.keep_side.value(),
                output_gain_db: f64::from(self.output_gain.value()),
            },
            source: match self.source.value() {
                SourceChoice::Mid => Source::Mid,
                SourceChoice::Left => Source::Left,
                SourceChoice::Right => Source::Right,
            },
            monitor: match self.monitor.value() {
                MonitorChoice::Stereo => Monitor::Stereo,
                MonitorChoice::Mono => Monitor::Mono,
                MonitorChoice::Side => Monitor::Side,
                MonitorChoice::Reference => Monitor::Reference,
            },
            bypass: self.bypass.value(),
            fir_edge_hz: f64::from(self.fir_edge.value()),
            fir_tolerance: match self.fir_tolerance.value() {
                ToleranceChoice::Db1 => FirTolerance::Db1,
                ToleranceChoice::Db0p5 => FirTolerance::Db0p5,
                ToleranceChoice::Db0p1 => FirTolerance::Db0p1,
                ToleranceChoice::Db0p01 => FirTolerance::Db0p01,
            },
            focus,
            engine: match self.engine.value() {
                EngineChoice::LinearPhase => Engine::LinearPhase,
                EngineChoice::ZeroLatency => Engine::ZeroLatency,
            },
            iir_edge_hz: f64::from(self.iir_edge.value()),
            iir_order: if self.iir_auto_order.value() {
                IirOrder::Auto
            } else {
                IirOrder::Fixed(self.iir_order.value() as usize)
            },
        }
    }

    /// Editor size in percent, clamped to 75–250.
    pub fn ui_scale(&self) -> u32 {
        self.ui_scale
            .load(Ordering::Relaxed)
            .clamp(UI_SCALE_MIN, UI_SCALE_MAX)
    }

    /// Saved-state format version currently held (see `state.rs`).
    pub fn state_version(&self) -> u32 {
        self.state_version.load(Ordering::Relaxed)
    }
}
