#import "../template.typ": *

= Real-time architecture <ch:realtime>

The DSP core (`orthogon-dsp`) has no plug-in or GUI dependency. Its processing path never
allocates, locks or plans an FFT: every buffer is sized when the processor is created, for the
longest kernel the parameter range allows at the sample rate (Low reach $f_e = 5$ Hz at the fixed
tolerance $delta = 0.1$ dB).

== Threads and hand-off

Kernel sets (time-domain taps plus partition spectra) are designed off the audio thread — at
initialisation, or by a worker thread when a structural parameter changes — and handed to the
processor as a `Box`, which moves without allocating. The processor parks replaced kernel sets in
a small fixed-capacity list; the wrapper collects them after every callback and drops them off the
audio thread. If a new kernel set arrives while another is still pending, the older one is retired
immediately; only the newest is applied.

== Smoothing

Width, level anchor ($lambda$), phase rotation, swap sides ($sigma$), keep original stereo ($kappa$)
and output gain are smoothed linearly
over 20 ms. A new target restarts the ramp from the current value, so every change takes exactly
20 ms, and when the ramp ends the value is set to the target exactly. The gains
$g_M$, $sigma g_S$, $cos phi_0$, $sin phi_0$ and the output gain are evaluated per sample from the
smoothed values while any ramp runs, and once per chunk otherwise. Orientation is a ramp of
$sigma$ from $plus.minus 1$ to $minus.plus 1$, which passes through $S = 0$ and never affects the mono
fold-down; keep-input-side is a ramp of $kappa$ between 0 and 1. For $lambda = 0$ the evaluation
returns $g_M = 1$ exactly, which the exact mono fold-down relies on.

== Structural changes

A new kernel set or monitor mode (the Mono audition, or the bypass's reference path) is applied
as a _fade_:

- *Equal latency* (a monitor change, or a kernel set with the same length): a 20 ms equal-gain
  crossfade between the outputs of the old and the new configuration. Both read the same input
  history, so the new output is valid from its first sample. By @thm:fir-exact both have the same
  mono fold-down for $lambda = 0$, so the crossfade is mono-transparent.
- *Different latency* (a new Low reach): fade out over 20 ms, swap and report the new latency,
  fade in over 20 ms.

The engine's input history is shared by all kernel sets, so a new kernel set is valid at once.

#decision[An equal-gain crossfade between outputs that are $Delta D$ samples apart would sound
like a 20 ms echo, so latency changes use fade-out / swap / fade-in. The latency reported to the
host changes at the silent midpoint. Some hosts re-synchronise delay compensation only when the
transport stops.]

Fades do not overlap: a change requested during a fade waits until it ends, merged with any other
pending change.

== Input sanitisation

Non-finite input samples are replaced by zero before they enter any delay line, so a single NaN
or infinity cannot poison the history.

== Host interface <sec:host>

The plug-in (`orthogon-plugin`) is a thin nice-plug wrapper around an _engine_ that holds
everything running on the audio thread and is tested without a host: the processor, the kernel
designer, transport-driven resets and the bypass.

#decision[Orthogon ships as VST3 only: CLAP cannot be validated in the owner's setup. The CLAP
entry point exists only in test builds (Cargo feature `clap-test-host`), where the test suite
uses it to drive the real wrapper in-process; the bundler refuses a binary that exports it.]

=== Host block sizes

Hosts deliver buffers of any length; FL Studio's vary from call to call and can be a single
sample. The convolution block $B = 256$ is internal: the processor cuts every host buffer at its
own block and fade boundaries, and every per-sample quantity (smoothed gains, fade position,
convolution outputs, which are computed once per block and only read afterwards) depends only on
the sample index. The output therefore does not depend on how the host splits the audio.
Parameter changes split the buffer at their sample position (sample-accurate automation), so they
take effect at the same sample whatever the host block size. Row 12 of the verification checks
bit-identical output for host block size 1, random sizes, and blocks of up to $2^20$ samples.

