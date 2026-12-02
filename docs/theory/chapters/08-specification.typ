#import "../template.typ": *

= Processor specification <ch:spec>

== Signal flow

Both engines realise @eq:law with $cal(P)_"ref" = cal(U) cal(P)_f$ in the same structure:

+ *Source.* $x$ is the input mid $1/2 (L_"in" + R_"in")$, $L_"in"$ or $R_"in"$; the input side is
  $S_"in" = 1/2 (L_"in" - R_"in")$.
+ *Focus.* The mid source is $M_0 = (cal(P)_f + (g_M - 1) cal(Q)) x$ and the side source $cal(Q) x$,
  with $cal(Q) = tilde(cal(W)) cal(P)_f$.
+ *Quadrature pair.* $M = cal(U) M_0$ and the generated side $sigma g_S cal(V) cal(Q) x$, with
  $cal(V) approx cal(H) cal(U)$; the input side, if kept, passes through the reference path.
+ *Rotation* $cal(R)_(phi_0)$ (identity for $phi_0 = 0$), then $L = M + S$, $R = M - S$.
+ *Monitor and output gain.*

#figure(
  table(
    columns: 3,
    align: (left, left, left),
    table.hline(),
    [], [Linear phase (FIR)], [Zero latency (IIR)],
    table.hline(stroke: 0.5pt),
    [focus all-pass $cal(P)_f$], [identity], [$cal(P)_L cal(P)_H cal(P)_"guard"$],
    [focus filter $cal(Q)$], [zero-phase $tilde(W)$ (kernels $a$, $b$)], [$tilde(W) cal(P)_f$ (Linkwitz–Riley)],
    [$cal(U)$, $cal(V)$], [$z^(-D)$ and $z^(-D) cal(H)$ (kernel $h$)], [polyphase pair $U$, $V$],
    [latency], [$D + B$], [0],
    [quadrature error], [0 (@thm:fir-exact)], [$<= epsilon$ on $[f_e, f_s\/2 - f_e]$],
    [mono fold-down, $lambda = 0$], [$x[n - D - B]$ exactly], [all-pass $cal(U) cal(P)_f x$],
    [below $f_e$], [narrows to mono], [guard high-pass],
    table.hline(),
  ),
  caption: [Realisation of the blocks in each engine.],
) <tab:engines>

== Parameters

#figure(
  table(
    columns: 4,
    align: (left, left, left, center),
    table.hline(),
    [Parameter], [Range], [Default], [Auto.],
    table.hline(stroke: 0.5pt),
    [Width $w$], [0–100 %, $theta = (pi\/2) w$], [100 %], [yes],
    [Level law $lambda$], [$[0, 1]$; presets 0, ½, 1 (@tab:levels)], [½ (Balanced)], [yes],
    [Mono phase $phi_0$], [$-180 degree$ … $180 degree$ (exact above $f_e$)], [$0 degree$], [yes],
    [Orientation $sigma$], [L leads ($-1$) / R leads ($+1$)], [L leads], [yes#super[a]],
    [Keep input side $kappa$], [on / off], [on], [yes#super[a]],
    [Output gain], [$-24$ … $+12$ dB], [0 dB], [yes],
    [Engine], [linear phase / zero latency], [linear phase], [no],
    [Accuracy edge, FIR], [5–60 Hz], [20 Hz], [no],
    [Accuracy edge, IIR], [5–60 Hz], [10 Hz], [no],
    [FIR tolerance $delta$], [1, 0.5, 0.1, 0.01 dB], [0.1 dB], [no],
    [IIR order $n$], [auto on/off; 6–16 when off (auto: least $n$ with $epsilon <= 0.1 degree$)], [auto (12 when off)], [no],
    [Focus], [on / off], [off], [no],
    [Focus low edge $f_L$], [15–200 Hz or off], [30 Hz], [no],
    [Focus high edge $f_H$], [60–2000 Hz or off; $>= 2 f_L$], [250 Hz], [no],
    [Focus slope], [12 / 24 dB/oct], [24 dB/oct], [no],
    [Source], [mid / left / right], [mid], [no],
    [Monitor], [stereo / mono / side / reference], [stereo], [no],
    [Bypass], [on / off (to the reference path, @sec:host)], [off], [yes],
    table.hline(),
  ),
  caption: [Parameters. Automatable parameters are smoothed per sample over 20 ms; the others
  are structural, not automatable by the host, and are applied with a crossfade
  (@ch:realtime). There is no dry/wet control (@prop:mix). #super[a] Switched by a 20 ms ramp of
  $sigma$ through 0, resp. of $kappa$.],
) <tab:params>

#decision[Each engine has its own accuracy-edge parameter, so each keeps its default and
switching engines never changes the other's setting. The guideline $f_e <= f_L\/2$ is shown as
a warning, not enforced: enforcing it would change the latency behind the user's back. Width maps
linearly to $theta$. With source Left or Right, keep-input-side still adds
$S_"in" = 1/2 (L_"in" - R_"in")$, as the law defines.]

== Modes

- *Engine.* Linear phase (default): exact quadrature, exact delayed mono, latency $D + B$, for
  mixing and rendering. Zero latency: for live playing and tracking; dispersive mono,
  quadrature error $<= epsilon$, and companion tracks need reference mode to keep their mono
  alignment.
- *Level-law presets.* Club / Mono first ($lambda = 0$), Balanced ($1\/2$, the default),
  Headphones / Streaming first (1); see @tab:levels.
- *Classic preset.* $lambda = 1$, $theta = 90 degree$, $sigma = -1$, $phi_0 = 45 degree$, focus off:
  $L = x$, $R = cal(H) x$ (@cor:classic).
- *Monitor.* Stereo; Mono $(M, M)$ to audition the fold-down; Side $(S, -S)$ to audition what is
  added; Reference $(cal(P)_"ref" L_"in", cal(P)_"ref" R_"in")$, each channel through the reference
  path without widening or rotation (@prop:reference). In the linear-phase engine reference mode is a
  pure delay.

== Read-outs

The interface displays the theoretical correlation $cos theta$ next to the measured Pearson
correlation of the output; the latency in samples and milliseconds; the FIR length $N$ (and $delta$),
or the IIR order $n$ with its $epsilon$ and level-difference bound; and the in-band mono and stereo
power gains $lambda dot 20 log_10 cos(theta\/2)$ and $-(1 - lambda) dot 20 log_10 cos(theta\/2)$, side by
side. With the
normalised profile these in-band values are exact at the focus peak $f^*$, which is also displayed.
