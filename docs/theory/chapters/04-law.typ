#import "../template.typ": *

= The quadrature widening law <ch:law>

== Definition

#definition(title: [Quadrature widener])[
Parameters: width angle $theta in [0, pi\/2]$; level law $lambda in [0, 1]$; common rotation
$phi_0 in (-pi, pi]$; orientation $sigma in {+1, -1}$; keep-input-side gain $kappa in [0, 1]$;
a focus profile $tilde(W)(omega) in [0, 1]$, real and even, realised by a zero-phase operator
$tilde(cal(W))$, with $sup_omega tilde(W) = 1$ ($tilde(W) equiv 1$ when the focus band is
off); and a reference all-pass $cal(P)_"ref"$. With the gains
$ g_M = cos^lambda (theta\/2), quad g_S = g_M tan(theta\/2), $ <eq:gains>
the processor maps a source $x$ and the input side $S_"in"$ to
$ M = cal(R)_(phi_0) cal(P)_"ref" (cal(I) + (g_M - 1) tilde(cal(W))) x, quad
  S = sigma g_S cal(R)_(phi_0) cal(P)_"ref" cal(H) tilde(cal(W)) x + kappa cal(R)_(phi_0) cal(P)_"ref" S_"in", $ <eq:law>
and outputs $L = M + S$, $R = M - S$.
] <def:law>

#decision[The focus profile is normalised to peak 1 (@ch:focus): $tilde(W) = W \/ W_max$.
The original specification used the Linkwitz–Riley shape $W$ itself, whose peak is below 1
whenever both edges are on (0.972 for 24 dB/oct and 0.797 for 12 dB/oct at 30–250 Hz), so full
width never reached $90 degree$ anywhere and every "inside the focus band" statement was
unattainable. Normalisation is a positive real gain on the focus filter; every property below
holds for any profile with values in $[0, 1]$.]

All operators are LTI and commute. With focus off, $cal(P)_"ref" = cal(I)$, $phi_0 = 0$ and
$kappa = 0$, the law reduces to $M = g_M x$ and $S = sigma g_S cal(H) x$, and by
$cos(theta\/2) cal(I) plus.minus sin(theta\/2) cal(H) = cal(R)_(plus.minus theta\/2)$,
$ L = g_M/cos(theta\/2) cal(R)_(sigma theta\/2) x, quad R = g_M/cos(theta\/2) cal(R)_(-sigma theta\/2) x: $
the channels are the input rotated symmetrically by $plus.minus theta\/2$.

The _effective width_ $Theta(omega) in [0, theta]$ is defined (for the generated part, $kappa = 0$) by
$ tan Theta(omega)/2 = (g_S tilde(W)(omega))/(1 + (g_M - 1) tilde(W)(omega)). $ <eq:effwidth>
Since $g_M >= cos(pi\/4) > 0$ the denominator is positive; the right-hand side increases
monotonically in $tilde(W)$ (derivative $g_S\/(1 + (g_M - 1) tilde(W))^2 > 0$), equals 0 at
$tilde(W) = 0$ and $tan(theta\/2)$ at $tilde(W) = 1$. So $Theta$ rises from no widening outside
the band to exactly $theta$ where $tilde(W) = 1$ — everywhere with focus off, and at the peak
frequency $f^*$ of the band with focus on.

== Exact properties

#theorem(title: [Properties of the quadrature law])[
Let $kappa = 0$. For every input and every $omega in (0, pi)$, with $Theta = Theta(omega)$:
+ *Quadrature.* $S(omega) = -j sigma tan(Theta\/2) M(omega)$.
+ *Centred image.* $op("ILD")(omega) = 0$ and $op("IPD")(omega) = -sigma Theta(omega)$.
+ *Correlation.* $rho(omega) = cos Theta(omega) >= cos theta >= 0$.
+ *Mono fold-down.* $abs(M)\/abs(X) = 1 + (g_M - 1) tilde(W) in [g_M, 1]$. If $phi_0 = 0$ the
  fold-down is the zero-phase filtering of $cal(P)_"ref" x$ by $1 + (g_M - 1) tilde(W)$; if also
  $lambda = 0$ it equals $cal(P)_"ref" x$ exactly.
