#import "../template.typ": *

= The linear-phase engine <ch:fir>

== Windowed Hilbert kernel

Truncate $h$ (@prop:hilbert-ir) to $abs(n) <= D$, shift by $D$ and apply a Kaiser window $w_beta$
of length $N = 2D + 1$: $h_N [n] = w_beta [n] h[n - D]$, $0 <= n < N$.

#lemma(title: [Type-III structure])[
$h_N$ is antisymmetric, $h_N [D + k] = -h_N [D - k]$, so
$H_N (omega) = -j e^(-j omega D) A(omega)$ with real amplitude
$A(omega) = 2 sum_(k=1)^D h_N [D + k] sin(omega k)$. Consequently (i) the phase is exactly
$-pi\/2 - omega D$ where $A > 0$; (ii) $A(0) = A(pi) = 0$; (iii) only odd $k$ contribute, so
$A(pi - omega) = A(omega)$ and half of the taps are zero.
] <lem:type3>

#proof[Pair the taps $D plus.minus k$:
$h_N [D+k](e^(-j omega(D+k)) - e^(-j omega(D-k))) = -2 j e^(-j omega D) h_N [D+k] sin(omega k)$.
(ii) $sin 0 = sin(k pi) = 0$; (iii) $sin((pi - omega) k) = sin(omega k)$ for odd $k$.]

In the implementation the window is computed from exact integer ratios, so $w_beta [i]$ and
$w_beta [N - 1 - i]$ are bit-identical, and $2\/(pi k)$ and $2\/(pi (-k))$ are exact negatives:
the kernel is antisymmetric to the last bit.

== Kaiser design and the calibrated length rule <sec:fir-length>

For a tolerance of $delta$ dB the design target is $abs(A - 1) <= delta_"lin" = 1 - 10^(-delta\/20)$
on $[f_e, f_s\/2 - f_e]$. Kaiser's rule gives the window parameter from
$A_delta = -20 log_10 delta_"lin"$:
$ beta = cases(0.1102 (A_delta - 8.7) & A_delta > 50, 0.5842 (A_delta - 21)^(0.4) + 0.07886 (A_delta - 21) & 21 <= A_delta <= 50, 0 & A_delta < 21.) $
The transition width of the windowed kernel scales as $1\/N$, so the length needed for a given
edge scales as $f_s\/f_e$: $D = ceil(c_delta f_s \/ f_e)$.

#decision[The constants $c_delta$ are *calibrated*, not taken from the original Table 1 (which
was verified only at 48 kHz / 20 Hz, and whose 1 dB constant fails at other sample rates).
@alg:calibrate raises each constant from its reference value until every design on a dense grid
meets the tolerance with a 0.5 % margin; the margin covers edges between grid points, and the
test suite re-checks random off-grid edges without it.]

#algorithm(title: [Length calibration, `orthogon-tools calibrate-fir`])[
For each tolerance $delta$: start from $c = ceil(10^4 D_"ref" \/ 2400) \/ 10^4$, where $D_"ref"$ is
the reference length at 48 kHz / 20 Hz. For each $f_s in {44.1, 48, 88.2, 96, 176.4, 192}$ kHz
and each $f_e in {5, 5.5, ..., 60}$ Hz, design $h_N$ with $D = ceil(c f_s\/f_e)$ and evaluate
$e = max abs(A - 1)$ over $[f_e, f_s\/4]$ (sufficient by @lem:type3 (iii)): first on an FFT grid
of at least $32 N$ points, then refining every local maximum above half the grid maximum by direct
summation on a 64-point sub-grid of $plus.minus 1$ bin. If any design has $e > 0.995 delta_"lin"$,
increase $c$ by $10^(-4)$ and repeat.
] <alg:calibrate>

#figure(
  table(
    columns: 6,
    align: (center,) * 6,
    table.hline(),
    [tolerance $delta$ (dB)], [Kaiser $beta$], [$c_delta$], [$N$ at 48 kHz, $f_e = 20$ Hz],
    [reference $N$], [$D\/f_s$ (ms)],
    table.hline(stroke: 0.5pt),
    [1], [0.000], [0.6510], [3127], [3123], [32.6],
    [0.5], [1.341], [1.1012], [5287], [5279], [55.1],
    [0.1], [3.255], [1.2241], [5877], [5871], [61.2],
    [0.01], [5.519], [1.8125], [8701], [8695], [90.6],
    table.hline(),
  ),
  caption: [Calibrated FIR length rule $D = ceil(c_delta f_s \/ f_e)$, $N = 2D + 1$. The
  reported latency adds the block length $B$ (@sec:upols).],
) <tab:fir>

