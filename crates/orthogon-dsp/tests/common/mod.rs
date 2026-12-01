//! Shared helpers for the verification tests (design document, chapter "Verification").
#![allow(dead_code)]

pub mod verify;

use orthogon_dsp::design::{FirTolerance, FocusSlope, FocusSpec};
use orthogon_dsp::fir::{FirEngine, FirEngineConfig, Gains};
use orthogon_dsp::iir::{Biquad, IirEngine};
use orthogon_dsp::simd::Kernels;
use orthogon_dsp::{FirDesignSpec, FirKernelSet, Monitor, Source};
use orthogon_dsp::{IirOrder, IirSet, IirSpec};
use rand_xoshiro::Xoshiro256PlusPlus;
use rand_xoshiro::rand_core::{Rng, SeedableRng};
use realfft::RealFftPlanner;
use realfft::num_complex::Complex;
use std::f64::consts::PI;

pub const FS: f64 = 48_000.0;
pub const B: usize = 256;

/// Deterministic random source.
pub struct Rand(Xoshiro256PlusPlus);

impl Rand {
    pub fn new(seed: u64) -> Self {
        Self(Xoshiro256PlusPlus::seed_from_u64(seed))
    }
    /// Uniform in [0, 1).
    pub fn uniform(&mut self) -> f64 {
        (self.0.next_u64() >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }
    /// Uniform in [lo, hi).
    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.uniform()
    }
    /// Standard normal (Box–Muller).
    pub fn normal(&mut self) -> f64 {
        let u1 = self.uniform().max(1e-300);
        let u2 = self.uniform();
        (-2.0 * u1.ln()).sqrt() * (2.0 * PI * u2).cos()
    }
    /// Integer in [0, n).
    pub fn below(&mut self, n: usize) -> usize {
        (self.uniform() * n as f64) as usize % n.max(1)
    }
}

/// Rounds every sample to `f32` (the host's sample format).
pub fn to_f32_grid(x: &[f64]) -> Vec<f64> {
    x.iter().map(|&v| f64::from(v as f32)).collect()
}

/// White Gaussian noise scaled to peak `peak`.
pub fn white_noise(n: usize, seed: u64, peak: f64) -> Vec<f64> {
    let mut r = Rand::new(seed);
    let x: Vec<f64> = (0..n).map(|_| r.normal()).collect();
    let m = x.iter().fold(0.0f64, |a, &v| a.max(v.abs()));
    x.iter().map(|v| v * peak / m).collect()
}

/// Noise band-limited to `[f_lo, f_hi]` by an FFT brick-wall filter, scaled to peak `peak`.
pub fn band_noise(n: usize, fs: f64, f_lo: f64, f_hi: f64, seed: u64, peak: f64) -> Vec<f64> {
    let mut x = white_noise(n, seed, 1.0);
    let mut planner = RealFftPlanner::<f64>::new();
    let fwd = planner.plan_fft_forward(n);
    let inv = planner.plan_fft_inverse(n);
    let mut spec = fwd.make_output_vec();
    fwd.process(&mut x, &mut spec).unwrap();
    for (k, z) in spec.iter_mut().enumerate() {
        let f = k as f64 * fs / n as f64;
        if f < f_lo || f > f_hi {
            *z = Complex::new(0.0, 0.0);
        }
    }
    let last = spec.len() - 1;
    spec[0].im = 0.0;
    spec[last].im = 0.0;
    inv.process(&mut spec, &mut x).unwrap();
    let m = x.iter().fold(0.0f64, |a, &v| a.max(v.abs()));
    x.iter().map(|v| v * peak / m).collect()
}

/// Sine `amp·sin(2πft + phase)`.
pub fn sine(n: usize, fs: f64, f: f64, amp: f64, phase: f64) -> Vec<f64> {
    (0..n)
        .map(|i| amp * (2.0 * PI * f * i as f64 / fs + phase).sin())
        .collect()
}

/// Logarithmic sine sweep from `f0` to `f1` over `n` samples.
pub fn log_sweep(n: usize, fs: f64, f0: f64, f1: f64, amp: f64) -> Vec<f64> {
    let t_end = n as f64 / fs;
    let k = (f1 / f0).ln();
    (0..n)
        .map(|i| {
            let t = i as f64 / fs;
            amp * (2.0 * PI * f0 * t_end / k * ((t / t_end * k).exp() - 1.0)).sin()
        })
        .collect()
}

/// Two-tone sub signal: 40 Hz at −6 dBFS plus 55 Hz at −12 dBFS.
pub fn two_tone(n: usize, fs: f64) -> Vec<f64> {
    let a = sine(n, fs, 40.0, 0.5, 0.0);
    let b = sine(n, fs, 55.0, 0.25, 0.3);
    a.iter().zip(&b).map(|(x, y)| x + y).collect()
}