+ *Channel gain.* $abs(L)\/abs(X) = abs(R)\/abs(X) = (abs(M)\/abs(X))\/cos(Theta\/2)$ and
  $P\/abs(X)^2 = (abs(M)\/abs(X))^2 \/ cos^2(Theta\/2)$.
+ *Meter reading.* If $X$ is supported where $tilde(W) = 1$, the Pearson correlation of $L$ and
  $R$ is $cos theta$, whatever the input spectrum.
] <thm:law>

#proof[Let $c(omega)$ be the response of $cal(R)_(phi_0) cal(P)_"ref"$, $abs(c) = 1$, and
$a = 1 + (g_M - 1) tilde(W) > 0$. For $omega > 0$, $M = c a X$ and
$S = sigma g_S c (-j) tilde(W) X$, so $S\/M = -j sigma g_S tilde(W)\/a = -j sigma tan(Theta\/2)$
by @eq:effwidth: (1). Then (2) and (3) follow from @thm:characterisation with
$r = sigma tan(Theta\/2)$: $op("IPD") = -2 arctan(sigma tan(Theta\/2)) = -sigma Theta$ and
$rho = (1 - tan^2(Theta\/2))\/(1 + tan^2(Theta\/2)) = cos Theta$; and $Theta <= theta <= pi\/2$.
(4) $abs(M) = a abs(X)$, a convex combination of $1$ and $g_M$; with $phi_0 = 0$,
$M = cal(P)_"ref" (cal(I) + (g_M - 1) tilde(cal(W))) x$, which is $cal(P)_"ref" x$ when
$g_M = 1$, i.e. $lambda = 0$. (5) $P = abs(M)^2 (1 + tan^2(Theta\/2))$ and $abs(L)^2 = abs(R)^2 = P$
by (2). (6) With $Theta equiv theta$ on the support of $X$,
$⟨L, R⟩ = 1/(2pi) integral op("Re")(L overline(R)) = 1/(2pi) integral P cos theta$ and
$norm(L)^2 = norm(R)^2 = 1/(2pi) integral P$.]

With $kappa > 0$ the input side is added to $S$ through the same reference path as the mid.
It cancels in $L + R$, so (4) is unaffected; an already-stereo input keeps its image.

#remark[Property (3) holds for $rho$ even when quadrature is only approximate: $rho$ depends
only on $abs(M)$ and $abs(S)$, which are exact in both engines. Quadrature errors affect only
the level difference (@ch:iir).]

== The level law and a conservation theorem

#theorem(title: [Mono/stereo conservation])[
For any stereo signal, at every frequency,
$ underbrace(10 log_10 abs(M)^2/abs(X)^2, "mono gain (dB)") - underbrace(10 log_10 P/abs(X)^2, "stereo power gain (dB)") = 10 log_10 (1 + rho)/2. $
For the quadrature law the right-hand side is $20 log_10 cos(Theta\/2)$, independent of
$lambda$, $phi_0$, $sigma$ and $cal(P)_"ref"$. Where $tilde(W) = 1$:
$ "mono gain" = lambda dot 20 log_10 cos theta/2 " dB", quad "stereo power gain" = -(1 - lambda) dot 20 log_10 cos theta/2 " dB". $
] <thm:conservation>

#proof[The identity is @lem:mono-stereo. For the law $rho = cos Theta$ and
$(1 + cos Theta)\/2 = cos^2(Theta\/2)$. Where $tilde(W) = 1$ the mono gain is
$20 log_10 g_M = lambda 20 log_10 cos(theta\/2)$, and the stereo gain follows from
@thm:law (5).]

