//! The linear-phase (FIR) engine.

mod engine;
mod kernels;
mod spectra;

pub use engine::{FirEngine, FirEngineConfig, Gains};
pub use kernels::{FirDesignSpec, FirKernelSet};
pub use spectra::{BlockFft, SplitRows};