/// Pearson correlation coefficient.
pub fn pearson(l: &[f64], r: &[f64]) -> f64 {
    let n = l.len() as f64;
    let (ml, mr) = (l.iter().sum::<f64>() / n, r.iter().sum::<f64>() / n);
    let (mut slr, mut sll, mut srr) = (0.0, 0.0, 0.0);
    for i in 0..l.len() {
        let (a, b) = (l[i] - ml, r[i] - mr);
        slr += a * b;
        sll += a * a;
        srr += b * b;
    }
    slr / (sll * srr).sqrt()
}

/// Least-squares amplitude of a sinusoid of known frequency `f` in `x` (fits `a·sin + b·cos + c`).
pub fn sine_amplitude(x: &[f64], fs: f64, f: f64) -> f64 {
    // Normal equations for [sin, cos, 1].
    let mut ata = [[0.0f64; 3]; 3];
    let mut atb = [0.0f64; 3];
    for (i, &v) in x.iter().enumerate() {
        let ph = 2.0 * PI * f * i as f64 / fs;
        let row = [ph.sin(), ph.cos(), 1.0];
        for r in 0..3 {
            atb[r] += row[r] * v;
            for c in 0..3 {
                ata[r][c] += row[r] * row[c];
            }
        }
    }
    let sol = solve3(ata, atb);
    (sol[0] * sol[0] + sol[1] * sol[1]).sqrt()
}

fn solve3(mut a: [[f64; 3]; 3], mut b: [f64; 3]) -> [f64; 3] {
    for col in 0..3 {
        let piv = (col..3)
            .max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs()))
            .unwrap();
        a.swap(col, piv);
        b.swap(col, piv);
        for row in col + 1..3 {
            let f = a[row][col] / a[col][col];
            for c in col..3 {
                a[row][c] -= f * a[col][c];
            }
            b[row] -= f * b[col];
        }
    }
    let mut x = [0.0; 3];
    for row in (0..3).rev() {
        let s: f64 = (row + 1..3).map(|c| a[row][c] * x[c]).sum();
        x[row] = (b[row] - s) / a[row][row];
    }
    x
}

/// Complex spectrum (rfft) of `x` zero-padded to `n`.
pub fn spectrum(x: &[f64], n: usize) -> Vec<Complex<f64>> {
    let mut planner = RealFftPlanner::<f64>::new();
    let fwd = planner.plan_fft_forward(n);
    let mut buf = vec![0.0; n];
    buf[..x.len()].copy_from_slice(x);
    let mut spec = fwd.make_output_vec();
    fwd.process(&mut buf, &mut spec).unwrap();
    spec
}

/// Focus specifications used across the verification grid.
pub fn focus_cases() -> Vec<(&'static str, FocusSpec)> {
    vec![
        ("focus off", FocusSpec::OFF),
        (
            "LR4 30-250 Hz",
            FocusSpec {
                low_hz: Some(30.0),
                high_hz: Some(250.0),
                slope: FocusSlope::Db24,
            },
        ),
        (
            "LR2 30-250 Hz",
            FocusSpec {
                low_hz: Some(30.0),
                high_hz: Some(250.0),
                slope: FocusSlope::Db12,
            },
        ),
        (
            "LR4 low 40 Hz only",
            FocusSpec {
                low_hz: Some(40.0),
                high_hz: None,
                slope: FocusSlope::Db24,
            },
        ),
        (
            "LR4 high 120 Hz only",
            FocusSpec {
                low_hz: None,
                high_hz: Some(120.0),
                slope: FocusSlope::Db24,
            },
        ),
    ]
}

/// Designs a kernel set.
pub fn kernel_set(fs: f64, fe: f64, tol: FirTolerance, focus: FocusSpec) -> Box<FirKernelSet> {
    Box::new(FirKernelSet::design(&FirDesignSpec {
        sample_rate: fs,
        accuracy_edge_hz: fe,
        tolerance: tol,
        focus,
        block_size: B,
    }))
}

/// Full per-sample gain trajectories for [`run_engine`].
pub struct Trajectories {
    pub gm: Vec<f64>,
    pub sgs: Vec<f64>,
    pub c: Vec<f64>,
    pub s: Vec<f64>,
    pub kappa: Vec<f64>,
}

impl Trajectories {
    /// Constant gains from `θ` (rad), `λ`, `φ0` (rad), `σ`, `κ`.
    pub fn constant(n: usize, theta: f64, lambda: f64, phi: f64, sigma: f64, kappa: f64) -> Self {
        let (gm, gs) = orthogon_dsp::law::gains(theta, lambda);
        Self {
            gm: vec![gm; n],
            sgs: vec![sigma * gs; n],
            c: vec![phi.cos(); n],
            s: vec![phi.sin(); n],
            kappa: vec![kappa; n],
        }
    }
}

