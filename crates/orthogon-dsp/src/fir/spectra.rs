//! Split-complex spectrum storage and the block FFT used by the partitioned convolver.

use crate::simd::padded;
use realfft::num_complex::Complex;
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};
use std::fmt;
use std::sync::Arc;

/// `rows` split-complex spectra of `stride` bins each (stride padded to [`crate::simd::PAD`]).
#[derive(Clone, Debug)]
pub struct SplitRows {
    re: Vec<f64>,
    im: Vec<f64>,
    rows: usize,
    stride: usize,
}

impl SplitRows {
    /// All-zero storage.
    pub fn zeros(rows: usize, stride: usize) -> Self {
        Self {
            re: vec![0.0; rows * stride],
            im: vec![0.0; rows * stride],
            rows,
            stride,
        }
    }

    /// Number of rows.
    pub fn rows(&self) -> usize {
        self.rows
    }

    /// Bins per row (padded).
    pub fn stride(&self) -> usize {
        self.stride
    }

    /// Row `r` as `(re, im)`.
    #[inline]
    pub fn row(&self, r: usize) -> (&[f64], &[f64]) {
        let s = r * self.stride;
        (&self.re[s..s + self.stride], &self.im[s..s + self.stride])
    }

    /// Row `r` as mutable `(re, im)`.
    #[inline]
    pub fn row_mut(&mut self, r: usize) -> (&mut [f64], &mut [f64]) {
        let s = r * self.stride;
        (
            &mut self.re[s..s + self.stride],
            &mut self.im[s..s + self.stride],
        )
    }

    /// Set every value to zero.
    pub fn clear(&mut self) {
        self.re.fill(0.0);
        self.im.fill(0.0);
    }
}

/// Real FFT of size `2B` with conversions to and from split layout. Plans and scratch buffers
/// are created in [`BlockFft::new`]; the transforms themselves never allocate.
pub struct BlockFft {
    b: usize,
    bins: usize,
    stride: usize,
    fwd: Arc<dyn RealToComplex<f64>>,
    inv: Arc<dyn ComplexToReal<f64>>,
    time: Vec<f64>,
    freq: Vec<Complex<f64>>,
    scratch: Vec<Complex<f64>>,
}

impl fmt::Debug for BlockFft {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BlockFft")
            .field("b", &self.b)
            .field("stride", &self.stride)
            .finish()
    }
}

impl BlockFft {
    /// Plans the size-`2b` transforms. Allocates: call off the audio thread.
    pub fn new(b: usize) -> Self {
        assert!(b >= 8 && b.is_power_of_two());
        let mut planner = RealFftPlanner::<f64>::new();
        let fwd = planner.plan_fft_forward(2 * b);
        let inv = planner.plan_fft_inverse(2 * b);
        let scratch_len = fwd.get_scratch_len().max(inv.get_scratch_len());
        Self {
            b,
            bins: b + 1,
            stride: padded(b + 1),
            fwd,
            inv,
            time: vec![0.0; 2 * b],
            freq: vec![Complex::new(0.0, 0.0); b + 1],
            scratch: vec![Complex::new(0.0, 0.0); scratch_len],
        }
    }

    /// Block length `B`.
    pub fn block(&self) -> usize {
        self.b
    }

    /// Padded number of bins per spectrum.
    pub fn stride(&self) -> usize {
        self.stride
    }

    /// Forward transform of `window` (`2B` samples) into split `re`/`im` (`stride` bins, with the
    /// padding set to zero), multiplied by `scale`.
    pub fn forward(&mut self, window: &[f64], scale: f64, re: &mut [f64], im: &mut [f64]) {
        self.time.copy_from_slice(window);
        self.fwd
            .process_with_scratch(&mut self.time, &mut self.freq, &mut self.scratch)
            .expect("forward FFT sizes are fixed at construction");
        for k in 0..self.bins {
            re[k] = self.freq[k].re * scale;
            im[k] = self.freq[k].im * scale;
        }
        re[self.bins..].fill(0.0);
        im[self.bins..].fill(0.0);
    }

    /// Inverse transform of split `re`/`im` (unnormalised); writes the last `B` time samples, the
    /// alias-free half of an overlap-save block, into `out`.
    pub fn inverse_tail(&mut self, re: &[f64], im: &[f64], out: &mut [f64]) {
        for k in 0..self.bins {
            self.freq[k] = Complex::new(re[k], im[k]);
        }
        // A real signal's DC and Nyquist bins are real; drop any rounding residue explicitly.
        self.freq[0].im = 0.0;
        self.freq[self.bins - 1].im = 0.0;
        self.inv
            .process_with_scratch(&mut self.freq, &mut self.time, &mut self.scratch)
            .expect("inverse FFT sizes are fixed at construction");
        out.copy_from_slice(&self.time[self.b..]);
    }
}
