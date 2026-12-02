//! Host-visible parameters (design document, table "Parameters").
//!
//! The string IDs (`#[id = "…"]`) and the enum variant IDs are what hosts store in projects and
//! automation; the VST3 and CLAP parameter numbers are hashes of them. They are frozen by the
//! test `tests/frozen_ids.rs` and must never change once released: add new parameters with new
//! IDs, and use the state migration (`state.rs`) to map old values.
//!
//! Naming rule (decision D45): every parameter has a user-friendly display name (what the host
//! lists for automation) and a one-sentence plain-language description ([`description`]), used
//! by the editor's hover help. Display names and descriptions may change; IDs may not.

use crate::state;
use nice_plug::prelude::*;
use orthogon_dsp::design::{FirTolerance, FocusSlope, FocusSpec};
use orthogon_dsp::iir::{IIR_ORDER_MAX, IIR_ORDER_MIN};
use orthogon_dsp::params as dsp;
use orthogon_dsp::{
    AutoParams, DesignSpec, Engine, FirDesignSpec, IirOrder, IirSpec, Monitor, Orientation, Source,
};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, RwLock};

/// Engine choice, shown as the switch "Phase-exact mode" (on = linear phase).
#[derive(Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineChoice {
    #[id = "linear-phase"]
    #[name = "On"]
    LinearPhase,
    #[id = "zero-latency"]
    #[name = "Off"]
    ZeroLatency,
}

/// Orientation choice, shown as the switch "Swap sides" (on = right leads).
#[derive(Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrientationChoice {
    #[id = "left-leads"]
    #[name = "Off"]
    LeftLeads,
    #[id = "right-leads"]
    #[name = "On"]
    RightLeads,
}

/// FIR tolerance choice, shown as "Precision" (1, 0.5, 0.1, 0.01 dB).
#[derive(Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToleranceChoice {
    #[id = "1db"]
    #[name = "Low"]
    Db1,
    #[id = "0.5db"]
    #[name = "Normal"]
    Db0p5,
    #[id = "0.1db"]
    #[name = "High"]
    Db0p1,
    #[id = "0.01db"]
    #[name = "Highest"]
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

/// Source choice ("Both" is the mid of the two input channels).
#[derive(Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceChoice {
    #[id = "mid"]
    #[name = "Both"]
    Mid,
    #[id = "left"]
    #[name = "Left"]
    Left,
    #[id = "right"]
    #[name = "Right"]
    Right,
}

/// Monitor choice. Mono and Side are listening aids and are reset to Stereo when a state is
/// loaded; Reference ("Phase match") is a working mode for companion tracks and is kept.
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
    #[name = "Phase match"]
    Reference,
}

/// Which preset the current settings came from (saved with the project, so the preset browser
/// shows it after reloading).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresetRef {
    /// A factory preset (built in) rather than a user preset file.
    pub factory: bool,
    /// Preset name.
    pub name: String,
}

impl Default for PresetRef {
    fn default() -> Self {
        Self {
            factory: true,
            name: crate::presets::DEFAULT_NAME.to_string(),
        }
    }
}

/// All parameters. Automatable parameters are smoothed by the DSP core (20 ms linear ramps),
/// not by the framework; structural ones are not automatable and trigger a kernel redesign.
#[derive(Params, Debug)]
pub struct OrthogonParams {
    /// Saved-state format version (see `state.rs`).
    #[persist = "state_version"]
    pub state_version: AtomicU32,
    /// Editor size in percent of the canvas (75–250), saved with the project.
    #[persist = "ui_scale"]
    pub ui_scale: AtomicU32,
    /// Preset the settings came from, saved with the project.
    #[persist = "preset"]
    pub preset: RwLock<PresetRef>,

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

/// One-sentence plain-language description of every parameter, by ID (naming rule, D45).
pub const DESCRIPTIONS: [(&str, &str); 21] = [
    (
        "width",
        "How wide the low end is spread, from mono (0 %) to the full effect (100 %); the mono \
         sum never cancels.",
    ),
    (
        "level_law",
        "Where the level difference between mono and stereo playback goes: keep the mono level \
         steady, keep the stereo loudness steady, or split it (Balanced).",
    ),
    (
        "mono_phase",
        "Turns the phase of both channels together, to line the low end up with other tracks; \
         it does not change the width.",
    ),
    (
        "orientation",
        "Mirrors the stereo image: the other channel leads.",
    ),
    (
        "keep_side",
        "For stereo input: keeps the track's own stereo content and adds the widening on top.",
    ),
    ("output_gain", "Output level."),
    (
        "fir_edge",
        "In phase-exact mode, the lowest frequency that is widened accurately; lower values add \
         latency.",
    ),
    (
        "fir_tolerance",
        "In phase-exact mode, how precisely the widening is computed; higher precision adds \
         latency.",
    ),
    (
        "focus",
        "Widens only a frequency band; outside it the sound stays centred.",
    ),
    (
        "focus_low_on",
        "Turns the lower edge of the focus band on or off.",
    ),
    ("focus_low", "Below this frequency the sound stays centred."),
    (
        "focus_high_on",
        "Turns the upper edge of the focus band on or off.",
    ),
    (
        "focus_high",
        "Above this frequency the sound stays centred.",
    ),
    (
        "focus_slope",
        "How sharply the widening fades out at the edges of the focus band.",
    ),
    (
        "source",
        "Which input is widened: both channels together, only the left or only the right.",
    ),
    (
        "monitor",
        "Listen to the normal output, the mono sum, or only what the widening adds; Mono and \
         Side return to Stereo when the project is loaded.",
    ),
    (
        "bypass",
        "Fades the effect out; in zero-latency mode the signal stays phase-aligned with the \
         processed sound (the host's own bypass gives the untouched input).",
    ),
    (
        "engine",
        "Exact phase for mixing and rendering, at the cost of latency; off means zero latency \
         for recording and playing live.",
    ),
    (
        "iir_edge",
        "The lowest frequency that is widened accurately; below it the effect fades out.",
    ),
    (
        "iir_auto_order",
        "Chooses the precision automatically for the sample rate.",
    ),
    (
        "iir_order",
        "Manual precision when automatic precision is off; higher precision uses a little more \
         CPU.",
    ),
];

/// The description of the parameter `id` (empty if unknown).
pub fn description(id: &str) -> &'static str {
    DESCRIPTIONS.iter().find(|d| d.0 == id).map_or("", |d| d.1)
}

