//! Read-outs for the user interface (design document, section "Read-outs").

use crate::law;
use crate::params::{AutoParams, Engine};
use crate::processor::ActiveSet;

/// Closed-form read-outs for the current parameter targets and design.
///
/// With the focus profile normalised to peak 1, the in-band values below are exact at the
/// focus peak (and wherever the profile is 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReadOuts {
    /// Engine producing the output.
    pub engine: Engine,
    /// Theoretical inter-channel correlation `cos θ`.
    pub theoretical_correlation: f64,
    /// In-band mono gain `λ·20·log10 cos(θ/2)` in dB.
    pub mono_gain_db: f64,
    /// In-band stereo power gain `−(1 − λ)·20·log10 cos(θ/2)` in dB.
    pub stereo_gain_db: f64,
    /// Reported latency in samples.
    pub latency_samples: usize,
    /// Reported latency in milliseconds.
    pub latency_ms: f64,
    /// FIR length `N` (linear phase).
    pub fir_length: Option<usize>,
    /// FIR amplitude tolerance in dB (linear phase).
    pub fir_tolerance_db: Option<f64>,
    /// Order `n` of the quadrature pair (zero latency).
    pub iir_order: Option<usize>,
    /// Quadrature error `ε` in degrees (zero latency).
    pub iir_eps_deg: Option<f64>,
    /// Level-difference bound in dB on `[fe, fs/2 − fe]` (zero latency).
    pub ild_bound_db: Option<f64>,
    /// Frequency of the focus peak in Hz, when the profile has an interior peak.
    pub focus_peak_hz: Option<f64>,
}

impl ReadOuts {
    /// Computes the read-outs.
    pub fn compute(p: &AutoParams, set: ActiveSet<'_>) -> Self {
        let theta = law::width_angle(p.width);
        let base = |engine, latency: usize, fs: f64| Self {
            engine,
            theoretical_correlation: theta.cos(),
            mono_gain_db: law::mono_gain_db(theta, p.level_law),
            stereo_gain_db: law::stereo_gain_db(theta, p.level_law),
            latency_samples: latency,
            latency_ms: 1000.0 * latency as f64 / fs,
            fir_length: None,
            fir_tolerance_db: None,
            iir_order: None,
            iir_eps_deg: None,
            ild_bound_db: None,
            focus_peak_hz: None,
        };
        match set {
            ActiveSet::Fir(s) => Self {
                fir_length: Some(s.hilbert.n),
                fir_tolerance_db: Some(s.spec.tolerance.db()),
                focus_peak_hz: match (s.spec.focus.low_hz, s.spec.focus.high_hz) {
                    (Some(_), Some(_)) => s.focus_peak.map(|pk| pk.freq_hz),
                    _ => None,
                },
                ..base(Engine::LinearPhase, s.latency(), s.spec.sample_rate)
            },
            ActiveSet::Iir(s) => Self {
                iir_order: Some(s.order()),
                iir_eps_deg: Some(s.pair.eps_rad.to_degrees()),
                ild_bound_db: Some(s.pair.ild_bound_db()),
                focus_peak_hz: s.profile.peak_hz,
                ..base(Engine::ZeroLatency, s.latency(), s.spec.sample_rate)
            },
        }
    }
}
