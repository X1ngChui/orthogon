//! The polyphase all-pass quadrature pair (design document, chapter "The zero-latency engine",
//! closed-form coefficients of the bireciprocal elliptic half-band filter).
//!
//! `U(z) = ∏_{i odd} A(c_(i))`, `V(z) = z⁻¹ ∏_{i even} A(c_(i))` with
//! `A(c) = (c − z⁻²)/(1 − c·z⁻²)` and ascending coefficients `c_(1) < … < c_(n)`;
//! `arg(V/U) ≈ −90°` on `[fe, fs/2 − fe]` with equiripple error `ε`.

use realfft::num_complex::Complex;
use std::f64::consts::PI;

/// Target quadrature error of the automatic order, in degrees.
pub const AUTO_EPS_DEG: f64 = 0.1;
/// Largest order the automatic choice may return (sizes the engine's state arrays).
pub const MAX_ORDER: usize = 32;

/// Arithmetic–geometric mean.
fn agm(mut a: f64, mut b: f64) -> f64 {
    for _ in 0..64 {
        if (a - b).abs() <= 4.0 * f64::EPSILON * a {
            break;
        }
        let m = 0.5 * (a + b);
        b = (a * b).sqrt();
        a = m;
    }
    0.5 * (a + b)
}

/// Selectivity modulus `k = tan²(π/4 − π·fe/fs)` and elliptic nome `q = exp(−π·K(k')/K(k))`.
/// `1 − k = 4t/(1 + t)²` with `t = tan(π·fe/fs)` exactly, so `k' = √((1 − k)(1 + k))` keeps
/// full relative precision when `fe/fs` is small; `K(k) = π / (2·AGM(1, k'))`.
pub fn modulus_nome(sample_rate: f64, fe: f64) -> (f64, f64) {
    let t = (PI * fe / sample_rate).tan();
    let k = ((1.0 - t) / (1.0 + t)).powi(2);
    let one_minus_k = 4.0 * t / ((1.0 + t) * (1.0 + t));
    let kp = (one_minus_k * (1.0 + k)).sqrt();
    let big_k = PI / (2.0 * agm(1.0, kp));
    let big_kp = PI / (2.0 * agm(1.0, k));
    (k, (-PI * big_kp / big_k).exp())
}

/// `θ₂(q)` and `θ₃(q)`, summed until the terms fall below 1e-30.
fn theta23(q: f64) -> (f64, f64) {
    let lq = q.ln();
    let (mut t2, mut t3) = (0.0, 1.0);
    for m in 0..200 {
        let a = 2.0 * ((m as f64 + 0.5).powi(2) * lq).exp();
        t2 += a;
        let b = if m > 0 {
            2.0 * ((m * m) as f64 * lq).exp()
        } else {
            0.0
        };
        t3 += b;
        if a < 1e-30 && m > 0 && b < 1e-30 {
            break;
        }
    }
    (t2, t3)
}

/// Equiripple quadrature error `ε` (radians) of the order-`n` pair:
/// `ε = 2·asin √(k₁/(1 + k₁))`, `k₁ = (θ₂(q^(2n+1)) / θ₃(q^(2n+1)))²`.
pub fn ripple_rad(n: usize, sample_rate: f64, fe: f64) -> f64 {
    let (_, q) = modulus_nome(sample_rate, fe);
    let (t2, t3) = theta23(q.powi(2 * n as i32 + 1));
    let k1 = (t2 / t3).powi(2);
    2.0 * (k1 / (1.0 + k1)).sqrt().asin()
}

/// Least order with `ε ≤ eps_deg` (at most [`MAX_ORDER`]).
pub fn auto_order(sample_rate: f64, fe: f64, eps_deg: f64) -> usize {
    (1..=MAX_ORDER)
        .find(|&n| ripple_rad(n, sample_rate, fe).to_degrees() <= eps_deg)
        .unwrap_or(MAX_ORDER)
}

/// A designed quadrature pair.
#[derive(Clone, Debug, PartialEq)]
pub struct QuadraturePair {
    /// Number of coefficients `n`.
    pub n: usize,
    /// Coefficients of `U` (odd ranks), ascending.
    pub u: Vec<f64>,
    /// Coefficients of `V` (even ranks), ascending; `V` also contains `z⁻¹`.
    pub v: Vec<f64>,
    /// Equiripple quadrature error on `[fe, fs/2 − fe]`, radians.
    pub eps_rad: f64,
}