#decision[The plug-in fixes the tolerance at $delta = 0.1$ dB; its one structural control, "Low
reach", sets $f_e$ continuously from 5 to 60 Hz (default 20 Hz: 66.5 ms at 48 kHz). At equal
latency, $0.1$ dB gives the lowest frequency above which the realised amplitude stays within
$0.5$ dB and within 1 dB of 1, at every latency compared (40, 66.5 and 125 ms at 48 kHz): within
1 dB down to 12.6, 7.1 and 3.6 Hz, against 16.9, 9.5 and 4.8 Hz at $0.5$ dB and 16.8, 9.4 and
4.8 Hz at $0.01$ dB. A looser tolerance moves only the $-3$ dB point lower, by letting the ripple
above $f_e$ grow to the tolerance. (The DSP core keeps all four calibrated tolerances.)]

=== Effect of amplitude error

Replacing $cal(H)$ by $cal(H)_N$ scales $g_S$ by $A(omega)$: the effective width
$theta_"eff"$ satisfies $tan(theta_"eff"\/2) = A(omega) tan(theta\/2)$. The error changes only the local width; by
@thm:fir-exact it never creates a level difference and never touches the mono fold-down. Below
$f_e$ the processor narrows smoothly to mono at DC (@fig:fir-amplitude). The windowed design
overshoots slightly just below $f_e$ (about $A = 1.023$ at 0.1 dB), i.e. $rho >= -0.023$ in a narrow
region, which is negligible. Within the band, the in-band level of the side path deviates from
the ideal law by up to $10 log_10 ((1 + A^2)\/2) approx 4.34 (A - 1)$ dB at $theta = 90 degree$,
so level measurements of this engine are compared with the law evaluated with the realised
kernel amplitudes (@ch:verification).

#figure(
  image("../figures/fir_amplitude.svg", width: 100%),
  caption: [(a) Amplitude $A(omega)$ of three calibrated designs near DC (fe = 20 Hz dotted).
  (b) Effective width $2 arctan A(omega)$ at $theta = 90 degree$, $lambda = 0$.],
) <fig:fir-amplitude>

== Engine equations and exactness

With pure delay $z^(-D)$, the Hilbert kernel $h$, source $x$, input side $S_"in"$ and
sample-wise gains, the engine computes
$ M &= g_M (cos phi_0 thin z^(-D) x + sin phi_0 thin h * x), \
  S &= sigma g_S (cos phi_0 thin h * x - sin phi_0 thin z^(-D) x) + kappa (cos phi_0 thin z^(-D) S_"in" + sin phi_0 thin h * S_"in"). $ <eq:fir-ms>
These follow from @eq:law with $cal(P)_"ref" = z^(-D)$, $cal(R)_(phi_0) = cos phi_0 cal(I) + sin phi_0 cal(H)$,
$cal(H) -> h$ and $cal(H) h approx -z^(-D)$ (since $cal(H)^2 = -cal(I)$). The engine needs $h * x$,
and $h * S_"in"$ only when $kappa sin phi_0 != 0$.

#theorem(title: [Exactness by symmetry])[
Let $phi_0 = 0$ and $kappa = 0$. Whatever the design error in $h$, as long as $h$ is
antisymmetric about $D$:
(i) $op("ILD")(omega) = 0$ at every frequency, for every input and parameter value;
(ii) the mono fold-down equals $g_M x[n - D]$; for $lambda = 0$ it is exactly $x[n - D]$, also
under arbitrary automation of $theta$, $sigma$ and $kappa$.
] <thm:fir-exact>

#proof[The antisymmetric kernel has response $-j e^(-j omega D) A(omega)$ with $A$ real
(@lem:type3). Hence $M = g_M e^(-j omega D) X$ and $S = -j sigma g_S e^(-j omega D) A X$, so
$M overline(S)$ is purely imaginary and $op("ILD") = 0$ by @thm:characterisation. (ii) follows
from @eq:fir-ms and @prop:automation (the $kappa$ term belongs to $S$).]

#remark[For $phi_0 != 0$, quadrature is exact where $A = 1$, i.e. above $f_e$ up to the design
tolerance. Below $f_e$ the Hilbert terms vanish and the mono magnitude tends to
$g_M abs(cos phi_0)$: a rotation cannot be realised where the Hilbert kernel does not reach.]

== A time–frequency bound

The latency of this engine is not an artefact of the design method: every realisation of
accurate quadrature down to $f_e$ pays a delay or a dispersion of order $1\/f_e$.

#proposition(title: [No free lunch])[
Let $U$, $V$ be stable real-coefficient rational filters that do not vanish on $[0, omega_e]$. If
$abs(arg(V\/U)(omega_e) + pi\/2) <= epsilon$ (mod $pi$), then
$ sup_(0 <= omega <= omega_e) abs(tau_V (omega) - tau_U (omega)) >= (pi\/2 - epsilon)/omega_e " samples" = (1/4 - epsilon/(2 pi)) 1/f_e " seconds". $
] <prop:uncertainty>

