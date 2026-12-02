#import "../template.typ": *

= The quadrature widening law <ch:law>

== Definition

#definition(title: [Quadrature widener])[
Parameters: width angle $theta in [0, pi\/2]$; level law $lambda in [0, 1]$; common rotation
$phi_0 in (-pi, pi]$; orientation $sigma in {+1, -1}$; keep-input-side gain $kappa in [0, 1]$;
and a reference all-pass $cal(P)_"ref"$. With the gains
$ g_M = cos^lambda (theta\/2), quad g_S = g_M tan(theta\/2), $ <eq:gains>
the processor maps a source $x$ (in Orthogon always the input mid, $x = M_"in"$) and the input
side $S_"in"$ to
$ M = g_M cal(R)_(phi_0) cal(P)_"ref" x, quad
  S = sigma g_S cal(R)_(phi_0) cal(P)_"ref" cal(H) x + kappa cal(R)_(phi_0) cal(P)_"ref" S_"in", $ <eq:law>
and outputs $L = M + S$, $R = M - S$.
] <def:law>

All operators are LTI and commute. With $cal(P)_"ref" = cal(I)$, $phi_0 = 0$ and $kappa = 0$,
the law reduces to $M = g_M x$ and $S = sigma g_S cal(H) x$, and by
$cos(theta\/2) cal(I) plus.minus sin(theta\/2) cal(H) = cal(R)_(plus.minus theta\/2)$,
$ L = g_M/cos(theta\/2) cal(R)_(sigma theta\/2) x, quad R = g_M/cos(theta\/2) cal(R)_(-sigma theta\/2) x: $
the channels are the input rotated symmetrically by $plus.minus theta\/2$.

== Exact properties

#theorem(title: [Properties of the quadrature law])[
Let $kappa = 0$. For every input and every $omega in (0, pi)$:
+ *Quadrature.* $S(omega) = -j sigma tan(theta\/2) M(omega)$.
+ *Centred image.* $op("ILD")(omega) = 0$ and $op("IPD")(omega) = -sigma theta$.
+ *Correlation.* $rho(omega) = cos theta >= 0$.
+ *Mono fold-down.* $abs(M)\/abs(X) = g_M$. If $phi_0 = 0$ the fold-down is $g_M cal(P)_"ref" x$;
  if also $lambda = 0$ it equals $cal(P)_"ref" x$ exactly.
+ *Channel gain.* $abs(L)\/abs(X) = abs(R)\/abs(X) = g_M\/cos(theta\/2)$ and
  $P\/abs(X)^2 = g_M^2 \/ cos^2(theta\/2)$.
+ *Meter reading.* The Pearson correlation of $L$ and $R$ is $cos theta$, whatever the input
  spectrum.
] <thm:law>

#proof[Let $c(omega)$ be the response of $cal(R)_(phi_0) cal(P)_"ref"$, $abs(c) = 1$. For
$omega > 0$, $M = c g_M X$ and $S = sigma g_S c (-j) X$, so $S\/M = -j sigma tan(theta\/2)$: (1).
Then (2) and (3) follow from @thm:characterisation with $r = sigma tan(theta\/2)$:
$op("IPD") = -2 arctan(sigma tan(theta\/2)) = -sigma theta$ and
$rho = (1 - tan^2(theta\/2))\/(1 + tan^2(theta\/2)) = cos theta$; and $theta <= pi\/2$.
(4) $abs(M) = g_M abs(X)$; with $phi_0 = 0$, $M = g_M cal(P)_"ref" x$, which is $cal(P)_"ref" x$ when
$g_M = 1$, i.e. $lambda = 0$. (5) $P = abs(M)^2 (1 + tan^2(theta\/2))$ and $abs(L)^2 = abs(R)^2 = P$
by (2). (6) $⟨L, R⟩ = 1/(2pi) integral op("Re")(L overline(R)) = 1/(2pi) integral P cos theta$ and
$norm(L)^2 = norm(R)^2 = 1/(2pi) integral P$.]

With $kappa > 0$ the input side is added to $S$ through the same reference path as the mid.
It cancels in $L + R$, so (4) is unaffected; an already-stereo input keeps its image. In the
realisation the Hilbert transformer is accurate only above the accuracy edge $f_e$; below it the
generated side fades out and the image narrows to mono (@ch:fir).

== The level law and a conservation theorem

