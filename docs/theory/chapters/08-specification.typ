#import "../template.typ": *

= Processor specification <ch:spec>

== Signal flow

The processor realises @eq:law with the linear-phase engine (@ch:fir), $cal(P)_"ref" = z^(-(D+B))$:

+ *Source.* $x$ is the input mid $1/2 (L_"in" + R_"in")$; the input side is
  $S_"in" = 1/2 (L_"in" - R_"in")$.
+ *Quadrature.* The mid path is the delay line, $M = g_M z^(-(D+B)) x$; the generated side is
  $sigma g_S h * x$, delayed by the block length $B$; the input side, if kept, passes through the
  same delay.
+ *Rotation* $cal(R)_(phi_0)$ (identity for $phi_0 = 0$), then $L = M + S$, $R = M - S$
  (@eq:fir-ms).
+ *Output gain*, then the editor's Mono audition, which replaces both channels by $M$ while
  it is on.

The mono fold-down is exactly $x[n - D - B]$ for $lambda = 0$ (@thm:fir-exact); below the
accuracy edge $f_e$ the generated side fades out and the image narrows to mono.

== Parameters

#figure(
  table(
    columns: (auto, auto, 1fr, auto, auto),
    align: (left, left, left, left, center),
    table.hline(),
    [Name (ID)], [Symbol], [Range], [Default], [Auto.],
    table.hline(stroke: 0.5pt),
    [Width (`width`)], [$w$], [0–100 %, $theta = (pi\/2) w$], [100 %], [yes],
    [Level anchor (`level_anchor`)], [$lambda$], [$[0, 1]$; Mono 0, Centre ½, Stereo 1 (@tab:levels)], [½], [yes],
    [Phase rotation (`phase_rotation`)], [$phi_0$], [$-180 degree$ … $180 degree$ (exact above $f_e$)], [$0 degree$], [yes],
    [Swap sides (`swap_sides`)], [$sigma$], [off: L leads ($-1$); on: R leads ($+1$)], [off], [yes#super[a]],
    [Keep original stereo (`keep_stereo`)], [$kappa$], [on / off], [on], [yes#super[a]],
    [Output (`output_gain`)], [], [$-24$ … $+12$ dB], [0 dB], [yes],
    [Low reach (`low_reach`)], [$f_e$], [5–60 Hz, continuous; tolerance fixed at $delta = 0.1$ dB], [20 Hz], [no],
    [Bypass (`bypass`)], [], [on / off (to the delayed input, @sec:host)], [off], [yes],
    table.hline(),
  ),
  caption: [Parameters, with the names shown to users and to the host's automation list and the
  frozen string IDs. Automatable parameters are smoothed per sample over 20 ms; the others are
  structural, not automatable by the host, and applied with a crossfade or fade once the value has
  settled (@ch:realtime). There is no dry/wet control (@prop:mix). The Mono audition is not a
  parameter (@ch:editor). #super[a] Switched by a 20 ms ramp of $sigma$ through 0, resp. of
  $kappa$.],
) <tab:params>

#decision[Every parameter and control has a user-friendly name and a one-sentence
plain-language description, used in the editor's hover help and, for parameters, in the host's
automation list (naming rule, D45; @ch:editor). The string IDs describe the final parameters and
are frozen from the first release on (D52). Width maps linearly to $theta$.]

== Modes

- *Level anchor.* Mono ($lambda = 0$), Centre ($1\/2$, the default), Stereo (1), and any
  position between; see @tab:levels.
- *Classic form.* $lambda = 1$, $theta = 90 degree$, $sigma = -1$, $phi_0 = 45 degree$:
  $L = x$, $R = cal(H) x$ (@cor:classic); the factory preset "Classic quadrature".
- *Mono audition.* The editor's Mono button plays $(M, M)$, the fold-down, while it is held or
  after a click until a second click. It is editor state only: not a host parameter, never saved,
  and it ends when the editor closes (D50). The reference path (the input delayed by the latency,
  without widening) is used only by the bypass.

== Read-outs

The closed-form read-outs of the law are the theoretical correlation $cos theta$, the latency
$D + B$, the FIR length $N$ and tolerance $delta$, and the mono and stereo power gains
$lambda dot 20 log_10 cos(theta\/2)$ and $-(1 - lambda) dot 20 log_10 cos(theta\/2)$. They are
computed by the DSP core and tested, but not displayed.

#decision[The editor shows no theoretical or derived values (D44): only controls, meters and
plain-language labels. It shows the measured correlation of the output, the output meters (left,
right and the mono sum, which make the level law visible) and, next to Low reach in the Advanced
drawer, the latency in milliseconds.]
