//! Read-outs for the user interface (design document, section "Derived read-outs").

use crate::fir::FirKernelSet;
use crate::law;
use crate::params::AutoParams;

/// Closed-form read-outs for the current parameter targets.
///
/// With the focus profile normalised to peak 1, the in-band values below are exact at the
/// focus peak (and everywhere when focus is off).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReadOuts {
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
    /// FIR length `N`.
    pub fir_length: usize,
    /// FIR amplitude tolerance in dB.
    pub fir_tolerance_db: f64,
    /// Frequency of the focus peak in Hz (`None` when focus is off or single-edged).
    pub focus_peak_hz: Option<f64>,
}

impl ReadOuts {
    /// Computes the read-outs.
    pub fn compute(p: &AutoParams, set: &FirKernelSet) -> Self {
        let theta = law::width_angle(p.width);
        let lat = set.latency();
        let focus_peak_hz = match (set.spec.focus.low_hz, set.spec.focus.high_hz) {
            (Some(_), Some(_)) => set.focus_peak.map(|pk| pk.freq_hz),
            _ => None,
        };
        Self {
            theoretical_correlation: theta.cos(),
            mono_gain_db: law::mono_gain_db(theta, p.level_law),
            stereo_gain_db: law::stereo_gain_db(theta, p.level_law),
            latency_samples: lat,
            latency_ms: 1000.0 * lat as f64 / set.spec.sample_rate,
            fir_length: set.hilbert.n,
            fir_tolerance_db: set.spec.tolerance.db(),
            focus_peak_hz,
        }
    }
}
