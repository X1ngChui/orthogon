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

=== Effect of amplitude error

Replacing $cal(H)$ by $cal(H)_N$ scales $g_S$ by $A(omega)$:
$tan(Theta_"eff"\/2) = A(omega) tan(Theta\/2)$. The error changes only the local width; by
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

== Focus kernels <sec:focus-kernels>

Two zero-phase kernels of length $N$ realise the normalised profile: $a$ with amplitude
$alpha_a approx tilde(W)$ and $b$ with $-j op("sgn")(omega) A_b$, $A_b approx tilde(W)$. They are
designed by frequency sampling: sample $tilde(W)$ on an FFT grid of size
$L_f = 2^(ceil(log_2 8N))$ (with $tilde(W)(0) = 0$ when $f_L$ is on, and the $b$ spectrum zero at
DC and Nyquist), inverse-transform, centre circularly at $D$, and apply $w_beta$:
$ a = w_beta dot ("IDFT"{tilde(W)} "centred"), quad b = w_beta dot ("IDFT"{-j op("sgn")(omega) tilde(W)} "centred"). $
The centred IDFTs are symmetric resp. antisymmetric up to rounding; the implementation then
symmetrises the taps exactly ($a[D plus.minus k] <- (a[D+k] + a[D-k])\/2$, and likewise for $b$
with a sign), which removes only $O(epsilon)$ asymmetry and makes @thm:fir-exact hold bit for
bit. For 30–250 Hz, 24 dB/oct, $N = 5871$ at 48 kHz the approximation error is
$max abs(alpha_a - tilde(W)) approx max abs(A_b - tilde(W)) approx 0.023$, at the 30 Hz edge where
the profile is steepest.

== Engine equations and exactness

With pure delay $z^(-D)$, kernels $h$, $a$, $b$, source $x$, input side $S_"in"$ and
sample-wise gains, the engine computes
$ M &= cos phi_0 (z^(-D) x + (g_M - 1) a * x) + sin phi_0 (h * x + (g_M - 1) b * x), \
  S &= sigma g_S (cos phi_0 thin b * x - sin phi_0 thin a * x) + kappa (cos phi_0 thin z^(-D) S_"in" + sin phi_0 thin h * S_"in"). $ <eq:fir-ms>
These follow from @eq:law with $cal(P)_"ref" = z^(-D)$, $cal(H) tilde(cal(W)) -> b$,
$tilde(cal(W)) -> a$, $cal(H) -> h$ and $cal(H) b approx -a$ (since $cal(H)^2 = -cal(I)$). With the
focus off, $a = delta[n - D]$ and $b = h$, and the engine needs only $h * x$ (and $h * S_"in"$
when $kappa sin phi_0 != 0$).

#theorem(title: [Exactness by symmetry])[
Let $phi_0 = 0$ and $kappa = 0$. Whatever the design errors in $a$, $b$, $h$, as long as $a$
is symmetric and $b$ antisymmetric about $D$:
(i) $op("ILD")(omega) = 0$ at every frequency, for every input and parameter value;
(ii) the mono fold-down equals $x[n - D] + (g_M - 1)(a * x)[n]$; for $lambda = 0$ it is
exactly $x[n - D]$, also under arbitrary automation of $theta$, $sigma$ and $kappa$.
] <thm:fir-exact>

#proof[A symmetric kernel has response $e^(-j omega D) alpha(omega)$ and an antisymmetric one
$-j e^(-j omega D) beta(omega)$ with $alpha$, $beta$ real (@lem:type3). Hence
$M = e^(-j omega D)(1 + (g_M - 1) alpha_a) X$ and $S = -j sigma g_S e^(-j omega D) beta_b X$, so
$M overline(S)$ is purely imaginary and $op("ILD") = 0$ by @thm:characterisation. (ii) follows
from @eq:fir-ms and @prop:automation (the $kappa$ term belongs to $S$).]

#remark[For $phi_0 != 0$, quadrature is exact where $A_h = 1$ and $A_b = alpha_a$, i.e. above
$f_e$ up to the design tolerances. Below $f_e$ the Hilbert terms vanish and the mono magnitude
tends to $abs(cos phi_0)$: a rotation cannot be realised where the Hilbert kernel does not reach.]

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
one row per block, sized for the longest kernel allowed at the sample rate
($f_e = 5$ Hz, $delta = 0.01$ dB). Every kernel and every parameter set reads the same FDL, so
the forward transform is computed once per block. The engine keeps two FDLs, for the input mid
$M_"in"$ and the input side $S_"in"$; a source of Left ($M_"in" + S_"in"$) or Right
($M_"in" - S_"in"$) is formed inside the multiply-accumulate by linearity, so changing the
source needs no new history.

*Latency.* The output of block $k$ is available once block $k$ has been read, and is emitted
during block $k + 1$: the convolution path has a delay of exactly $B$ samples, and the mid path
is a delay line of exactly $D + B$ samples. The latency reported to the host is
$ D_"tot" = D + B, $
$61.2 + 5.3 = 66.5$ ms at the defaults (48 kHz, $f_e = 20$ Hz, $0.1$ dB).

*Lazy evaluation.* Each convolution output of the current block is computed on its first use,
and only if its gain is non-zero somewhere in the chunk being rendered (e.g. focus on,
$lambda = 0$, $phi_0 = 0$ needs only $b * x$). The FDLs change only at block boundaries, so a
deferred evaluation gives exactly the same result as an eager one; a gain that becomes non-zero
in the middle of a block triggers the evaluation at that moment.

#decision[The convolver is our own (≈300 lines on `realfft`). Third-party partitioned
convolvers were evaluated: `fft-convolver` (f32/f64, MIT, real-time safe, with a two-stage
variant) resets its input history whenever the impulse response changes, so every kernel
crossfade would produce up to 0.7 s of wrong side signal unless the new convolver were first
replayed from a stored input history; it also needs one convolver per kernel and input, all
running continuously. `rt-fft-convolver` is f32-only in its partitioned engines. The own
convolver shares the FDLs between kernels, crossfades kernel sets without priming, and skips
unused kernels. Partitioning is uniform for simplicity; its worst-case cost is reported in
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
