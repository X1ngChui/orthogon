//! Read-outs (design document, section "Read-outs"). They are computed and tested but not
//! shown in the editor (decision D44), except the latency.

use crate::fir::FirKernelSet;
use crate::law;
use crate::params::AutoParams;

/// Closed-form read-outs for the current parameter targets and kernel set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReadOuts {
    /// Theoretical inter-channel correlation `cos θ`.
    pub theoretical_correlation: f64,
    /// Mono gain `λ·20·log10 cos(θ/2)` in dB.
    pub mono_gain_db: f64,
    /// Stereo power gain `−(1 − λ)·20·log10 cos(θ/2)` in dB.
    pub stereo_gain_db: f64,
    /// Reported latency in samples.
    pub latency_samples: usize,
    /// Reported latency in milliseconds.
    pub latency_ms: f64,
    /// FIR length `N`.
    pub fir_length: usize,
    /// FIR amplitude tolerance in dB.
    pub fir_tolerance_db: f64,
}

impl ReadOuts {
    /// Computes the read-outs.
    pub fn compute(p: &AutoParams, set: &FirKernelSet) -> Self {
        let theta = law::width_angle(p.width);
        let latency = set.latency();
        Self {
            theoretical_correlation: law::theoretical_correlation(theta),
            mono_gain_db: law::mono_gain_db(theta, p.level_law),
            stereo_gain_db: law::stereo_gain_db(theta, p.level_law),
            latency_samples: latency,
            latency_ms: 1000.0 * latency as f64 / set.spec.sample_rate,
            fir_length: set.hilbert.n,
            fir_tolerance_db: set.spec.tolerance.db(),
        }
    }
}
