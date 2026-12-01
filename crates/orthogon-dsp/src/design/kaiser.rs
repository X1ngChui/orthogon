//! Kaiser window and Kaiser's empirical β rule.

/// Zeroth-order modified Bessel function of the first kind, `I0(x)`.
///
/// Evaluated by its power series `Σ ((x/2)^k / k!)^2`. Every term is positive, so there is no
/// cancellation and the result is accurate to a few ulp for the arguments used here (`|x| ≤ 30`).
pub fn bessel_i0(x: f64) -> f64 {
    let y = 0.25 * x * x;
    let mut term = 1.0_f64;
    let mut sum = 1.0_f64;
    let mut k = 1.0_f64;
    loop {
        term *= y / (k * k);
        sum += term;
        if term <= sum * 1e-17 {
            return sum;
        }
        k += 1.0;
    }
}

/// Kaiser window of length `n` with shape parameter `beta`:
/// `w[i] = I0(β·sqrt(1 − r²)) / I0(β)` with `r = (2i − (n−1)) / (n−1)`.
///
/// `r` is formed from exact integers, so `w[i] == w[n−1−i]` holds bit for bit. The FIR
/// engine's exactness theorem relies on exactly (anti)symmetric kernels.
pub fn kaiser_window(n: usize, beta: f64) -> Vec<f64> {
    assert!(n >= 1, "window length must be positive");
    if n == 1 {
        return vec![1.0];
    }
    let m = (n - 1) as f64;
    let norm = 1.0 / bessel_i0(beta);
    (0..n)
        .map(|i| {
            let r = (2.0 * i as f64 - m) / m;
            let arg = (1.0 - r * r).max(0.0).sqrt();
            bessel_i0(beta * arg) * norm
        })
        .collect()
}

/// Kaiser's rule for the window parameter given a stopband / ripple attenuation in dB.
pub fn kaiser_beta(atten_db: f64) -> f64 {
    if atten_db > 50.0 {
        0.1102 * (atten_db - 8.7)
    } else if atten_db >= 21.0 {
        0.5842 * (atten_db - 21.0).powf(0.4) + 0.07886 * (atten_db - 21.0)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn i0_known_values() {
        // Reference values (Abramowitz & Stegun, Table 9.8).
        assert!((bessel_i0(0.0) - 1.0).abs() < 1e-16);
        assert!((bessel_i0(1.0) - 1.266_065_877_752_008_4).abs() < 1e-15);
        assert!((bessel_i0(5.0) / 27.239_871_823_604_44 - 1.0).abs() < 1e-14);
    }

    #[test]
    fn window_is_exactly_symmetric() {
        for &(n, beta) in &[(11usize, 3.255), (5871, 3.255), (8695, 5.519), (4, 0.0)] {
            let w = kaiser_window(n, beta);
            for i in 0..n {
                assert_eq!(w[i].to_bits(), w[n - 1 - i].to_bits());
            }
            assert!(w.iter().all(|&v| v > 0.0 && v <= 1.0));
        }
    }

    #[test]
    fn beta_rule_matches_table1() {
        let tol = |db: f64| 1.0 - 10f64.powf(-db / 20.0);
        let beta = |db: f64| kaiser_beta(-20.0 * tol(db).log10());
        assert_eq!(beta(1.0), 0.0);
        assert!((beta(0.5) - 1.341).abs() < 5e-4);
        assert!((beta(0.1) - 3.255).abs() < 5e-4);
        assert!((beta(0.01) - 5.519).abs() < 5e-4);
    }
}
