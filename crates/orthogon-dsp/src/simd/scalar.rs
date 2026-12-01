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

/// Cascade of biquads (transposed direct form II) over four interleaved lanes, in place.
/// See [`super::Kernels::biquads4`].
pub fn biquads4(
    coeffs: &[[[f64; 4]; 5]],
    state: &mut [[[f64; 4]; 2]],
    buf: &mut [f64],
    dither: f64,
) {
    for (c, st) in coeffs.iter().zip(state.iter_mut()) {
        let [b0, b1, b2, a1, a2] = *c;
        for lane in 0..4 {
            let (mut s1, mut s2) = (st[0][lane], st[1][lane]);
            let mut d = dither;
            for frame in buf.as_chunks_mut::<4>().0 {
                let x = frame[lane];
                let y = b0[lane] * x + s1 + d;
                s1 = b1[lane] * x - a1[lane] * y + s2;
                s2 = b2[lane] * x - a2[lane] * y;
                frame[lane] = y;
                d = -d;
            }
            st[0][lane] = s1;
            st[1][lane] = s2;
        }
    }
}

/// Cascade of all-pass sections `y[n] = c·(x[n] + y[n−2]) − x[n−2]` over four interleaved
/// lanes, in place. See [`super::Kernels::allpass4`].
pub fn allpass4(c: &[f64], state: &mut [[[f64; 4]; 4]], buf: &mut [f64], dither: f64) {
    for (&cs, st) in c.iter().zip(state.iter_mut()) {
        for lane in 0..4 {
            let [mut x1, mut x2, mut y1, mut y2] =
                [st[0][lane], st[1][lane], st[2][lane], st[3][lane]];
            let mut d = dither;
            for frame in buf.as_chunks_mut::<4>().0 {
                let x = frame[lane];
                let y = cs * (x + y2) - x2 + d;
                x2 = x1;
                x1 = x;
                y2 = y1;
                y1 = y;
                frame[lane] = y;
                d = -d;
            }
            st[0][lane] = x1;
            st[1][lane] = x2;
            st[2][lane] = y1;
            st[3][lane] = y2;
        }
    }
}
