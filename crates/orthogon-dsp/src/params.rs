//! Parameter types and ranges (design document, chapter "Processor specification").

use crate::design::FirTolerance;
use crate::fir::FirDesignSpec;

/// Smoothing time of automatable parameters, and length of every crossfade, in seconds.
pub const SMOOTHING_SECONDS: f64 = 0.020;
/// Default convolution block length `B`.
pub const DEFAULT_BLOCK_SIZE: usize = 256;
/// Default level law `λ = ½` (Level anchor at the centre, decision D28).
pub const LEVEL_LAW_DEFAULT: f64 = 0.5;

/// Lowest Low reach (the accuracy edge `fe`) in Hz.
pub const LOW_REACH_MIN_HZ: f64 = 5.0;
/// Highest Low reach in Hz.
pub const LOW_REACH_MAX_HZ: f64 = 60.0;
/// Default Low reach in Hz.
pub const LOW_REACH_DEFAULT_HZ: f64 = 20.0;
/// Hilbert amplitude tolerance, fixed (decision D51): of the four calibrated tolerances it
/// gives the most low-end accuracy for its latency (`orthogon-tools compare-tolerances`).
pub const TOLERANCE: FirTolerance = FirTolerance::Db0p1;

/// Kernel set specification for Low reach `low_reach_hz` at `sample_rate`, with the fixed
/// tolerance and the default block length.
pub fn design_spec(sample_rate: f64, low_reach_hz: f64) -> FirDesignSpec {
    FirDesignSpec {
        sample_rate,
        accuracy_edge_hz: low_reach_hz.clamp(LOW_REACH_MIN_HZ, LOW_REACH_MAX_HZ),
        tolerance: TOLERANCE,
        block_size: DEFAULT_BLOCK_SIZE,
    }
}

/// Monitor (output) mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Monitor {
    /// `(L, R) = (M + S, M − S)` (default).
    #[default]
    Stereo,
    /// `(M, M)`: audition the mono fold-down.
    Mono,
    /// `(L_in, R_in)` delayed by the latency: the input through the reference path, without
    /// widening or rotation. Used by the bypass (not a user setting).
    Reference,
}

/// Which channel leads in phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Orientation {
    /// Left leads (`σ = −1`, default).
    #[default]
    LeftLeads,
    /// Right leads (`σ = +1`).
    RightLeads,
}

impl Orientation {
    /// Orientation sign `σ`.
    pub fn sigma(self) -> f64 {
        match self {
            Self::LeftLeads => -1.0,
            Self::RightLeads => 1.0,
        }
    }
}

/// Automatable parameters (smoothed per sample over [`SMOOTHING_SECONDS`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutoParams {
    /// Width `w ∈ [0, 1]`; the width angle is `θ = (π/2)·w`.
    pub width: f64,
    /// Level law `λ ∈ [0, 1]` (the editor's "Level anchor", D49): 0 keeps the mono fold-down
    /// level, 1 keeps the stereo power, ½ splits the difference (the default, D28).
    pub level_law: f64,
    /// Common rotation `φ0` in degrees, `[−180, 180]`.
    pub mono_phase_deg: f64,
    /// Orientation `σ`.
    pub orientation: Orientation,
    /// Keep input side `κ`.
    pub keep_input_side: bool,
    /// Output gain in dB, `[−24, 12]`.
    pub output_gain_db: f64,
}

impl Default for AutoParams {
    fn default() -> Self {
        Self {
            width: 1.0,
            level_law: LEVEL_LAW_DEFAULT,
            mono_phase_deg: 0.0,
            orientation: Orientation::LeftLeads,
            keep_input_side: true,
            output_gain_db: 0.0,
        }
    }
}

impl AutoParams {
    /// Clamps every field to its range.
    pub fn clamped(self) -> Self {
        Self {
            width: self.width.clamp(0.0, 1.0),
            level_law: self.level_law.clamp(0.0, 1.0),
            mono_phase_deg: self.mono_phase_deg.clamp(-180.0, 180.0),
            output_gain_db: self.output_gain_db.clamp(-24.0, 12.0),
            ..self
        }
    }
}
