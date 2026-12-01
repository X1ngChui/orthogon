#import "../template.typ": *

= The zero-latency engine <ch:iir>

The zero-latency engine trades the linear-phase engine's exactness for zero latency: its
quadrature error is bounded by $epsilon$ (0.1° with the automatic order) instead of zero, and its
mono fold-down is a dispersive all-pass instead of a delay. Its theory comes first; its
implementation and the measured figures close the chapter (@sec:iir-impl).

== Polyphase all-pass quadrature pair

Let $cal(A)_c (z) = (c - z^(-2))\/(1 - c z^(-2))$, $0 <= c < 1$: a stable all-pass with poles at
$plus.minus sqrt(c)$, implemented as $y[n] = c(x[n] + y[n-2]) - x[n-2]$. Given ascending
coefficients $c_((1)) < dots < c_((n))$, define
$ U(z) = product_(i "odd") cal(A)_(c_((i))) (z), quad V(z) = z^(-1) product_(i "even") cal(A)_(c_((i))) (z). $
The design goal is $arg(V\/U)(omega) approx -pi\/2$ on $[Delta, pi - Delta]$, $Delta = 2 pi f_e\/f_s$,
i.e. $V approx cal(H) U$.

#proposition(title: [Half-band origin and error bound])[
Let $A_0 (w) = product_(i "odd") (c_((i)) + w^(-1))\/(1 + c_((i)) w^(-1))$, $A_1$ likewise over even
$i$, and $F(z) = 1/2 [A_0 (z^2) + z^(-1) A_1 (z^2)]$ the corresponding half-band low-pass. With
$Phi(psi) = arg A_0 (e^(j 2 psi)) - arg(e^(-j psi) A_1 (e^(j 2 psi)))$:
(i) $arg(V\/U)(omega) = -pi\/2 - Phi(omega - pi\/2)$;
(ii) $abs(F(e^(j psi)))^2 + abs(F(e^(j(psi + pi))))^2 = 1$;
(iii) if $abs(F) <= delta_s$ on $[pi\/2 + Delta, pi]$, the quadrature error on $[Delta, pi - Delta]$
is at most $2 arcsin delta_s$.
] <prop:iir-bound>

#proof[(i) With $psi = omega - pi\/2$, $e^(j 2 psi) = -e^(j 2 omega)$, and substituting
$w^(-1) = -z^(-2)$ turns $(c + w^(-1))\/(1 + c w^(-1))$ into $cal(A)_c (z)$; so
$U = A_0 (e^(j 2 psi))$ and $V = e^(-j pi\/2) e^(-j psi) A_1 (e^(j 2 psi))$.
(ii) In $abs(F(z))^2 + abs(F(-z))^2$ the cross terms cancel, leaving
$1/2 (abs(A_0)^2 + abs(A_1)^2) = 1$. (iii) $abs(F(e^(j psi))) = abs(cos(Phi\/2))$; on the passband
$psi + pi$ lies in the stopband, so by (ii) $sin^2(Phi\/2) <= delta_s^2$.]

== Elliptic design: closed-form coefficients

The optimal (equiripple) pair comes from a bireciprocal elliptic half-band filter of order
$2n + 1$ with passband edge $pi\/2 - Delta$.

#proposition(title: [Coefficients and quadrature ripple])[
Let $t = tan(pi f_e \/ f_s)$, $k = ((1 - t)\/(1 + t))^2 = tan^2(pi\/4 - pi f_e\/f_s)$, $k' = sqrt(1 - k^2)$
and $q = exp(-pi K(k')\/K(k))$ (elliptic nome; $K$ the complete elliptic integral of the first
kind). For $i = 1, dots, n$,
$ w_i = (2 q^(1\/4) sum_(m>=0) (-1)^m q^(m(m+1)) sin((2m+1) i pi\/(2n+1)))/(1 + 2 sum_(m>=1) (-1)^m q^(m^2) cos(2 m i pi\/(2n+1))), quad
  x_i = sqrt((1 - k w_i^2)(1 - w_i^2\/k))/(1 + w_i^2), quad c_i = (1 - x_i)/(1 + x_i). $
The pair built from the sorted $c_i$ has equiripple quadrature error on $[f_e, f_s\/2 - f_e]$ with
$ epsilon = 2 arcsin sqrt(k_1 \/ (1 + k_1)) approx 4 q^((2n+1)\/4), quad k_1 = (theta.alt_2 (q^(2n+1)) \/ theta.alt_3 (q^(2n+1)))^2. $ <eq:ripple>
] <prop:iir-ripple>