Full quadrature ($theta = 90 degree$) therefore always opens a gap of exactly $3.01$ dB between
mono level and stereo power; $lambda$ only distributes it (@fig:levels):

#figure(
  table(
    columns: 4,
    align: (left, center, center, center),
    table.hline(),
    [], [$lambda$], [mono at $theta = 90 degree$], [stereo power at $theta = 90 degree$],
    table.hline(stroke: 0.5pt),
    [Club / Mono first], [$0$], [$0$ dB], [$+3.01$ dB],
    [Balanced (default)], [$1\/2$], [$-1.51$ dB], [$+1.51$ dB],
    [Headphones / Streaming first], [$1$], [$-3.01$ dB], [$0$ dB],
    table.hline(),
  ),
  caption: [Level-law presets, named by the playback they favour.],
) <tab:levels>

#decision[The default level law is $lambda = 1\/2$ ("Balanced"): at full width the mono fold-down
is $1.51$ dB quieter and the stereo power $1.51$ dB louder, the same split as the $-4.5$ dB pan
law. The presets are named by playback target. $lambda = 0$ ("Club / Mono first") keeps the
low end constant on mono club systems and, at low frequencies, on loudspeakers, which hear
mostly the fold-down. $lambda = 1$ ("Headphones / Streaming first") keeps the level constant on
headphones and in stereo loudness measurements. The editor shows the in-band mono-fold and
stereo-power changes side by side, so the trade-off stays visible. No perceptual compensation
term is added: the two read-outs are exact, and any perceptual weighting would depend on the
playback system. (The original specification defaulted to $lambda = 0$ and called the presets
mono-locked, balanced and power-locked.)]

#figure(
  image("../figures/levels.svg", width: 100%),
  caption: [Mono fold-down level and stereo power versus width for three level laws (where
  $tilde(W) = 1$). At every $theta$ the vertical distance between the panels is the same for
  all $lambda$ (@thm:conservation).],
) <fig:levels>

== Common rotation and the classic form

#proposition(title: [Invariance under common rotation])[
Changing $phi_0$ leaves $abs(L)$, $abs(R)$, ILD, IPD, $rho$, $P$ and $abs(M)$ unchanged for
$omega in (0, pi)$; it only retards the phase of both channels, and of the fold-down, by $phi_0$.
] <prop:rot-invariance>

#proof[$cal(R)_(phi_0)$ multiplies $M$ and $S$ by $e^(-j phi_0)$ for $omega > 0$; every listed
quantity depends only on moduli and on $S\/M$.]

#corollary(title: [Classic form])[
With focus off, $cal(P)_"ref" = cal(I)$, $lambda = 1$, $theta = 90 degree$, $sigma = -1$ and
$phi_0 = 45 degree$, the law gives $L = x$ and $R = cal(H) x$.
] <cor:classic>

#proof[With $lambda = 1$, $L = cal(R)_(phi_0) (cos(theta/2) + sigma sin(theta/2) cal(H)) x = cal(R)_(phi_0 + sigma theta\/2) x$
and $R = cal(R)_(phi_0 - sigma theta\/2) x$; substitute.]

The classic technique is the $lambda = 1$ law with an extra $45 degree$ rotation of the mono
fold-down. The default here ($phi_0 = 0$) keeps the fold-down an unrotated copy of the input,
preserving the sub's phase relation to a mono kick when the mix is summed.

== Time-varying parameters

#proposition(title: [Mono invariance under automation])[
Let $lambda = 0$ and let $phi_0$ and $tilde(W)$ be fixed. For arbitrary time-varying
$theta[n] in [0, pi\/2]$, $sigma[n] in [-1, 1]$ and $kappa[n]$, applied as sample-wise gains to
the outputs of fixed filters, $1/2 (L[n] + R[n]) = (cal(R)_(phi_0) cal(P)_"ref" x)[n]$ for all $n$.
] <prop:automation>

