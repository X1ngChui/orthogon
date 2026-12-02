//! Parameter types and ranges (design document, chapter "Processor specification").

/// Lowest allowed accuracy edge `fe` in Hz.
pub const ACCURACY_EDGE_MIN_HZ: f64 = 5.0;
/// Highest allowed accuracy edge `fe` in Hz.
pub const ACCURACY_EDGE_MAX_HZ: f64 = 60.0;
/// Default accuracy edge of the linear-phase engine in Hz.
pub const ACCURACY_EDGE_FIR_DEFAULT_HZ: f64 = 20.0;
/// Default accuracy edge of the zero-latency engine in Hz.
pub const ACCURACY_EDGE_IIR_DEFAULT_HZ: f64 = 10.0;
/// Smoothing time of automatable parameters, and length of every crossfade, in seconds.
pub const SMOOTHING_SECONDS: f64 = 0.020;
/// Default convolution block length `B`.
pub const DEFAULT_BLOCK_SIZE: usize = 256;
/// Default level law `λ = ½` ("Balanced", decision D28).
pub const LEVEL_LAW_DEFAULT: f64 = 0.5;

/// Engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Engine {
    /// Linear phase (FIR): exact quadrature and mono, latency `D + B` (default).
    #[default]
    LinearPhase,
    /// Zero latency (IIR): quadrature error `≤ ε`, dispersive mono.
    ZeroLatency,
}

/// Signal widened by the processor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Source {
    /// `(L_in + R_in) / 2` (default).
    #[default]
    Mid,
    /// `L_in`.
    Left,
    /// `R_in`.
    Right,
}

/// Monitor (output) mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Monitor {
    /// `(L, R) = (M + S, M − S)` (default).
    #[default]
    Stereo,
    /// `(M, M)`: audition the mono fold-down.
    Mono,
    /// `(S, −S)`: audition what is added.
    Side,
    /// `(P_ref L_in, P_ref R_in)`: each input channel through the reference path, no widening
    /// and no rotation, for phase-matching companion tracks.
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
    /// Level law `λ ∈ [0, 1]`: 0 keeps the mono fold-down level ("Club / Mono first"), 1 keeps
    /// the stereo power ("Headphones / Streaming first"), ½ splits the difference ("Balanced",
    /// the default, decision D28).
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
