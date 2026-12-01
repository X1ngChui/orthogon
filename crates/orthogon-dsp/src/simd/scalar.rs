//! Scalar reference implementations. Plain `f64` arithmetic with no FMA contraction (Rust never
//! contracts), so results are deterministic across machines.

use std::slice;

/// Scalar reference for [`super::CmacFn`].
///
/// # Safety
/// All pointers must be valid for `n` elements; `acc_*` must not alias the inputs.
pub unsafe fn cmac(
    n: usize,
    acc_re: *mut f64,
    acc_im: *mut f64,
    x_re: *const f64,
    x_im: *const f64,
    h_re: *const f64,
    h_im: *const f64,
) {
    // SAFETY: guaranteed by the caller.
    let (ar, ai, xr, xi, hr, hi) = unsafe {
        (
            slice::from_raw_parts_mut(acc_re, n),
            slice::from_raw_parts_mut(acc_im, n),
            slice::from_raw_parts(x_re, n),
            slice::from_raw_parts(x_im, n),
            slice::from_raw_parts(h_re, n),
            slice::from_raw_parts(h_im, n),
        )
    };
    for i in 0..n {
        ar[i] += xr[i] * hr[i] - xi[i] * hi[i];
        ai[i] += xr[i] * hi[i] + xi[i] * hr[i];
    }
}

/// Scalar reference for [`super::Cmac2Fn`].
///
/// # Safety
/// All pointers must be valid for `n` elements; `acc_*` must not alias the inputs.
pub unsafe fn cmac2(
    n: usize,
    acc_re: *mut f64,
    acc_im: *mut f64,
    x1_re: *const f64,
    x1_im: *const f64,
    x2_re: *const f64,
    x2_im: *const f64,
    sign: f64,
    h_re: *const f64,
    h_im: *const f64,
) {
    // SAFETY: guaranteed by the caller.
    let (ar, ai, ar1, ai1, ar2, ai2, hr, hi) = unsafe {
        (
            slice::from_raw_parts_mut(acc_re, n),
            slice::from_raw_parts_mut(acc_im, n),
            slice::from_raw_parts(x1_re, n),
            slice::from_raw_parts(x1_im, n),
            slice::from_raw_parts(x2_re, n),
            slice::from_raw_parts(x2_im, n),
            slice::from_raw_parts(h_re, n),
            slice::from_raw_parts(h_im, n),
        )
    };
    for i in 0..n {
        let xr = ar1[i] + sign * ar2[i];
        let xi = ai1[i] + sign * ai2[i];
        ar[i] += xr * hr[i] - xi * hi[i];
        ai[i] += xr * hi[i] + xi * hr[i];
    }
}
