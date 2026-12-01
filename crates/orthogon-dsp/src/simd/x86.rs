//! x86-64 SIMD kernels (SSE2, AVX2+FMA, AVX-512F). Callers guarantee CPU support (see
//! [`super::Kernels::new`]) and that `n` is a multiple of [`super::PAD`].

use std::arch::x86_64::*;

// ------------------------------------------------------------------------------------------
// SSE2: 2 lanes, separate multiply and add (no FMA), so results equal the scalar reference
// bit for bit.
// ------------------------------------------------------------------------------------------

/// # Safety
/// See [`super::CmacFn`]; requires SSE2.
#[target_feature(enable = "sse2")]
pub unsafe fn cmac_sse2(
    n: usize,
    acc_re: *mut f64,
    acc_im: *mut f64,
    x_re: *const f64,
    x_im: *const f64,
    h_re: *const f64,
    h_im: *const f64,
) {
    let mut i = 0;
    while i < n {
        // SAFETY: i + 2 ≤ n and all pointers are valid for n elements.
        unsafe {
            let xr = _mm_loadu_pd(x_re.add(i));
            let xi = _mm_loadu_pd(x_im.add(i));
            let hr = _mm_loadu_pd(h_re.add(i));
            let hi = _mm_loadu_pd(h_im.add(i));
            let ar = _mm_loadu_pd(acc_re.add(i));
            let ai = _mm_loadu_pd(acc_im.add(i));
            let re = _mm_sub_pd(_mm_mul_pd(xr, hr), _mm_mul_pd(xi, hi));
            let im = _mm_add_pd(_mm_mul_pd(xr, hi), _mm_mul_pd(xi, hr));
            _mm_storeu_pd(acc_re.add(i), _mm_add_pd(ar, re));
            _mm_storeu_pd(acc_im.add(i), _mm_add_pd(ai, im));
        }
        i += 2;
    }
}

/// # Safety
/// See [`super::Cmac2Fn`]; requires SSE2.
#[target_feature(enable = "sse2")]
pub unsafe fn cmac2_sse2(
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
    let s = _mm_set1_pd(sign);
    let mut i = 0;
    while i < n {
        // SAFETY: i + 2 ≤ n and all pointers are valid for n elements.
        unsafe {
            let xr = _mm_add_pd(_mm_loadu_pd(x1_re.add(i)), _mm_mul_pd(s, _mm_loadu_pd(x2_re.add(i))));
            let xi = _mm_add_pd(_mm_loadu_pd(x1_im.add(i)), _mm_mul_pd(s, _mm_loadu_pd(x2_im.add(i))));
            let hr = _mm_loadu_pd(h_re.add(i));
            let hi = _mm_loadu_pd(h_im.add(i));
            let re = _mm_sub_pd(_mm_mul_pd(xr, hr), _mm_mul_pd(xi, hi));
            let im = _mm_add_pd(_mm_mul_pd(xr, hi), _mm_mul_pd(xi, hr));
            _mm_storeu_pd(acc_re.add(i), _mm_add_pd(_mm_loadu_pd(acc_re.add(i)), re));
            _mm_storeu_pd(acc_im.add(i), _mm_add_pd(_mm_loadu_pd(acc_im.add(i)), im));
        }
        i += 2;
    }
}

// ------------------------------------------------------------------------------------------
// AVX2 + FMA: 4 lanes, unrolled ×2 (8 bins per iteration) for two independent FMA chains.
// ------------------------------------------------------------------------------------------

#[target_feature(enable = "avx2,fma")]
#[inline]
unsafe fn cmac_avx2_step(
    i: usize,
    acc_re: *mut f64,
    acc_im: *mut f64,
    xr: __m256d,
    xi: __m256d,
    h_re: *const f64,
    h_im: *const f64,
) {
    // SAFETY: caller guarantees i + 4 ≤ n and AVX2 + FMA support.
    unsafe {
        let hr = _mm256_loadu_pd(h_re.add(i));
        let hi = _mm256_loadu_pd(h_im.add(i));
        let mut ar = _mm256_loadu_pd(acc_re.add(i));
        let mut ai = _mm256_loadu_pd(acc_im.add(i));
        ar = _mm256_fmadd_pd(xr, hr, ar);
        ar = _mm256_fnmadd_pd(xi, hi, ar);
        ai = _mm256_fmadd_pd(xr, hi, ai);
        ai = _mm256_fmadd_pd(xi, hr, ai);
        _mm256_storeu_pd(acc_re.add(i), ar);
        _mm256_storeu_pd(acc_im.add(i), ai);
    }
}

