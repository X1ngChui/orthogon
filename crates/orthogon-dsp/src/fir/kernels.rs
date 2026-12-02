//! Kernel sets of the linear-phase engine: time-domain taps plus their partitioned spectra.
//! Designed off the audio thread and handed to the engine as a `Box`.

use super::spectra::{BlockFft, SplitRows};
use crate::design::{FirTolerance, HilbertDesign};

/// Structural parameters of a linear-phase kernel set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FirDesignSpec {
    /// Sample rate in Hz.
    pub sample_rate: f64,
    /// Accuracy edge `fe` in Hz.
    pub accuracy_edge_hz: f64,
    /// Hilbert amplitude tolerance.
    pub tolerance: FirTolerance,
    /// Convolution block length `B` (must equal the engine's).
    pub block_size: usize,
}

impl FirDesignSpec {
    /// Engine latency `D + B` in samples of a kernel set designed from this specification,
    /// without designing it (cheap; the editor shows it live).
    pub fn latency(&self) -> usize {
        HilbertDesign::new(self.sample_rate, self.accuracy_edge_hz, self.tolerance).d
            + self.block_size
    }
}

/// Partitioned spectra of one kernel: row `p` holds `FFT([taps[pB..(p+1)B], 0…0]) / (2B)`.
pub type PartitionedKernel = SplitRows;

/// A complete kernel set: the Hilbert kernel `h`.
#[derive(Clone, Debug)]
pub struct FirKernelSet {
    /// The specification it was designed from.
    pub spec: FirDesignSpec,
    /// Hilbert design (length, delay, β).
    pub hilbert: HilbertDesign,
    /// Hilbert taps `h` (antisymmetric about `D`).
    pub taps_h: Vec<f64>,
    pub(crate) h: PartitionedKernel,
    pub(crate) partitions: usize,
}

impl FirKernelSet {
    /// Designs all kernels and their partition spectra. Allocates and plans FFTs: call off the
    /// audio thread.
    pub fn design(spec: &FirDesignSpec) -> Self {
        let hilbert = HilbertDesign::new(spec.sample_rate, spec.accuracy_edge_hz, spec.tolerance);
        let taps_h = hilbert.taps();
        let mut fft = BlockFft::new(spec.block_size);
        let h = partition(&mut fft, &taps_h);
        let partitions = h.rows();
        Self {
            spec: *spec,
            hilbert,
            taps_h,
            h,
            partitions,
        }
    }

    /// Kernel delay `D` in samples.
    pub fn delay(&self) -> usize {
        self.hilbert.d
    }

    /// Total engine latency `D + B` in samples (the mid path is delayed by exactly this).
    pub fn latency(&self) -> usize {
        self.hilbert.d + self.spec.block_size
    }

    /// Number of partitions `P = ⌈N/B⌉`.
    pub fn partitions(&self) -> usize {
        self.partitions
    }

    /// Tail length `(P + 2)·B` in samples: once the input has been zero for this many samples,
    /// the output is exactly zero. Output block `k` reads input blocks `k − 1 − P … k − 1`
    /// (one block of buffering, then `P` two-block overlap-save windows, whose rounding noise
    /// spans both halves), and the delay line is shorter (`D + B < (P + 1)·B`).
    pub fn tail(&self) -> usize {
        (self.partitions + 2) * self.spec.block_size
    }
}

/// Uniform partitioning of `taps` into `B`-sample segments, each zero-padded to `2B` and
/// transformed. The `1/(2B)` normalisation of the inverse FFT is folded into the spectra.
fn partition(fft: &mut BlockFft, taps: &[f64]) -> PartitionedKernel {
    let b = fft.block();
    let parts = taps.len().div_ceil(b);
    let mut rows = SplitRows::zeros(parts, fft.stride());
    let mut window = vec![0.0; 2 * b];
    let scale = 1.0 / (2 * b) as f64;
    for p in 0..parts {
        window.fill(0.0);
        let seg = &taps[p * b..((p + 1) * b).min(taps.len())];
        window[..seg.len()].copy_from_slice(seg);
        let (re, im) = rows.row_mut(p);
        fft.forward(&window, scale, re, im);
    }
    rows
}
