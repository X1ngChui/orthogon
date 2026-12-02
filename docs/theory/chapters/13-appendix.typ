#import "../template.typ": *

#set heading(numbering: "A.1")
#counter(heading).update(0)

= Alternatives considered <app:alternatives>

Two features of the original specification were implemented, verified and benchmarked, and then
removed (decisions D46 and D47 in `docs/decisions.md`; the code remains in the repository's
history). Orthogon is made for producers who write and mix bass music offline, not for live
performance: host delay compensation aligns every track with a latent plug-in, and
band-limited widening is easily done by routing.

== Zero-latency engine

*What was built.* A polyphase all-pass pair $U$, $V$ from an elliptic half-band design, with
coefficients in closed form (agreeing with the original specification's reference to
$4 times 10^(-14)$) and an automatic order: the least $n$ with a quadrature error
$epsilon <= 0.1 degree$ on $[f_e, f_s\/2 - f_e]$ ($n = 13$, $epsilon = 0.057 degree$ at 48 kHz,
$f_e = 10$ Hz). An error $epsilon$ bounds the inter-channel level difference by
$20 log_10 ((1 + sin epsilon)\/(1 - sin epsilon))$ dB, $0.015$ dB at $0.1 degree$. Below $f_e$ the pair
is not in quadrature: without an always-on Linkwitz–Riley high-pass at $f_e$ on the side (with
the matching all-pass on the mid), DC and infrasound were panned by up to 32 dB at 0.1 Hz and
6.8 dB at 2 Hz. A new coefficient set had to run for 0.23–0.96 s (48 kHz) before it could be
crossfaded in, until the transient of its filters had decayed by 80 dB. Companion tracks needed
a "reference" mode (Phase match) passing them through the same all-pass.

*What was measured.* Every applicable test passed: correlation within 0.005, per-channel level
within $0.0075$ dB of the law, the level-difference bound met with equality, reference mode
exact to $8 times 10^(-8)$, warm-up crossfades within $-101$ dB of ideal fades. One stereo
instance cost 0.14 % of one core at 48 kHz (0.60 % at 192 kHz, $f_e = 5$ Hz).

*Why it was removed.* By @prop:uncertainty no causal recursive pair can avoid a dispersion of
order $1\/f_e$: the mid path delayed 20 Hz by 29.6 ms, 30 Hz by 17.2 ms and 100 Hz by 4.4 ms
(with a focus band, by up to 49.6 ms). Every other low-frequency track therefore needed Phase
match to keep its mono alignment, and an external crossover in the session met a frequency-
dependent phase it could not compensate. Zero latency matters for live playing; for offline work
the linear-phase engine's pure delay ($D + B$, 66.5 ms at the defaults) is compensated by the
host and costs nothing audible.

== Focus band

*What was built.* A frequency band (Linkwitz–Riley edges, 12 or 24 dB/oct) outside which the
image stayed centred: zero-phase kernels in the linear-phase engine, in-phase Linkwitz–Riley
sections in the zero-latency engine. The band's shape was normalised to peak 1, since the raw
Linkwitz–Riley product peaks at 0.972 (24 dB/oct) or 0.797 (12 dB/oct) for 30–250 Hz, and an
edge rule $f_H >= 2 f_L$ bounded the normalisation gain. In the zero-latency engine the
in-phase property of Linkwitz–Riley filters preserved quadrature: a naive Butterworth band-pass
on the side alone produced level differences up to 14.4 dB, the Linkwitz–Riley band 0.009 dB.

*Why it was removed.* With only the linear-phase engine, the same result is a routing choice: a
crossover splits the bass, Orthogon widens the low band, and host delay compensation keeps the
bands aligned. The band added six parameters, a plot and two more convolutions; without it the
worst-case cost of an instance fell from 11.7 % to 5.0 % of one core (@ch:performance).

= Notation <app:notation>

#table(
  columns: 2,
  align: (left, left),
  table.hline(),
  [$f_s$, $omega$], [sample rate; normalised angular frequency],
  [$M$, $S$], [mid $1/2 (L+R)$ (the mono fold-down), side $1/2 (L-R)$],
  [$P$, $rho$], [stereo power density, spectral correlation (@def:stereo)],
  [$cal(H)$, $cal(R)_phi$], [Hilbert transformer; phase rotator $cos phi cal(I) + sin phi cal(H)$],
  [$theta$], [width angle],
  [$lambda$, $g_M$, $g_S$], [level law ("Level anchor") and its gains (@eq:gains)],
  [$sigma$, $phi_0$, $kappa$], [orientation ("Swap sides"); common rotation ("Phase rotation"); keep-input-side gain ("Keep original stereo")],
  [$cal(P)_"ref"$], [reference path (the delay $z^(-(D+B))$)],
  [$f_e$], [accuracy edge ("Low reach"): lowest frequency of accurate quadrature],
  [$N = 2D + 1$, $beta$, $delta$, $c_delta$], [FIR length, Kaiser parameter, tolerance (dB), length constant],
  [$B$, $P$], [convolution block length, number of partitions],
  table.hline(),
)