/// Runs the engine directly over whole buffers with arbitrary per-sample gains (bypassing the
/// processor's smoothing), returning the `f64` outputs.
pub fn run_engine(
    set: Box<FirKernelSet>,
    simd: Kernels,
    source: Source,
    monitor: Monitor,
    l: &[f64],
    r: &[f64],
    g: &Trajectories,
) -> (Vec<f64>, Vec<f64>) {
    let max_len = set.hilbert.n;
    let mut e = FirEngine::new(
        FirEngineConfig {
            block_size: B,
            max_kernel_len: max_len,
        },
        simd,
    );
    e.install(0, set);
    let n = l.len();
    let (mut ol, mut or) = (vec![0.0; n], vec![0.0; n]);
    let mut i = 0;
    while i < n {
        let len = (n - i).min(e.room());
        let rg = i..i + len;
        e.ingest(&l[rg.clone()], &r[rg.clone()]);
        let gains = Gains {
            gm: &g.gm[rg.clone()],
            sgs: &g.sgs[rg.clone()],
            c: &g.c[rg.clone()],
            s: &g.s[rg.clone()],
            kappa: &g.kappa[rg.clone()],
        };
        let (a, b) = (&mut ol[rg.clone()], &mut or[rg.clone()]);
        e.render(0, source, monitor, &gains, a, b);
        e.advance(len);
        i += len;
    }
    (ol, or)
}

/// Designs a zero-latency coefficient set.
pub fn iir_set(fs: f64, fe: f64, order: IirOrder, focus: FocusSpec) -> Box<IirSet> {
    Box::new(IirSet::design(&IirSpec {
        sample_rate: fs,
        accuracy_edge_hz: fe,
        order,
        focus,
    }))
}

/// Runs the zero-latency engine directly over whole buffers with arbitrary per-sample gains.
pub fn run_iir(
    set: Box<IirSet>,
    simd: Kernels,
    source: Source,
    monitor: Monitor,
    l: &[f64],
    r: &[f64],
    g: &Trajectories,
) -> (Vec<f64>, Vec<f64>) {
    let mut e = IirEngine::new(B, simd);
    e.install(0, set);
    let n = l.len();
    let (mut ol, mut or) = (vec![0.0; n], vec![0.0; n]);
    let mut i = 0;
    while i < n {
        let len = (n - i).min(B);
        let rg = i..i + len;
        e.ingest(&l[rg.clone()], &r[rg.clone()]);
        let gains = Gains {
            gm: &g.gm[rg.clone()],
            sgs: &g.sgs[rg.clone()],
            c: &g.c[rg.clone()],
            s: &g.s[rg.clone()],
            kappa: &g.kappa[rg.clone()],
        };
        let (a, b) = (&mut ol[rg.clone()], &mut or[rg.clone()]);
        e.render(0, source, monitor, &gains, a, b);
        e.advance();
        i += len;
    }
    (ol, or)
}

/// Plain scalar biquad cascade (direct form I, no dither): an independent reference for the
/// engine's filters.
pub fn filter_biquads(sections: &[Biquad], x: &[f64]) -> Vec<f64> {
    let mut y = x.to_vec();
    for s in sections {
        let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
        for v in y.iter_mut() {
            let x0 = *v;
            let out = s.b0 * x0 + s.b1 * x1 + s.b2 * x2 - s.a1 * y1 - s.a2 * y2;
            (x2, x1, y2, y1) = (x1, x0, y1, out);
            *v = out;
        }
    }
    y
}

/// Plain scalar cascade of all-pass sections `y[n] = c·(x[n] + y[n−2]) − x[n−2]`, optionally
/// followed by `z⁻¹`.
pub fn filter_allpass(c: &[f64], delay: bool, x: &[f64]) -> Vec<f64> {
    let mut y = x.to_vec();
    for &cs in c {
        let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
        for v in y.iter_mut() {
            let x0 = *v;
            let out = cs * (x0 + y2) - x2;
            (x2, x1, y2, y1) = (x1, x0, y1, out);
            *v = out;
        }
    }
    if delay {
        y.insert(0, 0.0);
        y.pop();
    }
    y
}

/// Maximum absolute value.
pub fn max_abs(x: &[f64]) -> f64 {
    x.iter().fold(0.0f64, |a, &v| a.max(v.abs()))
}

/// `20·log10`.
pub fn db(x: f64) -> f64 {
    20.0 * x.log10()
}