#theorem(title: [Mono/stereo conservation])[
For any stereo signal, at every frequency,
$ underbrace(10 log_10 abs(M)^2/abs(X)^2, "mono gain (dB)") - underbrace(10 log_10 P/abs(X)^2, "stereo power gain (dB)") = 10 log_10 (1 + rho)/2. $
For the quadrature law the right-hand side is $20 log_10 cos(theta\/2)$, independent of
$lambda$, $phi_0$, $sigma$ and $cal(P)_"ref"$, and
$ "mono gain" = lambda dot 20 log_10 cos theta/2 " dB", quad "stereo power gain" = -(1 - lambda) dot 20 log_10 cos theta/2 " dB". $
] <thm:conservation>

#proof[The identity is @lem:mono-stereo. For the law $rho = cos theta$ and
$(1 + cos theta)\/2 = cos^2(theta\/2)$. The mono gain is $20 log_10 g_M = lambda 20 log_10 cos(theta\/2)$,
and the stereo gain follows from @thm:law (5).]

Full quadrature ($theta = 90 degree$) therefore always opens a gap of exactly $3.01$ dB between
mono level and stereo power; $lambda$ only distributes it (@fig:levels):

#figure(
  table(
    columns: 4,
    align: (left, center, center, center),
    table.hline(),
    [], [$lambda$], [mono at $theta = 90 degree$], [stereo power at $theta = 90 degree$],
    table.hline(stroke: 0.5pt),
    [Mono], [$0$], [$0$ dB], [$+3.01$ dB],
    [Centre (default)], [$1\/2$], [$-1.51$ dB], [$+1.51$ dB],
    [Stereo], [$1$], [$-3.01$ dB], [$0$ dB],
    table.hline(),
  ),
  caption: [Level-law positions: the ends and the centre of the editor's "Level anchor" slider
  (Mono ↔ Stereo). In between, its read-out names the lean, e.g. "Mono 40 %" for $lambda = 0.3$.],
) <tab:levels>

#decision[The level law is the editor's "Level anchor": which playback keeps its original level as
the width increases. The default is the centre, $lambda = 1\/2$: at full width the mono fold-down
is $1.51$ dB quieter and the stereo power $1.51$ dB louder, the same split as the $-4.5$ dB pan
law. $lambda = 0$ (anchor at Mono) keeps the low end constant on mono club systems and, at low
frequencies, on loudspeakers, which hear mostly the fold-down. $lambda = 1$ (anchor at Stereo)
keeps the level constant on headphones and in stereo loudness measurements. The output meters
show the left, right and mono-sum levels, so the trade-off stays visible. No perceptual
compensation term is added: any perceptual weighting would depend on the playback system. (The
original specification defaulted to $lambda = 0$ and called these positions mono-locked,
balanced and power-locked.)]

#figure(
  image("../figures/levels.svg", width: 100%),
  caption: [Mono fold-down level and stereo power versus width for three level laws. At every
  $theta$ the vertical distance between the panels is the same for all $lambda$
  (@thm:conservation).],
) <fig:levels>

== Common rotation and the classic form

#proposition(title: [Invariance under common rotation])[
Changing $phi_0$ leaves $abs(L)$, $abs(R)$, ILD, IPD, $rho$, $P$ and $abs(M)$ unchanged for
$omega in (0, pi)$; it only retards the phase of both channels, and of the fold-down, by $phi_0$.
] <prop:rot-invariance>

#proof[$cal(R)_(phi_0)$ multiplies $M$ and $S$ by $e^(-j phi_0)$ for $omega > 0$; every listed
quantity depends only on moduli and on $S\/M$.]

#corollary(title: [Classic form])[
With $cal(P)_"ref" = cal(I)$, $lambda = 1$, $theta = 90 degree$, $sigma = -1$ and
$phi_0 = 45 degree$, the law gives $L = x$ and $R = cal(H) x$.
] <cor:classic>

#proof[With $lambda = 1$, $L = cal(R)_(phi_0) (cos(theta/2) + sigma sin(theta/2) cal(H)) x = cal(R)_(phi_0 + sigma theta\/2) x$
and $R = cal(R)_(phi_0 - sigma theta\/2) x$; substitute.]

The classic technique is the $lambda = 1$ law with an extra $45 degree$ rotation of the mono
fold-down (factory preset "Classic quadrature"). The default here ($phi_0 = 0$) keeps the
fold-down an unrotated copy of the input, preserving the sub's phase relation to a mono kick
when the mix is summed.

