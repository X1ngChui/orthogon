//! Benchmarks of the hot paths.
//!
//! * `cmac/<variant>/<P>` – one kernel's frequency-domain multiply-accumulate over `P`
//!   partitions (one block's worth of work): the scalar reference, the level detected by
//!   `fearless_simd`, and the baseline level (SSE2 on x86-64).
//! * `fir/<config>` – the complete processor on 4096 stereo frames, detected level.
//! * `sections4/<variant>` – the zero-latency engine's recursive sections over one 256-frame
//!   chunk (6 biquads and 16 all-pass sections on four lanes): scalar reference, detected level.
//! * `iir/<config>` – the complete processor with the zero-latency engine.
//!
//! CPU load of a configuration = (time per frame) × fs. `orthogon-tools bench-report` turns
//! criterion's estimates into the table of the design document.

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use orthogon_dsp::design::{FirTolerance, FocusSlope, FocusSpec};
use orthogon_dsp::simd::{Kernels, padded, scalar};
use orthogon_dsp::{
    AutoParams, FirDesignSpec, FirKernelSet, IirOrder, IirSet, IirSpec, Monitor, Orientation,
    Processor, ProcessorConfig, Source,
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
        for (label, k) in [
            ("scalar", None),
            ("detected", Some(Kernels::detect())),
            ("baseline", Some(Kernels::baseline())),
        ] {
            let (mut ar, mut ai) = (vec![0.0; n], vec![0.0; n]);
            g.bench_function(BenchmarkId::new(label, parts), |b| {
                b.iter(|| {
                    for p in 0..parts {
                        let r = p * n..(p + 1) * n;
                        let (xr, xi, hr, hi) = (
                            &x_re[r.clone()],
                            &x_im[r.clone()],
                            &h_re[r.clone()],
                            &h_im[r],
                        );
                        match k {
                            Some(k) => k.cmac(&mut ar, &mut ai, xr, xi, hr, hi),
                            None => scalar::cmac(&mut ar, &mut ai, xr, xi, hr, hi),
                        }
                    }
                    black_box(&ar);
                })
            });
        }
    }
    g.finish();
}

/// Named processor configurations: (name, fs, fe, tolerance, focus, params, stereo input).
fn configs() -> Vec<(
    &'static str,
    f64,
    f64,
    FirTolerance,
    FocusSpec,
    AutoParams,
    bool,
)> {
    let lr4 = FocusSpec {
        low_hz: Some(30.0),
        high_hz: Some(250.0),
        slope: FocusSlope::Db24,
    };
    let full = AutoParams {
        width: 0.8,
        level_law: 0.5,
        mono_phase_deg: 30.0,
        orientation: Orientation::LeftLeads,
        keep_input_side: true,
        output_gain_db: 0.0,
    };
    vec![
        (
            "default_48k",
            48_000.0,
            20.0,
            FirTolerance::Db0p1,
            FocusSpec::OFF,
            AutoParams::default(),
            false,
        ),
        (
            "focus_48k",
            48_000.0,
            20.0,
            FirTolerance::Db0p1,
            lr4,
            AutoParams::default(),
            false,
        ),
        (
            "all_kernels_48k",
            48_000.0,
            20.0,
            FirTolerance::Db0p1,
            lr4,
            full,
            true,
        ),
        (
            "worst_192k_default_params",
            192_000.0,
            5.0,
            FirTolerance::Db0p01,
            FocusSpec::OFF,
            AutoParams::default(),
            false,
        ),
        (
            "worst_192k_all_kernels",
            192_000.0,
            5.0,
            FirTolerance::Db0p01,
            lr4,
            full,
            true,
        ),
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
        let mut p = Processor::new(
            ProcessorConfig::new(fs),
            Box::new(set.clone()),
            params,
            Source::Mid,
            Monitor::Stereo,
        );
        let (mut ol, mut or) = (vec![0.0; FRAMES], vec![0.0; FRAMES]);
        // Warm up past the start-up so every partition holds data.
        for _ in 0..(set.hilbert.n / FRAMES + 2) {
            p.process(&l, &r, &mut ol, &mut or);
        }
        g.bench_function(name, |b| {
            b.iter(|| {
                p.process(black_box(&l), black_box(&r), &mut ol, &mut or);
                black_box(&ol);
            })
        });
    }
    g.finish();
}

fn bench_sections4(c: &mut Criterion) {
    let mut g = c.benchmark_group("sections4");
    g.throughput(Throughput::Elements(B as u64));
    let coeffs: Vec<[[f64; 4]; 5]> = (0..6)
        .map(|s| {
            let r = 0.999 - 0.0001 * s as f64;
            [
                [0.2; 4],
                [0.1; 4],
                [0.05; 4],
                [-2.0 * r * 0.9999; 4],
                [r * r; 4],
            ]
        })
        .collect();
    let c16: Vec<f64> = (0..16).map(|s| 0.1 + 0.055 * s as f64).collect();
    let input = noise(4 * B, 9);
    for (label, k) in [("scalar", None), ("detected", Some(Kernels::detect()))] {
        let mut bq = vec![[[0.0; 4]; 2]; 6];
        let mut ap = vec![[[0.0; 4]; 4]; 16];
        let mut buf = input.clone();
        g.bench_function(label, |b| {
            b.iter(|| {
                buf.copy_from_slice(&input);
                match k {
                    Some(k) => {
                        k.biquads4(&coeffs, &mut bq, &mut buf, 1e-30);
                        k.allpass4(&c16, &mut ap, &mut buf, 1e-30);
                    }
                    None => {
                        scalar::biquads4(&coeffs, &mut bq, &mut buf, 1e-30);
                        scalar::allpass4(&c16, &mut ap, &mut buf, 1e-30);
                    }
                }
                black_box(&buf);
            })
        });
    }
    g.finish();
}

fn bench_iir(c: &mut Criterion) {
    let lr4 = FocusSpec {
        low_hz: Some(30.0),
        high_hz: Some(250.0),
        slope: FocusSlope::Db24,
    };
    let full = AutoParams {
        width: 0.8,
        level_law: 0.5,
        mono_phase_deg: 30.0,
        orientation: Orientation::LeftLeads,
        keep_input_side: true,
        output_gain_db: 0.0,
    };
    let mut g = c.benchmark_group("iir");
    g.throughput(Throughput::Elements(FRAMES as u64));
    for (name, fs, fe, focus, params) in [
        (
            "default_48k",
            48_000.0,
            10.0,
            FocusSpec::OFF,
            AutoParams::default(),
        ),
        ("focus_48k", 48_000.0, 10.0, lr4, full),
        ("worst_192k", 192_000.0, 5.0, lr4, full),
    ] {
        let set = IirSet::design(&IirSpec {
            sample_rate: fs,
            accuracy_edge_hz: fe,
            order: IirOrder::Auto,
            focus,
        });
        let l: Vec<f64> = noise(FRAMES, 7);
        let r: Vec<f64> = noise(FRAMES, 8);
        let mut p = Processor::new(
            ProcessorConfig::new(fs),
            Box::new(set),
            params,
            Source::Mid,
            Monitor::Stereo,
        );
        let (mut ol, mut or) = (vec![0.0; FRAMES], vec![0.0; FRAMES]);
        for _ in 0..4 {
            p.process(&l, &r, &mut ol, &mut or);
        }
        g.bench_function(name, |b| {
            b.iter(|| {
                p.process(black_box(&l), black_box(&r), &mut ol, &mut or);
                black_box(&ol);
            })
        });
    }
    g.finish();
}

criterion_group!(benches, bench_cmac, bench_fir, bench_sections4, bench_iir);
criterion_main!(benches);