/// Plain-language text for a level-law position: "Balanced" at the centre, "Mono first" /
/// "Stereo first" at the ends, otherwise how far it leans ("Mono 40 %").
pub fn level_law_text(v: f32) -> String {
    let lean = ((v - 0.5).abs() * 200.0).round();
    if lean < 1.0 {
        "Balanced".into()
    } else if lean >= 100.0 {
        if v < 0.5 {
            "Mono first"
        } else {
            "Stereo first"
        }
        .into()
    } else {
        format!("{} {lean:.0} %", if v < 0.5 { "Mono" } else { "Stereo" })
    }
}

/// Inverse of [`level_law_text`] (also accepts a plain number in 0–1).
pub fn level_law_from_text(s: &str) -> Option<f32> {
    let s = s.trim();
    let lower = s.to_ascii_lowercase();
    match lower.as_str() {
        "balanced" => return Some(0.5),
        "mono first" => return Some(0.0),
        "stereo first" => return Some(1.0),
        _ => {}
    }
    let number = |t: &str| t.trim().trim_end_matches('%').trim().parse::<f32>().ok();
    if let Some(rest) = lower.strip_prefix("mono") {
        return number(rest).map(|p| (0.5 - p / 200.0).clamp(0.0, 1.0));
    }
    if let Some(rest) = lower.strip_prefix("stereo") {
        return number(rest).map(|p| (0.5 + p / 200.0).clamp(0.0, 1.0));
    }
    number(s).map(|v| v.clamp(0.0, 1.0))
}

/// Frequency text: one decimal below 10 Hz, none above.
fn hz_text(v: f32) -> String {
    if v < 9.95 {
        format!("{v:.1}")
    } else {
        format!("{v:.0}")
    }
}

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
    .with_value_to_string(Arc::new(hz_text))
    .non_automatable()
}

impl Default for OrthogonParams {
    fn default() -> Self {
        Self {
            state_version: AtomicU32::new(state::STATE_VERSION),
            ui_scale: AtomicU32::new(UI_SCALE_DEFAULT),
            preset: RwLock::new(PresetRef::default()),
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
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
            level_law: FloatParam::new(
                "Mono/stereo priority",
                dsp::LEVEL_LAW_DEFAULT as f32,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_step_size(0.005)
            .with_value_to_string(Arc::new(level_law_text))
            .with_string_to_value(Arc::new(level_law_from_text)),
            mono_phase: FloatParam::new(
                "Phase rotation",
                0.0,
                FloatRange::Linear {
                    min: -180.0,
                    max: 180.0,
                },
            )
            .with_unit("°")
            .with_step_size(0.1)
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
            orientation: EnumParam::new("Swap sides", OrientationChoice::LeftLeads),
            keep_side: BoolParam::new("Keep original stereo", true),
            output_gain: FloatParam::new(
                "Output",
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
                "Accurate down to (phase-exact)",
                dsp::ACCURACY_EDGE_FIR_DEFAULT_HZ as f32,
                dsp::ACCURACY_EDGE_MIN_HZ as f32,
                dsp::ACCURACY_EDGE_MAX_HZ as f32,
            ),
            fir_tolerance: EnumParam::new("Precision (phase-exact)", ToleranceChoice::Db0p1)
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
            engine: EnumParam::new("Phase-exact mode", EngineChoice::ZeroLatency).non_automatable(),
            iir_edge: hz(
                "Accurate down to",
                dsp::ACCURACY_EDGE_IIR_DEFAULT_HZ as f32,
                dsp::ACCURACY_EDGE_MIN_HZ as f32,
                dsp::ACCURACY_EDGE_MAX_HZ as f32,
            ),
            iir_auto_order: BoolParam::new("Precision auto", true).non_automatable(),
            iir_order: IntParam::new(
                "Precision (zero latency)",
                12,
                IntRange::Linear {
                    min: IIR_ORDER_MIN as i32,
                    max: IIR_ORDER_MAX as i32,
                },
            )
            .with_value_to_string(Arc::new(|n| {
                format!(
                    "{} of {}",
                    n - IIR_ORDER_MIN as i32 + 1,
                    IIR_ORDER_MAX - IIR_ORDER_MIN + 1
                )
            }))
            .with_string_to_value(Arc::new(|s| {
                let k: i32 = s.split_whitespace().next()?.parse().ok()?;
                Some(k + IIR_ORDER_MIN as i32 - 1)
            }))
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

    /// The preset the settings came from.
    pub fn preset_ref(&self) -> PresetRef {
        self.preset.read().map(|p| p.clone()).unwrap_or_default()
    }

    /// Records the preset the settings came from.
    pub fn set_preset_ref(&self, preset: PresetRef) {
        if let Ok(mut p) = self.preset.write() {
            *p = preset;
        }
    }

    /// Saved-state format version currently held (see `state.rs`).
    pub fn state_version(&self) -> u32 {
        self.state_version.load(Ordering::Relaxed)
    }
}
