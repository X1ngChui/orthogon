#import "../template.typ": *

= The focus profile <ch:focus>

The focus band restricts widening to a frequency range. Both engines use the same profile,
defined by Linkwitz–Riley magnitudes, because a Linkwitz–Riley band can be realised in the
zero-latency engine without breaking quadrature (@ch:iir).

== Linkwitz–Riley shape

#definition(title: [Focus shape])[
For edges $f_L$, $f_H$ (either may be off) and slope order $p in {1, 2}$ (12 or 24 dB/oct), with
$Omega_bullet (omega) = tan(omega\/2) \/ tan(omega_bullet \/ 2)$,
$ W_L = Omega_L^(2p)/(1 + Omega_L^(2p)), quad W_H = 1/(1 + Omega_H^(2p)), quad W = W_L W_H, $ <eq:focus-shape>
dropping the factor of a disabled edge. $W$ is real, even, and takes values in $[0, 1)$ when both
edges are on.
] <def:focus>

#lemma(title: [Linkwitz–Riley in-phase identities])[
Let $Xi(s) = s^2 + sqrt(2) s + 1$. The fourth-order pair $"LP" = 1\/Xi^2$, $"HP" = s^4\/Xi^2$
satisfies $"LP" + "HP" = cal(P) := Xi(-s)\/Xi(s)$ (all-pass), with
$"LP"\/cal(P) = 1\/(1 + Omega^4)$ and $"HP"\/cal(P) = Omega^4 \/ (1 + Omega^4)$ at $s = j Omega$.
For the second-order pair, $Xi = s + 1$, $"LP" = 1\/Xi^2$, $"HP" = s^2\/Xi^2$:
$cal(P) := "LP" - "HP" = (1 - s)\/(1 + s)$, $"LP"\/cal(P) = 1\/(1 + Omega^2)$ and
$-"HP"\/cal(P) = Omega^2\/(1 + Omega^2)$. All identities survive the bilinear transform with
$Omega = tan(omega\/2)\/tan(omega_c\/2)$.
] <lem:lr>

#proof[$Xi(s) Xi(-s) = (s^2 + 1)^2 - 2 s^2 = s^4 + 1$, so
$"LP" + "HP" = (1 + s^4)\/Xi(s)^2 = Xi(-s)\/Xi(s)$ and $"LP"\/cal(P) = 1\/(Xi(s) Xi(-s)) = 1\/(1 + s^4)$,
which is $1\/(1 + Omega^4)$ at $s = j Omega$; similarly for HP. Second order:
$(1 + s)(1 - s) = 1 - s^2$, so $"LP"\/cal(P) = 1\/(1 - s^2)$ and $-"HP"\/cal(P) = -s^2\/(1 - s^2)$,
i.e. $1\/(1 + Omega^2)$ and $Omega^2\/(1 + Omega^2)$ at $s = j Omega$. The bilinear transform is a
rational substitution mapping the imaginary axis onto the unit circle, so rational identities and
real-valuedness on the axis are preserved.]

#decision[For 12 dB/oct the in-phase high-pass is $-"HP"$: the zero-latency engine's focus
filter is $(-"HP"_L) dot "LP"_H$ for $p = 1$ and $"HP"_L dot "LP"_H$ for $p = 2$. (The original
specification wrote $"HP"_L "LP"_H$ for both.) Second-order sections are first-order
Butterworth pairs with the first-order all-pass $(1 - s)\/(1 + s)$, not the biquads used for
24 dB/oct.]

== Closed-form peak and normalisation

#proposition(title: [Peak of the focus shape])[
With both edges on, $W$ attains its maximum at the frequency $f^*$ with
$ tan(pi f^* \/ f_s) = sqrt(tan(pi f_L \/ f_s) tan(pi f_H \/ f_s)), $
the geometric mean of the edges in the warped domain, and
$ W_max = (R^p / (1 + R^p))^2, quad R = tan(pi f_H \/ f_s) / tan(pi f_L \/ f_s). $ <eq:wmax>
With one edge on, $sup W = 1$ (approached towards Nyquist or DC).
] <prop:focus-peak>

#proof[Let $u = ln tan(omega\/2)$ and $u_bullet = ln tan(omega_bullet\/2)$; $u$ is a strictly
increasing bijection from $(0, pi)$ onto $RR$. Then
$ln W = -ln(1 + e^(-2p(u - u_L))) - ln(1 + e^(2p(u - u_H)))$. Each term is the negative of a
softplus of an affine function of $u$, hence concave, and so is the sum. Its derivative is
$2p(1 - W_L) - 2p(1 - W_H)$, which vanishes iff $W_L = W_H$, i.e.
$e^(-2p(u - u_L)) = e^(2p(u - u_H))$, i.e. $u = (u_L + u_H)\/2$. A stationary point of a concave
function is its global maximum. There $u - u_L = u_H - u = 1/2 ln R$, so both factors equal
$1\/(1 + R^(-p))$. With one edge the remaining factor is monotone with limit 1.]

The normalised profile used by the law (@def:law) is
$ tilde(W) = W / W_max in [0, 1], quad tilde(W)(f^*) = 1. $ <eq:wtilde>
Because the normalisation is a positive real constant, it can be folded into the focus filter of
either engine without affecting any phase relation: quadrature, the exactness theorems and the
mono range $[g_M, 1]$ are all preserved.

#decision[The design requires $f_H >= 2 f_L$ when both edges are on and raises $f_H$ to
$2 f_L$ otherwise. Since $tan$ is convex on $(0, pi\/2)$, $R >= f_H\/f_L >= 2$, so
$W_max >= (2^p\/(1 + 2^p))^2$ ($0.64$ at 24 dB/oct, $0.44$ at 12 dB/oct) and the normalisation
gain is at most $1.56$ resp. $2.25$. This bounds the amplification of the linear-phase engine's
kernel design error (@ch:fir); narrower or crossed bands would amplify it without limit.]

#figure(
  image("../figures/focus.svg", width: 100%),
  caption: [Focus band 30–250 Hz at 48 kHz. (a) The Linkwitz–Riley shape peaks at $0.972$
  (24 dB/oct) and $0.797$ (12 dB/oct). (b) The normalised profile reaches exactly 1 at
  $f^* approx 86.7$ Hz.],
) <fig:focus>

== Realisation

- *Linear-phase engine:* zero-phase kernels $a approx tilde(W)$ and $b approx cal(H) tilde(W)$ of
  the same length as the Hilbert kernel, designed by frequency sampling (@sec:focus-kernels).
- *Zero-latency engine:* the cascaded Linkwitz–Riley filters $Q = plus.minus "HP"_L dot "LP"_H \/ W_max
  = tilde(W) cal(P)_(L H)$ in the side path and the matching all-pass $cal(P)_(L H)$ in the mid
  path (@ch:iir).