== Time-varying parameters

#proposition(title: [Mono invariance under automation])[
Let $lambda = 0$ and let $phi_0$ be fixed. For arbitrary time-varying $theta[n] in [0, pi\/2]$,
$sigma[n] in [-1, 1]$ and $kappa[n]$, applied as sample-wise gains to the outputs of fixed
filters, $1/2 (L[n] + R[n]) = (cal(R)_(phi_0) cal(P)_"ref" x)[n]$ for all $n$.
] <prop:automation>

#proof[With $lambda = 0$, $g_M equiv 1$, so $M = cal(R)_(phi_0) cal(P)_"ref" x$ has no
time-varying factor. All time-varying gains multiply only terms of $S$, which cancel in $L + R$.]

With $lambda = 0$ the width can be automated, modulated or switched without any effect on the
mono mix; orientation changes are implemented as a ramp of $sigma$ through 0.

== A dry/wet mix is a width setting

#proposition(title: [Mix])[
Let the dry signal be aligned through the reference path, i.e. be the output of @eq:law at
$theta = 0$ with $kappa = 1$: $M_"dry" = cal(R)_(phi_0) cal(P)_"ref" x$,
$S_"dry" = cal(R)_(phi_0) cal(P)_"ref" S_"in"$. For $m in [0, 1]$, the mix
$(1 - m) dot "dry" + m dot "wet"$ is the output of @eq:law with
$ g'_M = 1 + m (g_M - 1), quad g'_S = m g_S, quad kappa' = (1 - m) + m kappa. $
+ If $lambda = 0$ and $kappa = 1$, the mix equals the processor at width
  $theta' = 2 arctan(m tan(theta\/2))$ exactly, for every input, $phi_0$ and $sigma$.
+ For $lambda > 0$ the mix has the width $theta' = 2 arctan(g'_S \/ g'_M)$ and therefore the
  correlation, phase difference, level difference and mono-minus-stereo gap of that width
  (@thm:law, @thm:conservation); it differs from the processor at $theta'$ only in level.
] <prop:mix>

#proof[@eq:law is affine in $(g_M - 1, g_S, kappa)$, and the dry signal is the point
$(0, 0, 1)$; the convex combination gives the stated gains. (1) With $g_M = 1$:
$g'_M = 1 = cos^0(theta'\/2)$, $kappa' = 1$ and $g'_S = m tan(theta\/2) = tan(theta'\/2)$, which are
the gains of @eq:gains at $(theta', lambda = 0)$. (2) $S\/M = -j sigma g'_S\/g'_M$, and every listed
property depends on the gains only through this ratio.]

#decision[There is no internal dry/wet (Mix) parameter: by @prop:mix it would only duplicate
Width (exactly so for $lambda = 0$), and with $kappa = 0$ it would re-inject the input side
that this setting exists to remove. Width, the level law and the output level cover everything a
mix control could do.]

== Peak levels

#proposition(title: [Peaks])[
(i) For $x[n] = A cos(omega_0 n + phi)$, $L$ and $R$ are sinusoids of amplitude
$A g_M \/ cos(theta\/2)$: $sqrt(2) A$ ($+3.01$ dB) for $lambda = 0$, $theta = 90 degree$, and $A$ for
$lambda = 1$. (ii) The ideal $cal(H)$ is unbounded on $ell^infinity$; the length-$(2D+1)$
truncation $h_D$ has peak gain
$norm(h_D)_1 = 4/pi sum_(k=0)^(floor((D-1)\/2)) 1/(2k+1) = 2/pi (ln D + ln 2 + gamma) + o(1)$.
] <prop:peaks>

#proof[(i) By @lem:hilbert-props (iv), $L = g_M\/cos(theta\/2) A cos(omega_0 n + phi minus.plus theta\/2)$.
(ii) The $ell^infinity$ gain of a convolution is the $ell^1$ norm of its kernel; the sum of
reciprocals of odd numbers up to $2K+1$ is $1/2 ln K + ln 2 + gamma\/2 + o(1)$ with $K approx D\/2$.]

For the default kernel the side path's $ell^1$ gain is about $5.5$ ($+14.9$ dB) for adversarial
broadband inputs. Sub-bass is narrowband, so (i) is the relevant case, but downstream clippers
need headroom.
