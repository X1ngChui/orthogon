#import "../template.typ": *

= Numerical precision <ch:precision>

== Precision boundaries

All processing is in `f64`; samples are converted from and to `f32` only at the host interface.
Coefficients, kernels, spectra and all state variables are `f64`.

== Exactness of the mono fold-down in single precision

With $lambda = 0$ and $phi_0 = 0$ the engine computes $M = 1 dot x_d + 0 dot (dots)$ with $x_d$ read
from a delay line: in `f64` this is exactly the delayed input (the input is `f32`, so even the mid
$1/2 (L_"in" + R_"in")$ of two `f32` values is exact in `f64` unless their exponents differ by more than
29). The outputs $L = M + S$ and $R = M - S$ are rounded to `f32` independently, with
$abs("fl"(L) - L) <= u abs(L)$, $u = 2^(-24)$. Hence
$ abs(1/2 ("fl"(L) + "fl"(R)) - M) <= u/2 (abs(L) + abs(R)) <= u max(abs(L), abs(R)). $
For the test signals $max abs(L) <= 4 max abs(x)$, so the error is below $2^(-22) max abs(x)$, the
criterion of verification row 1; the measured worst case is about $4 times 10^(-8)$ (@ch:verification).

== Convolution error

In `f64`, a partitioned FFT convolution has a relative error of order $epsilon_"f64" log_2 (2B)$
per transform plus the accumulation over $P$ partitions, about $10^(-14)$ relative to the signal
energy for the kernels used here: some 150 dB below the `f32` output quantisation. The level
difference measured on impulse responses, which is exactly zero in exact arithmetic
(@thm:fir-exact), is $2 times 10^(-14)$ dB at worst.

== Denormals

*Linear-phase engine.* The engine has no recursion, so nothing decays towards the subnormal
range. Inputs are `f32` widened to `f64`, so every non-zero input is at least
$1.4 times 10^(-45)$ in magnitude, some 260 decades above the `f64` normal limit
($2.2 times 10^(-308)$); products with the kernels' spectra and their sums stay far above that limit
or are exactly zero. Verification row 11 scans 60 s of output after a burst and finds no subnormal
value, and the output decays to exact zero once the kernel span has passed.

*Zero-latency engine.* Recursive sections decay exponentially after silence and would enter the
subnormal range; they carry an alternating $plus.minus 10^(-30)$ dither, which keeps the state normal
independently of the host's flush-to-zero setting (@ch:iir).
