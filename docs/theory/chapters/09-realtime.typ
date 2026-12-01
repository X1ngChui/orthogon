#import "../template.typ": *

= Real-time architecture <ch:realtime>

The DSP core (`orthogon-dsp`) has no plug-in or GUI dependency. Its processing path never
allocates, locks or plans an FFT: every buffer is sized when the processor is created, for the
longest kernel the parameter ranges allow at the sample rate ($f_e = 5$ Hz, $delta = 0.01$ dB).

== Threads and hand-off

Kernel sets (time-domain taps plus partition spectra) are designed off the audio thread — at
initialisation, or by a worker thread when a structural parameter changes — and handed to the
processor as a `Box`, which moves without allocating. The processor parks replaced kernel sets in
a small fixed-capacity list; the wrapper collects them after every callback and drops them off the
audio thread. If a new kernel set arrives while another is still pending, the older one is retired
immediately; only the newest is applied.

== Smoothing

Width, level law, mono phase, orientation, keep-input-side and output gain are smoothed linearly
over 20 ms. A new target restarts the ramp from the current value, so every change takes exactly
20 ms, and when the ramp ends the value is set to the target exactly. The gains
$g_M$, $sigma g_S$, $cos phi_0$, $sin phi_0$ and the output gain are evaluated per sample from the
smoothed values while any ramp runs, and once per chunk otherwise. Orientation is a ramp of
$sigma$ from $plus.minus 1$ to $minus.plus 1$, which passes through $S = 0$ and never affects the mono
fold-down; keep-input-side is a ramp of $kappa$ between 0 and 1. For $lambda = 0$ the evaluation
returns $g_M = 1$ exactly, which the exact mono fold-down relies on.

== Structural changes

A new kernel set, source or monitor mode is applied as a _fade_:

- *Equal latency* (e.g. a new focus band, a source or monitor change): a 20 ms equal-gain
  crossfade between the outputs of the old and the new configuration. Both read the same input
  history, so the new output is valid from its first sample. By @thm:fir-exact both have the same
  mono fold-down for $lambda = 0$, so the crossfade is mono-transparent.
- *Different latency* (engine switch, or a new FIR accuracy edge or tolerance): fade out over
  20 ms, swap and report the new latency, fade in over 20 ms.

#decision[An equal-gain crossfade between outputs that are $Delta D$ samples apart would sound
like a 20 ms echo, so latency changes use fade-out / swap / fade-in. The latency reported to the
host changes at the silent midpoint. Some hosts re-synchronise delay compensation only when the
transport stops.]

Fades do not overlap: a change requested during a fade waits until it ends, merged with any other
pending change.

== Input sanitisation

Non-finite input samples are replaced by zero before they enter any delay line, so a single NaN
or infinity cannot poison the history (indefinitely, in the recursive engine).