The statement follows from the degree equation of elliptic filters and bireciprocity
($epsilon_p epsilon_s = 1$, so $k_1 = epsilon_p^2$ and $delta_s^2 = k_1\/(1+k_1)$; @prop:iir-bound
(iii) holds with equality for the equiripple design). It agrees with the measured maximum
phase error to six significant digits.

*Numerical evaluation.* $k$ is close to 1 when $f_e \/ f_s$ is small, so $k'$ must not be formed
as $sqrt(1 - k^2)$ from a rounded $k$. With $t = tan(pi f_e\/f_s)$,
$ 1 - k = (4 t)/(1 + t)^2 quad "exactly", quad k'^2 = (1 - k)(1 + k), $
which keeps full relative precision. $K$ is computed with the arithmetic–geometric mean,
$K(k) = pi \/ (2 op("AGM")(1, k'))$, in `f64`; the theta series are summed until
$abs("term") < 10^(-30)$ (a few terms).

#decision[The IIR order is chosen automatically as the least $n$ with $epsilon <= 0.1 degree$
(manual override 6–16). A fixed $n = 12$ gives $epsilon = 0.105 degree$ at 48 kHz but
$0.194 degree$ at 96 kHz, which would violate the $plus.minus 0.01$ dB per-channel level criterion
(@ch:verification) at high sample rates.]

#figure(
  table(
    columns: 9,
    align: center,
    table.hline(),
    [], table.cell(colspan: 4)[$f_e = 10$ Hz], table.cell(colspan: 4)[$f_e = 20$ Hz],
    [$f_s$], [$1 degree$], [$0.5 degree$], [$0.2 degree$], [$0.1 degree$], [$1 degree$], [$0.5 degree$], [$0.2 degree$], [$0.1 degree$],
    table.hline(stroke: 0.5pt),
    [44.1 kHz], [9], [10], [11], [12], [8], [9], [10], [11],
    [48 kHz], [9], [10], [11], [13], [8], [9], [10], [11],
    [96 kHz], [10], [11], [12], [14], [9], [10], [11], [13],
    [192 kHz], [10], [12], [13], [15], [10], [11], [12], [14],
    table.hline(),
  ),
  caption: [Least number of coefficients $n$ for a target quadrature error. Each coefficient is
  one section; the pair costs $n$ multiplies per sample.],
) <tab:iir-order>

== Consequences of the quadrature error

In this engine $M$ passes through $U$ and $S$ through $V$, so
$S\/M = -j e^(-j e(omega)) sigma tan(Theta\/2)$ with $abs(e(omega)) <= epsilon$ on $[f_e, f_s\/2 - f_e]$.

#proposition(title: [Level-difference bound])[
If $S\/M = r e^(j(-pi\/2 + beta))$ with $r >= 0$ and $abs(beta) <= epsilon < pi\/2$, then
$ abs(op("ILD")) = 10 log_10 (1 + r^2 + 2 r abs(sin beta))/(1 + r^2 - 2 r abs(sin beta)) <= 10 log_10 (1 + sin epsilon)/(1 - sin epsilon) " dB". $
The mono fold-down and $rho$ do not depend on $beta$. Each channel's level deviates from the
ideal by at most half the bound.
] <prop:ild>

#proof[$abs(M plus.minus S)^2 = abs(M)^2 (1 + r^2 plus.minus 2 r sin beta)$. With $u = 2r\/(1 + r^2) in [0, 1]$
the ratio is $(1 + u abs(sin beta))\/(1 - u abs(sin beta))$, maximal at $u = 1$. The fold-down is $M$
itself; $rho$ depends only on $abs(M)$, $abs(S)$. The channel levels are $abs(M)^2 (1 + r^2 plus.minus 2 r sin beta)$,
symmetric about the ideal in the logarithmic sense to first order.]

