//! # orthogon-dsp
//!
//! DSP core of Orthogon, a mono-safe quadrature (Hilbert) stereo widener for low-frequency
//! content. This crate has no plug-in or GUI dependencies and is tested headlessly.
//!
//! The mathematics, the algorithms and the verification results are documented in
//! `docs/theory` (Typst). Module map:
//!
//! * [`design`] – filter design (Kaiser windows, Hilbert FIR, focus profile and kernels);
//! * [`fir`] – the linear-phase engine (partitioned convolution);
//! * [`iir`] – the zero-latency engine (elliptic quadrature all-pass pair, Linkwitz–Riley
//!   focus profile with the infrasonic guard);
//! * [`simd`] – portable SIMD kernels (`fearless_simd`, runtime dispatch by the library);
//! * [`processor`] – smoothing, gains, source/monitor selection, crossfades;
//! * [`law`], [`readout`] – the widening law and the closed-form read-outs.

pub mod design;
pub mod fir;
pub mod iir;
pub mod law;
pub mod params;
pub mod processor;
pub mod readout;
pub mod simd;
pub mod smoothing;

pub use fir::{FirDesignSpec, FirKernelSet};
pub use iir::{IirOrder, IirSet, IirSpec};
pub use params::{AutoParams, Engine, Monitor, Orientation, Source};
pub use processor::{ActiveSet, Design, DesignSpec, Processor, ProcessorConfig};
pub use readout::ReadOuts;

use design::{FirTolerance, HilbertDesign};

/// Longest FIR kernel the parameter ranges allow at `sample_rate`
/// (accuracy edge 5 Hz, tolerance 0.01 dB). Engines are sized for it.
pub fn max_fir_length(sample_rate: f64) -> usize {
    HilbertDesign::new(
        sample_rate,
        params::ACCURACY_EDGE_MIN_HZ,
        FirTolerance::Db0p01,
    )
    .n
}