#proof[Real coefficients make $U(1)$, $V(1)$ real, so $arg(V\/U)(0) in {0, pi}$. A continuous
branch $theta.alt = arg V - arg U$ exists because neither filter vanishes, and
$theta.alt(omega_e) - theta.alt(0) = -integral_0^(omega_e) (tau_V - tau_U) dif omega$ has modulus at
least $pi\/2 - epsilon$; bound the integral by $omega_e$ times the supremum.]

At $f_e = 10$ Hz the bound is about 25 ms: a recursive (zero-latency) all-pass pair must disperse
the mid path by that much (@app:alternatives). The linear-phase engine avoids the hypothesis (its
Hilbert kernel vanishes at DC) and pays with a pure delay of the same order, $c_delta\/f_e$.

== Partitioned convolution and latency <sec:upols>

The engine convolves with uniformly partitioned overlap-save (UPOLS) at block length $B = 256$.

#proposition(title: [Uniformly partitioned overlap-save])[
Split a kernel $g$ of length $N$ into $P = ceil(N\/B)$ segments $g_p [m] = g[p B + m]$,
$0 <= m < B$, and let $G_p$ be the $2B$-point DFT of $g_p$ zero-padded. Let $X_k$ be the $2B$-point
DFT of input blocks $k - 1$ and $k$ (samples $[(k-1)B, (k+1)B)$). Then the last $B$ samples of
$"IDFT"_(2B) (sum_(p=0)^(P-1) X_(k-p) G_p)$ are $(g * x)[n]$ for $n in [k B, (k+1) B)$.
] <prop:upols>

#proof[By linearity it suffices to treat one segment. The $2B$-point circular convolution of
the window ending at block $k - p$ with $g_p$ (support $B$) equals the linear convolution on its
last $B$ samples, since those outputs only reach back $B - 1$ samples into the window. These
outputs are $sum_m g_p [m] x[t - m]$ for $t in [(k - p)B, (k - p + 1)B)$, i.e. the contribution of
taps $[p B, (p+1) B)$ to $(g * x)[t + p B]$; summing over $p$ gives $g * x$ on block $k$.]

*Shared delay lines.* The input spectra $X_k$ are kept in a frequency-domain delay line (FDL),
one row per block, sized for the longest kernel allowed at the sample rate (the lowest Low reach,
$f_e = 5$ Hz, at the fixed tolerance $delta = 0.1$ dB). Every kernel and every parameter set reads
the same FDL, so the forward transform is computed once per block. The engine keeps two FDLs, for
the input mid $M_"in"$ (the source $x$) and the input side $S_"in"$.

*Latency.* The output of block $k$ is available once block $k$ has been read, and is emitted
during block $k + 1$: the convolution path has a delay of exactly $B$ samples, and the mid path
is a delay line of exactly $D + B$ samples. The latency reported to the host is
$ D_"tot" = D + B, $
$61.2 + 5.3 = 66.5$ ms at the defaults (48 kHz, $f_e = 20$ Hz, $0.1$ dB).

*Lazy evaluation.* Each convolution output of the current block is computed on its first use,
and only if its gain is non-zero somewhere in the chunk being rendered (e.g. with $phi_0 = 0$
and $kappa = 0$ only $h * x$ is needed, and at width 0 none). The FDLs change only at block boundaries, so a
deferred evaluation gives exactly the same result as an eager one; a gain that becomes non-zero
in the middle of a block triggers the evaluation at that moment.

#decision[The convolver is our own (≈300 lines on `realfft`). Third-party partitioned
convolvers were evaluated: `fft-convolver` (f32/f64, MIT, real-time safe, with a two-stage
variant) resets its input history whenever the impulse response changes, so every kernel
crossfade would produce up to 0.7 s of wrong side signal unless the new convolver were first
replayed from a stored input history; it also needs one convolver per kernel and input, all
running continuously. `rt-fft-convolver` is f32-only in its partitioned engines. The own
convolver shares the FDLs between the two inputs and kernel sets, crossfades kernel sets without
priming, and skips unused convolutions. Partitioning is uniform for simplicity; its worst-case cost is reported in
@ch:performance.]

== SIMD data layout

The hot loop is the complex multiply-accumulate $"acc" += X_(k-p) G_p$ over $B + 1$ bins and $P$
partitions. Spectra are stored _split_ — separate real and imaginary arrays — and padded to a
multiple of 8 bins, so the loop runs whole vectors of any native width (2, 4 or 8 lanes of
`f64`) with no remainder and no lane shuffles:
$ "acc"_"re" += x_"re" h_"re" - x_"im" h_"im", quad "acc"_"im" += x_"re" h_"im" + x_"im" h_"re". $
The kernel is written once against the portable vector types of `fearless_simd`, which detects
the CPU once and dispatches to the best supported instruction set (SSE2 to AVX-512 on x86-64,
NEON on ARM). A plain scalar version is the correctness reference: the dispatched kernel and the
SSE2 baseline must agree with it to $10^(-14)$ per bin for inputs in $[-1, 1)$. The FFTs are
`realfft`/`rustfft`, which dispatch their own SIMD.
