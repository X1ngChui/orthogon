#import "../template.typ": *

= Why quadrature: a characterisation <ch:characterisation>

== Linear widening model

A _linear widener_ maps a mono input $x$ to a stereo output through two LTI operators,
$M = cal(A) x$, $S = cal(B) x$, $L = M + S$, $R = M - S$, with real impulse responses.
Haas delays, side-channel delays, frozen chorus, all-pass decorrelators and Hilbert wideners
are all of this form, possibly after a change of basis.

#theorem(title: [Level-neutral widening])[
Fix $omega$ with $A(omega) != 0$. The following are equivalent:
(a) $abs(L(omega)) = abs(R(omega))$ for every input, i.e. $op("ILD")(omega) = 0$;
(b) $op("Re")(A(omega) overline(B(omega))) = 0$;
(c) $B(omega) = -j r(omega) A(omega)$ for some real $r(omega)$: $S$ is in quadrature with $M$
(or zero).
Then each channel's gain is $abs(A) sqrt(1 + r^2)$, $op("IPD") = -2 arctan r$ and
$rho = (1 - r^2)\/(1 + r^2)$.
] <thm:characterisation>

#proof[$abs(L)^2 - abs(R)^2 = 4 op("Re")(M overline(S)) = 4 abs(X)^2 op("Re")(A overline(B))$,
which vanishes for every $X$ iff (b). Writing $B\/A = u + j v$, (b) reads $abs(A)^2 u = 0$, so
$B\/A$ is purely imaginary: (c). Under (c), $L\/X = A(1 - j r)$ and $R\/X = A(1 + j r)$, with
moduli $abs(A) sqrt(1 + r^2)$ and phase difference $-2 arctan r$; $rho$ follows from
@def:stereo.]

Real impulse responses force $B(-omega) = overline(B(omega))$, hence $r(-omega) = -r(omega)$ and
$r = op("sgn")(omega) tilde(r)(omega)$ with $tilde(r)$ real and even: $cal(B) = cal(H) tilde(cal(R)) cal(A)$
with $tilde(cal(R))$ zero-phase.

#corollary(title: [The side must be a Hilbert transform])[
If a linear widener has zero level difference at every frequency and its mono fold-down keeps
the input waveform up to a common all-pass, $cal(A) = cal(P)_"ref" cal(G)$ with $cal(P)_"ref"$
all-pass and $cal(G)$ zero-phase, then $S = cal(H) tilde(cal(R)) cal(P)_"ref" cal(G) x$.
Per-channel flatness additionally requires $abs(G)^2 (1 + tilde(r)^2)$ to be constant.
] <cor:hilbert-unique>

Mono safety alone is easy — it only needs $abs(A)$ flat, whatever $S$ is. What singles out the
Hilbert transform is that the image stays _centred and uncoloured in each channel_.

== Delay-based wideners fail one of the two requirements

#proposition[
Let $d > 0$ samples. (i) _Haas_, $L = x$, $R = z^(-d) x$: $abs(M)\/abs(X) = abs(cos(omega d\/2))$
and $rho = cos(omega d)$; the mono fold-down has nulls at $omega = (2k+1) pi \/ d$.
(ii) _Side delay_, $M = x$, $S = g z^(-d) x$ with $0 < g <= 1$: the mono fold-down is perfect,
but $abs(L)^2 \/ abs(X)^2 = 1 + g^2 + 2 g cos(omega d)$ and $abs(R)^2\/abs(X)^2 = 1 + g^2 - 2g cos(omega d)$
form complementary combs; the level difference swings between
$plus.minus 20 log_10 ((1+g)\/(1-g))$, unbounded for $g = 1$.
] <prop:delay>

#proof[(i) $M\/X = 1/2 (1 + e^(-j omega d)) = e^(-j omega d\/2) cos(omega d\/2)$ and
$rho = op("Re")(e^(j omega d))$. (ii) Substitute $A = 1$, $B = g e^(-j omega d)$ in $abs(A plus.minus B)^2$.]