At $epsilon = 0.1 degree$ the bound is $0.0152$ dB; each channel is within $0.0076$ dB of the law.

== Dispersion and a time–frequency bound

The engine has no latency, but its reference path $U$ is a dispersive all-pass: at 48 kHz,
$f_e = 10$ Hz, $n = 12$ its group delay is 15.1 ms at 20 Hz, 10.8 ms at 30 Hz and 3.7 ms at 100 Hz.
The complete mid path also contains the infrasonic guard's all-pass (and the focus all-passes):
with the automatic order ($n = 13$) it delays 20 Hz by 29.6 ms, 30 Hz by 17.2 ms and 100 Hz by
4.4 ms with the focus band off, and by 49.6, 34.0 and 7.9 ms with a 30–250 Hz band
(@fig:iir b). Companion tracks in reference mode receive exactly the same all-pass.

#proposition(title: [No free lunch])[
Let $U$, $V$ be stable real-coefficient rational filters that do not vanish on $[0, omega_e]$. If
$abs(arg(V\/U)(omega_e) + pi\/2) <= epsilon$ (mod $pi$), then
$ sup_(0 <= omega <= omega_e) abs(tau_V (omega) - tau_U (omega)) >= (pi\/2 - epsilon)/omega_e " samples" = (1/4 - epsilon/(2 pi)) 1/f_e " seconds". $
] <prop:uncertainty>

#proof[Real coefficients make $U(1)$, $V(1)$ real, so $arg(V\/U)(0) in {0, pi}$. A continuous
branch $theta.alt = arg V - arg U$ exists because neither filter vanishes, and
$theta.alt(omega_e) - theta.alt(0) = -integral_0^(omega_e) (tau_V - tau_U) dif omega$ has modulus at
least $pi\/2 - epsilon$; bound the integral by $omega_e$ times the supremum.]

At $f_e = 10$ Hz the bound is about 25 ms. The linear-phase engine avoids the hypothesis (its
Hilbert kernel vanishes at DC) and pays with a pure delay of the same order, $c_delta\/f_e$.
_Either way, accurate quadrature down to $f_e$ costs time of order $1\/f_e$._

== Focus band without breaking quadrature

A naive focus band applies a causal band-pass $G$ to the side path only; $arg G$ then adds to the
quadrature error and approaches $plus.minus 90 degree$ near the edges, where the side becomes in
phase with the mid: a fourth-order Butterworth band-pass produces level differences above 30 dB.

#theorem(title: [Quadrature with a Linkwitz–Riley focus])[
Let $Q = s_p "HP"_L "LP"_H \/ W_max$ ($s_p = -1$ for $p = 1$, $+1$ for $p = 2$) and
$cal(P)_(L H) = cal(P)_L cal(P)_H$, so that $Q = tilde(W) cal(P)_(L H)$ (@lem:lr). Define
$ M = U (cal(P)_(L H) + (g_M - 1) Q) x, quad S = sigma g_S V Q x. $
Then $M = U cal(P)_(L H) (1 + (g_M - 1) tilde(W)) x$ and $S\/M = sigma tan(Theta\/2) V\/U$: at every
frequency the quadrature error of the processor equals that of the pair. Consequently the bound of
@prop:ild holds on $[f_e, f_s\/2 - f_e]$, the mono magnitude is exactly
$1 + (g_M - 1) tilde(W) in [g_M, 1]$, and for $lambda = 0$ the fold-down is the all-pass
$U cal(P)_(L H) x$.
] <thm:lr-focus>

#proof[By @lem:lr, $s_p "HP"_L = W_L cal(P)_L$ and $"LP"_H = W_H cal(P)_H$ with real
$W_L, W_H >= 0$, so $Q = tilde(W) cal(P)_(L H)$. Substitute and divide.]

#decision[The original specification stated that the level-difference bound then holds
_globally_. It does not: below $f_e$ the pair's error grows towards $90 degree$, and the focus
profile only attenuates its effect. At 48 kHz, $n = 12$, $theta = 90 degree$, $f_H = 250$ Hz, the
measured maximum on $[5 "Hz", f_s\/2 - f_e]$ is 0.07–0.16 dB for 12 dB/oct slopes (bound
0.005–0.016 dB), and 0.0089 dB against a bound of 0.0077 dB for 24 dB/oct with $f_e = 20$,
$f_L = 40$ Hz; 24 dB/oct with $f_e <= 15$ Hz stays within the bound. The bound is therefore
asserted on $[f_e, f_s\/2 - f_e]$, where @prop:iir-ripple applies, and below $f_e$ the measured
values are recorded but not failed.]

