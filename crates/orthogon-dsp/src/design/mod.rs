//! Filter design. Everything here allocates and may plan FFTs, so call it only off the audio
//! thread: at initialisation or on a background worker.

pub mod focus;
pub mod hilbert;
pub mod kaiser;

pub use focus::{FocusKernels, FocusPeak, FocusSlope, FocusSpec, MIN_EDGE_RATIO, focus_kernels};
pub use hilbert::{
    FirTolerance, HilbertDesign, antisymmetric_amplitude, max_amplitude_error, symmetric_amplitude,
};
pub use kaiser::{bessel_i0, kaiser_beta, kaiser_window};