impl QuadraturePair {
    /// Designs the order-`n` pair for accuracy edge `fe` (closed form).
    pub fn design(n: usize, sample_rate: f64, fe: f64) -> Self {
        assert!((1..=MAX_ORDER).contains(&n), "order {n} out of range");
        let (k, q) = modulus_nome(sample_rate, fe);
        let order = (2 * n + 1) as f64;
        let lq = q.ln();
        let mut c: Vec<f64> = (1..=n)
            .map(|i| {
                let (mut num, mut den) = (0.0, 1.0);
                for m in 0..200usize {
                    let sign = if m % 2 == 0 { 1.0 } else { -1.0 };
                    let a = ((m * (m + 1)) as f64 * lq).exp();
                    num += sign * a * ((2 * m + 1) as f64 * i as f64 * PI / order).sin();
                    let b = if m > 0 {
                        ((m * m) as f64 * lq).exp()
                    } else {
                        0.0
                    };
                    den += 2.0 * sign * b * (2.0 * m as f64 * i as f64 * PI / order).cos();
                    if m > 0 && a < 1e-30 && b < 1e-30 {
                        break;
                    }
                }
                let w = 2.0 * (0.25 * lq).exp() * num / den;
                let w2 = w * w;
                let x = ((1.0 - k * w2) * (1.0 - w2 / k)).sqrt() / (1.0 + w2);
                (1.0 - x) / (1.0 + x)
            })
            .collect();
        c.sort_by(f64::total_cmp);
        Self {
            n,
            u: c.iter().step_by(2).copied().collect(),
            v: c.iter().skip(1).step_by(2).copied().collect(),
            eps_rad: ripple_rad(n, sample_rate, fe),
        }
    }

    /// Frequency responses `(U, V)` at normalised angular frequency `w` (radians/sample).
    /// Each section `(c − z⁻²)/(1 − c·z⁻²)` is evaluated as `(−(1 − c) − d)/((1 − c) − c·d)`
    /// with `d = e^{−2jw} − 1 = −2·sin² w − j·sin 2w`, which keeps full relative precision for
    /// coefficients close to 1 at low frequencies.
    pub fn response(&self, w: f64) -> (Complex<f64>, Complex<f64>) {
        let h = w.sin();
        let d = Complex::new(-2.0 * h * h, -(2.0 * w).sin());
        let section = |c: f64| (-d - (1.0 - c)) / (-(d * c) + (1.0 - c));
        let u = self
            .u
            .iter()
            .fold(Complex::new(1.0, 0.0), |acc, &c| acc * section(c));
        let v = self
            .v
            .iter()
            .fold(Complex::from_polar(1.0, -w), |acc, &c| acc * section(c));
        (u, v)
    }

    /// Largest pole radius of the pair's sections (`√c_max`).
    pub fn max_pole_radius(&self) -> f64 {
        self.u
            .iter()
            .chain(&self.v)
            .fold(0.0f64, |m, &c| m.max(c.abs().sqrt()))
    }

    /// Level-difference bound `10·log10((1 + sin ε)/(1 − sin ε))` in dB.
    pub fn ild_bound_db(&self) -> f64 {
        let s = self.eps_rad.sin();
        10.0 * ((1.0 + s) / (1.0 - s)).log10()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The order table of the design document (chapter "The zero-latency engine") is what the
    /// code computes.
    #[test]
    fn order_table_matches_design_document() {
        // (fs, fe, [n for ε ≤ 1°, 0.5°, 0.2°, 0.1°])
        let table = [
            (44_100.0, 10.0, [9, 10, 11, 12]),
            (48_000.0, 10.0, [9, 10, 11, 13]),
            (96_000.0, 10.0, [10, 11, 12, 14]),
            (192_000.0, 10.0, [10, 12, 13, 15]),
            (44_100.0, 20.0, [8, 9, 10, 11]),
            (48_000.0, 20.0, [8, 9, 10, 11]),
            (96_000.0, 20.0, [9, 10, 11, 13]),
            (192_000.0, 20.0, [10, 11, 12, 14]),
        ];
        for (fs, fe, orders) in table {
            for (eps, n) in [1.0, 0.5, 0.2, 0.1].into_iter().zip(orders) {
                assert_eq!(auto_order(fs, fe, eps), n, "fs {fs}, fe {fe}, ε ≤ {eps}°");
            }
        }
    }
}