== The infrasonic guard

Without a low focus edge, nothing attenuates the pair's error below $f_e$. Near DC both $U$ and
$V$ become real, $(V\/U)(1) = plus.minus 1$, so the side is in phase with the mid and the low end is
_panned_: at 48 kHz, $f_e = 10$ Hz, $n = 12$, $theta = 90 degree$, $lambda = 0$ the level difference
is 1.3 dB at 5 Hz, 6.8 dB at 2 Hz and 32 dB at 0.1 Hz; a DC offset is doubled in one channel and
removed from the other. The mono fold-down is unaffected, and the linear-phase engine instead
narrows to mono below $f_e$ (@fig:fir-amplitude).

#decision[The zero-latency engine always applies a fourth-order Linkwitz–Riley high-pass at
$f_e$ to the side signal, with the matching all-pass in the mid path. It is one more factor of the
profile, $tilde(W) = W_"guard" W_L W_H \/ W_max$, so @thm:lr-focus applies unchanged. Because
$ln W$ remains a sum of concave functions of $u = ln tan(omega\/2)$, the profile is unimodal and
its peak $W_max$ is found by golden-section search at design time. At 48 kHz, $f_e = 10$ Hz with
the focus band off, the measured maximum level difference is 0.17 dB (at 5.8 Hz) and the width at
40 Hz is $89.8 degree$; the guard adds 13 ms of group delay at 20 Hz and 5.5 ms at 30 Hz to the mid
path. The read-outs and the dispersion figures include it.]

== Rotation, reference mode and precision

The common rotation is realised by running the pair on both the mid source
$M_0 = (cal(P)_(L H) + (g_M - 1) Q) x$ and the side source $Q x$:
$M = cos phi_0 U M_0 + sin phi_0 V M_0$, $S = sigma g_S (cos phi_0 V Q x - sin phi_0 U Q x)$. For
$phi_0 = 0$ one $U$ chain and one $V$ chain suffice. As in the linear-phase engine the rotation is
accurate only above $f_e$.

#proposition(title: [Reference mode])[
Let a companion track $k$ be processed by the reference path alone, channel by channel:
$k'_(L,R) = U cal(P)_(L H) cal(P)_"guard" k_(L,R)$. Then with $lambda = 0$, $phi_0 = 0$ the mono
fold-down of the mix is the same all-pass applied to the unprocessed mono mix, so the relative
phase of kick and sub is exactly as without the processor.
] <prop:reference>

#proof[Linearity and commutativity of LTI operators.]

#decision[Reference mode processes the left and right inputs independently, so a stereo
companion track stays stereo; for a mono track the result is identical to the original
specification's $(cal(P)_"ref" x, cal(P)_"ref" x)$. No rotation or widening is applied.]

*Precision.* The largest coefficient satisfies $1 - c_max = 8.5 times 10^(-4)$ (48 kHz,
$f_e = 10$ Hz), poles at radius $approx 0.99957$, closer still at higher sample rates. State
variables and coefficients are `f64`; single-precision coefficients would raise $epsilon$ only
from $0.1052 degree$ to $0.1058 degree$. Decaying recursions are kept out of the subnormal range
by an alternating $plus.minus 10^(-30)$ dither added to every section's output, independently of the
host's floating-point mode.

== Implementation <sec:iir-impl>

*Signal flow.* All filters are LTI, so the time-varying gains act on their outputs, exactly as in
the linear-phase engine:
$ M &= c (U P x + (g_M - 1) U Q x) + s (V P x + (g_M - 1) V Q x),   S &= sigma g_S (c V Q x - s U Q x) + kappa (c U P S_"in" + s V P S_"in"), $
with $c = cos phi_0$, $s = sin phi_0$, $P = cal(P)_L cal(P)_H cal(P)_"guard"$ and $Q = tilde(W) P$.
The engine filters the input mid and side through $P$ and $Q$ (four lanes), then each lane
through $U$ and through $V$: eight signals, from which every source (mid, left $=$ mid $+$ side,
right $=$ mid $-$ side), the reference monitor $(U P L_"in", U P R_"in")$ and the other monitor
modes follow by linearity. A change of source, monitor or gains therefore never restarts a
filter.