#proof[With $lambda = 0$, $g_M equiv 1$, so $M = cal(R)_(phi_0) cal(P)_"ref" x$ has no
time-varying factor. All time-varying gains multiply only terms of $S$, which cancel in $L + R$.]

With $lambda = 0$ ("Club / Mono first") the width can be automated, modulated or switched without any effect on
the mono mix; orientation changes are implemented as a ramp of $sigma$ through 0.

== A dry/wet mix is a width setting

#proposition(title: [Mix])[
Let the dry signal be aligned through the reference path, i.e. be the output of @eq:law at
$theta = 0$ with $kappa = 1$: $M_"dry" = cal(R)_(phi_0) cal(P)_"ref" x$,
$S_"dry" = cal(R)_(phi_0) cal(P)_"ref" S_"in"$. For $m in [0, 1]$, the mix
$(1 - m) dot "dry" + m dot "wet"$ is the output of @eq:law with
$ g'_M = 1 + m (g_M - 1), quad g'_S = m g_S, quad kappa' = (1 - m) + m kappa. $
+ If $lambda = 0$ and $kappa = 1$, the mix equals the processor at width
  $theta' = 2 arctan(m tan(theta\/2))$ exactly, for every input, focus profile, $phi_0$ and $sigma$.
+ For $lambda > 0$, where $tilde(W) = 1$ the generated part of the mix has the effective width
  $theta' = 2 arctan(g'_S \/ g'_M)$ and therefore the correlation, phase difference, level
  difference and mono-minus-stereo gap of that width (@thm:law, @thm:conservation); it differs
  from the processor at $theta'$ only in level.
] <prop:mix>

#proof[@eq:law is affine in $(g_M - 1, g_S, kappa)$, and the dry signal is the point
$(0, 0, 1)$; the convex combination gives the stated gains. (1) With $g_M = 1$:
$g'_M = 1 = cos^0(theta'\/2)$, $kappa' = 1$ and $g'_S = m tan(theta\/2) = tan(theta'\/2)$, which are
the gains of @eq:gains at $(theta', lambda = 0)$. (2) By @eq:effwidth at $tilde(W) = 1$,
$tan(Theta'\/2) = g'_S \/ g'_M = tan(theta'\/2)$, and every listed property depends on the gains only
through $Theta$.]

#decision[There is no internal dry/wet (Mix) parameter: by @prop:mix it would only duplicate
Width (exactly so for $lambda = 0$), and with $kappa = 0$ it would re-inject the input side
that this setting exists to remove. Width, Level law and Output gain cover everything a mix
control could do.]

== Peak levels

#proposition(title: [Peaks])[
(i) For $x[n] = A cos(omega_0 n + phi)$ with $tilde(W)(omega_0) = 1$, $L$ and $R$ are sinusoids
of amplitude $A g_M \/ cos(theta\/2)$: $sqrt(2) A$ ($+3.01$ dB) for $lambda = 0$, $theta = 90 degree$,
and $A$ for $lambda = 1$. (ii) The ideal $cal(H)$ is unbounded on $ell^infinity$; the length-$(2D+1)$
truncation $h_D$ has peak gain
$norm(h_D)_1 = 4/pi sum_(k=0)^(floor((D-1)\/2)) 1/(2k+1) = 2/pi (ln D + ln 2 + gamma) + o(1)$.
] <prop:peaks>

#proof[(i) By @lem:hilbert-props (iv), $L = g_M\/cos(theta\/2) A cos(omega_0 n + phi minus.plus theta\/2)$.
(ii) The $ell^infinity$ gain of a convolution is the $ell^1$ norm of its kernel; the sum of
reciprocals of odd numbers up to $2K+1$ is $1/2 ln K + ln 2 + gamma\/2 + o(1)$ with $K approx D\/2$.]

For the default kernel the side path's $ell^1$ gain is about $5.5$ ($+14.9$ dB) for adversarial
broadband inputs. Sub-bass is narrowband, so (i) is the relevant case, but downstream clippers
need headroom.