/// # Safety
/// See [`super::CmacFn`]; requires AVX2 and FMA.
#[target_feature(enable = "avx2,fma")]
pub unsafe fn cmac_avx2(
    n: usize,
    acc_re: *mut f64,
    acc_im: *mut f64,
    x_re: *const f64,
    x_im: *const f64,
    h_re: *const f64,
    h_im: *const f64,
) {
    let mut i = 0;
    while i < n {
        // SAFETY: n is a multiple of 8, so i + 8 ≤ n.
        unsafe {
            let xr0 = _mm256_loadu_pd(x_re.add(i));
            let xi0 = _mm256_loadu_pd(x_im.add(i));
            let xr1 = _mm256_loadu_pd(x_re.add(i + 4));
            let xi1 = _mm256_loadu_pd(x_im.add(i + 4));
            cmac_avx2_step(i, acc_re, acc_im, xr0, xi0, h_re, h_im);
            cmac_avx2_step(i + 4, acc_re, acc_im, xr1, xi1, h_re, h_im);
        }
        i += 8;
    }
}

/// # Safety
/// See [`super::Cmac2Fn`]; requires AVX2 and FMA.
#[target_feature(enable = "avx2,fma")]
pub unsafe fn cmac2_avx2(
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
    let s = _mm256_set1_pd(sign);
    let mut i = 0;
    while i < n {
        // SAFETY: n is a multiple of 8, so i + 8 ≤ n.
        unsafe {
            for j in [i, i + 4] {
                let xr = _mm256_fmadd_pd(s, _mm256_loadu_pd(x2_re.add(j)), _mm256_loadu_pd(x1_re.add(j)));
                let xi = _mm256_fmadd_pd(s, _mm256_loadu_pd(x2_im.add(j)), _mm256_loadu_pd(x1_im.add(j)));
                cmac_avx2_step(j, acc_re, acc_im, xr, xi, h_re, h_im);
            }
        }
        i += 8;
    }
}

// ------------------------------------------------------------------------------------------
// AVX-512F: 8 lanes, one vector per iteration.
// ------------------------------------------------------------------------------------------

#[target_feature(enable = "avx512f")]
#[inline]
unsafe fn cmac_avx512_step(
    i: usize,
    acc_re: *mut f64,
    acc_im: *mut f64,
    xr: __m512d,
    xi: __m512d,
    h_re: *const f64,
    h_im: *const f64,
) {
    // SAFETY: caller guarantees i + 8 ≤ n and AVX-512F support.
    unsafe {
        let hr = _mm512_loadu_pd(h_re.add(i));
        let hi = _mm512_loadu_pd(h_im.add(i));
        let mut ar = _mm512_loadu_pd(acc_re.add(i));
        let mut ai = _mm512_loadu_pd(acc_im.add(i));
        ar = _mm512_fmadd_pd(xr, hr, ar);
        ar = _mm512_fnmadd_pd(xi, hi, ar);
        ai = _mm512_fmadd_pd(xr, hi, ai);
        ai = _mm512_fmadd_pd(xi, hr, ai);
        _mm512_storeu_pd(acc_re.add(i), ar);
        _mm512_storeu_pd(acc_im.add(i), ai);
    }
}

/// # Safety
/// See [`super::CmacFn`]; requires AVX-512F.
#[target_feature(enable = "avx512f")]
pub unsafe fn cmac_avx512(
    n: usize,
    acc_re: *mut f64,
    acc_im: *mut f64,
    x_re: *const f64,
    x_im: *const f64,
    h_re: *const f64,
    h_im: *const f64,
) {
    let mut i = 0;
    while i < n {
        // SAFETY: n is a multiple of 8, so i + 8 ≤ n.
        unsafe {
            let xr = _mm512_loadu_pd(x_re.add(i));
            let xi = _mm512_loadu_pd(x_im.add(i));
            cmac_avx512_step(i, acc_re, acc_im, xr, xi, h_re, h_im);
        }
        i += 8;
    }
}

/// # Safety
/// See [`super::Cmac2Fn`]; requires AVX-512F.
#[target_feature(enable = "avx512f")]
pub unsafe fn cmac2_avx512(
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
    let s = _mm512_set1_pd(sign);
    let mut i = 0;
    while i < n {
        // SAFETY: n is a multiple of 8, so i + 8 ≤ n.
        unsafe {
            let xr = _mm512_fmadd_pd(s, _mm512_loadu_pd(x2_re.add(i)), _mm512_loadu_pd(x1_re.add(i)));
            let xi = _mm512_fmadd_pd(s, _mm512_loadu_pd(x2_im.add(i)), _mm512_loadu_pd(x1_im.add(i)));
            cmac_avx512_step(i, acc_re, acc_im, xr, xi, h_re, h_im);
        }
        i += 8;
    }
}