*Sections.* The quadrature pair is a cascade of the sections
$y[n] = c (x[n] + y[n-2]) - x[n-2]$ ($ceil(n\/2)$ in $U$, $floor(n\/2)$ and a $z^(-1)$ in $V$). The
profile is a cascade of six biquads in transposed direct form II — two per Linkwitz–Riley
edge and two for the guard, identities where an edge is off — and the all-pass $P$ of three. The
products are never expanded (the original specification measured all-pass errors of $10^(-5)$
for expanded fourth-order forms). The sign $s_p$ and the normalisation $1\/W_max$ are folded into
the first section of $Q$.

#decision[The low-pass numerators are taken from the rounded denominator,
$b_0 = (1 + a_1 + a_2)\/4$ (first order $(1 + a_1)\/2$), so the DC gain is exactly 1. At low
$f_c\/f_s$, $1 + a_1 + a_2 approx 4 tan^2(pi f_c\/f_s)$ is tiny, and the textbook $b_0$ leaves a
DC-gain error of order $epsilon_"mach" (f_s\/f_c)^2$, which breaks $"LP" + "HP" = cal(P)$ by as
much.]

*Vectorisation.* The recursions cannot be vectorised in time. The four lanes of each stage —
$P$ and $Q$ on mid and side, then the same four signals through $U$, then through $V$ — run side by
side in an `f64x4` of `fearless_simd`, which dispatches to the best instruction set at run time.
Each section processes a whole chunk before the next, so its state stays in registers. A plain
scalar version is the test reference.

*Coefficients.* @prop:iir-ripple is evaluated in `f64` with the arithmetic–geometric mean and
the theta series as described above; the coefficients agree with the original specification's
reference (scipy's elliptic integrals) to $4 times 10^(-14)$ (row 5 of the verification). The
automatic order is the least $n$ with $epsilon <= 0.1 degree$.

*Tail.* The reported tail is the time for the slowest pole of any section (radius $r$) to decay by
120 dB, $ln 10^(-6) \/ ln r$ samples: 0.73 s at 48 kHz, $f_e = 10$ Hz. The measured output after it
is at most $1.3 times 10^(-7)$ of the input peak (row 13).

*Output.* Output samples below $10^(-20)$ (−400 dBFS) are set to zero, so the dither never
reaches the host, where it could appear as subnormal `f32` values, and silence gives exactly zero
output once the response has decayed.

#decision[A new coefficient set (accuracy edge, order or focus band) starts with its filters at
rest. Crossfading to it at once would mix in the response to the missing input history, which
is comparable to the signal for hundreds of milliseconds at low frequencies. The new set
therefore first runs alongside the active one until its slowest pole has decayed by 80 dB, and is
then crossfaded in over 20 ms; a newer design arriving meanwhile replaces it. At 48 kHz the
warm-up lasts 0.23–0.96 s, depending on $f_e$, $n$ and the focus band. Against ideal fades between two
processors that ran with the old and the new design from the start, the measured residual is at
most $9.1 times 10^(-6)$ of the input peak (−101 dB; row 16 of the verification). Switching from
the linear-phase engine warms the new set up in the same way and then fades out and in (the
latency changes); switching back is immediate, because the linear-phase history is kept current
while the zero-latency engine runs.]

#figure(
  image("../figures/iir.svg", width: 100%),
  caption: [Zero-latency engine at 48 kHz, $f_e = 10$ Hz, automatic order. (a) Quadrature error:
  equiripple within $plus.minus epsilon$ on $[f_e, f_s\/2 - f_e]$. (b) Group delay of the mid path
  (pair, guard and focus all-passes). (c) Level difference at $theta = 90 degree$: a Butterworth
  band-pass on the side path only versus the Linkwitz–Riley focus with the matching all-pass in the
  mid path (@thm:lr-focus).],
) <fig:iir>
