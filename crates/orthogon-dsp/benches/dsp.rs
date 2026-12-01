//! Benchmarks of the hot paths.
//!
//! * `cmac/<isa>/<P>` – one kernel's frequency-domain multiply-accumulate over `P` partitions
//!   (one block's worth of work), per instruction set.
//! * `fir/<config>/<isa>` – the complete processor on 4096 stereo frames.
//!
//! CPU load of a configuration = (time per frame) × fs. `orthogon-tools bench-report` turns
//! criterion's estimates into the table of the design document.

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use orthogon_dsp::design::{FirTolerance, FocusSlope, FocusSpec};
use orthogon_dsp::simd::{Isa, Kernels, padded};
use orthogon_dsp::{
    AutoParams, FirDesignSpec, FirKernelSet, Monitor, Orientation, Processor, ProcessorConfig, Source,
};
use std::hint::black_box;

const FRAMES: usize = 4096;
const B: usize = 256;

fn noise(n: usize, seed: u64) -> Vec<f64> {
    let mut s = seed;
    (0..n)
        .map(|_| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 11) as f64 / (1u64 << 53) as f64 - 0.5
        })
        .collect()
}

fn bench_cmac(c: &mut Criterion) {
    let n = padded(B + 1);
    let mut g = c.benchmark_group("cmac");
    for parts in [23usize, 544] {
        let x_re = noise(n * parts, 1);
        let x_im = noise(n * parts, 2);
        let h_re = noise(n * parts, 3);
        let h_im = noise(n * parts, 4);
        g.throughput(Throughput::Elements((n * parts) as u64));
        for isa in Isa::ALL {
            let Some(k) = Kernels::new(isa) else { continue };
            let (mut ar, mut ai) = (vec![0.0; n], vec![0.0; n]);
            g.bench_function(BenchmarkId::new(format!("{isa:?}"), parts), |b| {
                b.iter(|| {
                    for p in 0..parts {
                        let r = p * n..(p + 1) * n;
                        k.cmac(&mut ar, &mut ai, &x_re[r.clone()], &x_im[r.clone()], &h_re[r.clone()], &h_im[r]);
                    }
                    black_box(&ar);
                })
            });
        }
    }
    g.finish();
}

/// Named processor configurations: (name, fs, fe, tolerance, focus, params, stereo input).
fn configs() -> Vec<(&'static str, f64, f64, FirTolerance, FocusSpec, AutoParams, bool)> {
    let lr4 = FocusSpec { low_hz: Some(30.0), high_hz: Some(250.0), slope: FocusSlope::Db24 };
    let full = AutoParams {
        width: 0.8,
        level_law: 0.5,
        mono_phase_deg: 30.0,
        orientation: Orientation::LeftLeads,
        keep_input_side: true,
        output_gain_db: 0.0,
    };
    vec![
        ("default_48k", 48_000.0, 20.0, FirTolerance::Db0p1, FocusSpec::OFF, AutoParams::default(), false),
        ("focus_48k", 48_000.0, 20.0, FirTolerance::Db0p1, lr4, AutoParams::default(), false),
        ("all_kernels_48k", 48_000.0, 20.0, FirTolerance::Db0p1, lr4, full, true),
        ("worst_192k_default_params", 192_000.0, 5.0, FirTolerance::Db0p01, FocusSpec::OFF, AutoParams::default(), false),
        ("worst_192k_all_kernels", 192_000.0, 5.0, FirTolerance::Db0p01, lr4, full, true),
    ]
}

fn bench_fir(c: &mut Criterion) {
    let mut g = c.benchmark_group("fir");
    g.throughput(Throughput::Elements(FRAMES as u64));
    for (name, fs, fe, tol, focus, params, stereo) in configs() {
        let set = FirKernelSet::design(&FirDesignSpec {
            sample_rate: fs,
            accuracy_edge_hz: fe,
            tolerance: tol,
            focus,
            block_size: B,
        });
        let l: Vec<f64> = noise(FRAMES, 7);
        let r: Vec<f64> = if stereo { noise(FRAMES, 8) } else { l.clone() };
        for isa in [Isa::Scalar, Isa::Sse2, Isa::Avx2Fma, Isa::Avx512] {
            let Some(k) = Kernels::new(isa) else { continue };
            let cfg = ProcessorConfig { simd: k, ..ProcessorConfig::new(fs) };
            let mut p = Processor::new(cfg, Box::new(set.clone()), params, Source::Mid, Monitor::Stereo);
            let (mut ol, mut or) = (vec![0.0; FRAMES], vec![0.0; FRAMES]);
            // Warm up past the start-up so every partition holds data.
            for _ in 0..(set.hilbert.n / FRAMES + 2) {
                p.process(&l, &r, &mut ol, &mut or);
            }
            g.bench_function(BenchmarkId::new(name, format!("{isa:?}")), |b| {
                b.iter(|| {
                    p.process(black_box(&l), black_box(&r), &mut ol, &mut or);
                    black_box(&ol);
                })
            });
        }
    }
    g.finish();
}

criterion_group!(benches, bench_cmac, bench_fir);
criterion_main!(benches);