=== Kernel designer

A worker thread designs kernel sets when a structural parameter changes. The audio thread and the
worker communicate only through wait-free single-producer single-consumer queues (`rtrb`): design
requests go one way, finished kernel sets the other, and retired kernel sets go back to be
dropped on the worker. The audio thread wakes the worker with `Thread::unpark`, which neither
locks nor allocates. Only the newest pending request is designed. At activation the kernel set
for the current settings is designed synchronously, so processing starts in the right
configuration and with the right latency.

#decision[While the Low reach knob is dragged its value changes on every editor frame. The engine
acts on a new value only after it has been unchanged for 0.25 s: only the settled value is
requested, a finished design that is no longer wanted is discarded instead of faded in, and the
latency reported to the host changes once per settled value (D51). The editor shows the latency
the value will give while it changes, computed from $D = ceil(c_delta f_s\/f_e)$ without
designing.]

=== Latency and tail

The reported latency is $D + B$ of the kernel set producing the output; it changes at the
silent midpoint of a fade-out/fade-in. The reported tail is

$ T = (P + 2) B, quad P = ceil(N\/B), $

counted from the last non-zero input sample, latency included. Output block $k$ reads input
blocks $k - 1 - P, dots, k - 1$ (one block of buffering, then $P$ overlap-save windows of two
blocks each, whose rounding noise spans both halves), and the delay line is shorter
($D + B < (P + 1) B$), so once the input has been zero for $T$ samples the output is exactly
zero. Hosts that stop processing after the tail therefore truncate nothing.

=== Reset

All signal state (delay lines, frequency-domain history, block windows, fades and parameter
ramps) is cleared

- when the host resets the plug-in (activation, VST3 `setProcessing`);
- when playback starts or stops;
- when the play position jumps while playing.

#decision[A wrap from the end of the host's loop back to its start is not a jump. With delay
compensation, the output during the first $D + B$ samples after the wrap is the end of the
previous pass, aligned with the other tracks; clearing it would cut a gap of one latency
(66.5 ms with the defaults at 48 kHz) into every loop. Positions within two samples of the expected one count
as continuous (hosts that report seconds or beats round), and a call that repeats the previous
call's position is a later sub-block of the same host buffer.]

=== Bypass

Bypass is latency-compensated: it crossfades over 20 ms to the reference path, the delay
$z^(-(D+B))$, with the output gain ramped to 0 dB. The bypassed output is the input, delayed by
exactly the reported latency, so it stays in time with the rest of the mix and the latency never
changes. The Bypass parameter is flagged as the VST3 bypass parameter.

=== Saved state and parameter IDs

Hosts store parameter values under string IDs (`width`, `level_anchor`, `phase_rotation`,
`swap_sides`, `keep_stereo`, `output_gain`, `low_reach`, `bypass`); the VST3 parameter numbers are
hashes of them. The IDs describe the final parameters and are frozen by a test from the first
release on. Every saved state carries an integer format version (`state_version`, currently 1, the
first-release format defined by the final parameter set; formats of pre-release builds are not
supported, D52). Before a state is applied, a migration chain upgrades it one version at a time,
so a project saved by any release will load in any later one:

- a change that alters what a saved value means (a new range, mapping or algorithm, or a new
  parameter whose default would change old projects) increments the version and appends one
  migration that rewrites the old values;
- a state without a version field is treated as version 1;
- a state from a newer release loads as far as it can (unknown parameters are ignored) and
  keeps its version.

The chain is empty at version 1; its mechanism is tested with a hypothetical two-step chain. The
Mono audition is not part of the state, so a project always opens with the normal output.

The editor's presets are separate from the saved state: they hold only the musical settings
(width, level anchor, phase rotation, swap sides, keep original stereo, output), so loading one
never changes the latency (@sec:presets).
