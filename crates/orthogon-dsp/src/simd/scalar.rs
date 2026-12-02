//! Plain scalar versions of the SIMD kernels: the correctness reference for the tests.
//! Ordinary `f64` arithmetic (Rust never contracts to FMA), deterministic on every machine.

/// `acc += x · h` over split complex slices.
pub fn cmac(
    acc_re: &mut [f64],
    acc_im: &mut [f64],
    x_re: &[f64],
    x_im: &[f64],
    h_re: &[f64],
    h_im: &[f64],
) {
    for i in 0..acc_re.len() {
        acc_re[i] += x_re[i] * h_re[i] - x_im[i] * h_im[i];
        acc_im[i] += x_re[i] * h_im[i] + x_im[i] * h_re[i];
    }
}

/// `acc += (x1 + sign·x2) · h` over split complex slices.
pub fn cmac2(
    acc_re: &mut [f64],
    acc_im: &mut [f64],
    x1_re: &[f64],
    x1_im: &[f64],
    x2_re: &[f64],
    x2_im: &[f64],
    sign: f64,
    h_re: &[f64],
    h_im: &[f64],
) {
    for i in 0..acc_re.len() {
        let xr = x1_re[i] + sign * x2_re[i];
        let xi = x1_im[i] + sign * x2_im[i];
        acc_re[i] += xr * h_re[i] - xi * h_im[i];
        acc_im[i] += xr * h_im[i] + xi * h_re[i];
    }
}
