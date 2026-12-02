//! Host-visible parameters (design document, table "Parameters").
//!
//! The string IDs (`#[id = "…"]`) are what hosts store in projects and automation; the VST3
//! parameter numbers are hashes of them. They describe the final parameter set and are frozen
//! from the first release on (`tests/frozen_ids.rs`): add new parameters with new IDs, and use
//! the saved-state versioning (`state.rs`) to map old values.
//!
//! Naming rule (decision D45): every parameter has a user-friendly display name (what the host
//! lists for automation) and a one-sentence plain-language description ([`description`]), used
//! by the editor's hover help. Display names and descriptions may change; IDs may not.

use crate::state;
use nice_plug::prelude::*;
use orthogon_dsp::params as dsp;
use orthogon_dsp::{AutoParams, FirDesignSpec, Monitor, Orientation};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, RwLock};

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
    #[id = "level_anchor"]
    pub level_anchor: FloatParam,
    #[id = "phase_rotation"]
    pub phase_rotation: FloatParam,
    #[id = "swap_sides"]
    pub swap_sides: BoolParam,
    #[id = "keep_stereo"]
    pub keep_stereo: BoolParam,
    #[id = "output_gain"]
    pub output_gain: FloatParam,
    #[id = "low_reach"]
    pub low_reach: FloatParam,
    #[id = "bypass"]
    pub bypass: BoolParam,
}

/// Default editor size in percent.
pub const UI_SCALE_DEFAULT: u32 = 100;
/// Smallest editor size in percent.
pub const UI_SCALE_MIN: u32 = 75;
/// Largest editor size in percent.
pub const UI_SCALE_MAX: u32 = 250;

/// One-sentence plain-language description of every parameter, by ID (naming rule, D45).
pub const DESCRIPTIONS: [(&str, &str); 8] = [
    (
        "width",
        "How wide the low end is spread, from mono (0 %) to the full effect (100 %); the mono \
         sum never cancels.",
    ),
    (
        "level_anchor",
        "Choose which playback keeps its original level as the width increases: mono (club and \
         phone playback) or stereo (headphones). In the middle, both share the difference.",
    ),
    (
        "phase_rotation",
        "Turns the phase of both channels together, to line the low end up with other tracks; \
         it does not change the width.",
    ),
    (
        "swap_sides",
        "Mirrors the stereo image: the other channel leads.",
    ),
    (
        "keep_stereo",
        "For stereo input: keeps the track's own stereo content and adds the widening on top.",
    ),
    ("output_gain", "Output level."),
    (
        "low_reach",
        "How far down the widening fully reaches. Lower values widen deeper bass accurately but \
         add latency; the host compensates it automatically.",
    ),
    (
        "bypass",
        "Fades the effect out; the bypassed sound stays in time with the rest of the mix.",
    ),
];

/// The description of the parameter `id` (empty if unknown).
pub fn description(id: &str) -> &'static str {
    DESCRIPTIONS.iter().find(|d| d.0 == id).map_or("", |d| d.1)
}

/// Plain-language text for a Level anchor position (the level law λ): "Centre" in the middle,
/// "Mono" / "Stereo" at the ends, otherwise how far it leans ("Mono 40 %").
pub fn level_anchor_text(v: f32) -> String {
    let lean = ((v - 0.5).abs() * 200.0).round();
    if lean < 1.0 {
        "Centre".into()
    } else if lean >= 100.0 {
        if v < 0.5 { "Mono" } else { "Stereo" }.into()
    } else {
        format!("{} {lean:.0} %", if v < 0.5 { "Mono" } else { "Stereo" })
    }
}

/// Inverse of [`level_anchor_text`]; also accepts "Center" and a plain number in 0–1.
pub fn level_anchor_from_text(s: &str) -> Option<f32> {
    let s = s.trim();
    let lower = s.to_ascii_lowercase();
    match lower.as_str() {
        "centre" | "center" => return Some(0.5),
        "mono" => return Some(0.0),
        "stereo" => return Some(1.0),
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
pub fn hz_text(v: f32) -> String {
    if v < 9.95 {
        format!("{v:.1}")
    } else {
        format!("{v:.0}")
    }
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
            level_anchor: FloatParam::new(
                "Level anchor",
                dsp::LEVEL_LAW_DEFAULT as f32,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_step_size(0.005)
            .with_value_to_string(Arc::new(level_anchor_text))
            .with_string_to_value(Arc::new(level_anchor_from_text)),
            phase_rotation: FloatParam::new(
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
            swap_sides: BoolParam::new("Swap sides", false),
            keep_stereo: BoolParam::new("Keep original stereo", true),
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
            low_reach: FloatParam::new(
                "Low reach",
                dsp::LOW_REACH_DEFAULT_HZ as f32,
                FloatRange::Skewed {
                    min: dsp::LOW_REACH_MIN_HZ as f32,
                    max: dsp::LOW_REACH_MAX_HZ as f32,
                    factor: FloatRange::skew_factor(-1.0),
                },
            )
            .with_unit(" Hz")
            .with_step_size(0.1)
            .with_value_to_string(Arc::new(hz_text))
            .non_automatable(),
            bypass: BoolParam::new("Bypass", false)
                .with_value_to_string(formatters::v2s_bool_bypass())
                .with_string_to_value(formatters::s2v_bool_bypass())
                .make_bypass(),
        }
    }
}

/// A plain snapshot of every parameter, in DSP units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// Automatable parameters.
    pub auto: AutoParams,
    /// Monitor mode: not a parameter, set by the plug-in from the editor's Mono audition
    /// (decision D50); always Stereo in [`OrthogonParams::settings`].
    pub monitor: Monitor,
    /// Host or user bypass (latency-compensated, see `engine.rs`).
    pub bypass: bool,
    /// Low reach (the accuracy edge) in Hz.
    pub low_reach_hz: f64,
}

impl Default for Settings {
    fn default() -> Self {
        OrthogonParams::default().settings()
    }
}

impl Settings {
    /// Kernel set for these settings (the tolerance is fixed, D51).
    pub fn design_spec(&self, sample_rate: f64) -> FirDesignSpec {
        dsp::design_spec(sample_rate, self.low_reach_hz)
    }
}

impl OrthogonParams {
    /// Current values as DSP settings. Real-time safe (atomic loads only).
    pub fn settings(&self) -> Settings {
        Settings {
            auto: AutoParams {
                width: f64::from(self.width.value()) / 100.0,
                level_law: f64::from(self.level_anchor.value()),
                mono_phase_deg: f64::from(self.phase_rotation.value()),
                orientation: if self.swap_sides.value() {
                    Orientation::RightLeads
                } else {
                    Orientation::LeftLeads
                },
                keep_input_side: self.keep_stereo.value(),
                output_gain_db: f64::from(self.output_gain.value()),
            },
            monitor: Monitor::Stereo,
            bypass: self.bypass.value(),
            low_reach_hz: f64::from(self.low_reach.value()),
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
