#import "../template.typ": *

= The editor <ch:editor>

The editor is written with egui 0.37 through `nice-plug-egui` (OpenGL). It only reads the
parameters and the display data sent by the audio thread; every change goes to the host as an
automation gesture, so the host records and undoes it like any other parameter change.

== Layout and scaling

The editor is one fixed canvas of $680 times 448$ points:

- *Top bar:* the product mark, the preset browser (previous, next, list, save and a menu with
  save as, rename, delete and the preset folder), an amber "Monitoring: Mono" label while the
  Mono audition is on, "Updating…" while a change is being applied, and a gear menu with the
  editor size. The latency is shown only in the Advanced drawer, next to Low reach.
- *Stereo image:* the quadrature scope and the correlation meter; below them Width and the
  "Level anchor" slider (the level law $lambda$) between the labels Mono and Stereo, titled
  "LEVEL ANCHOR" like the knobs, so the end labels read as where the level is anchored, not as
  a width. It has a
  centre detent, marked by a small tick, and while the handle sits on it, by marks above and
  below the handle. Its value appears only while it is hovered or dragged ("Centre",
  "Mono 40 %", "Stereo").
- *Output:* the Mono audition button and meters for left, right and the mono sum; below them
  the output level.
- *Advanced drawer:* it covers the controls row while open, so the scope and meters stay
  visible. Three groups: *Input* (Keep original stereo), *Image* (Swap sides, Phase rotation) and
  *Quality* (Low reach, with the latency it gives next to it, updated while it changes).
- *Status bar:* hover help, Advanced and Bypass.

#decision[The canvas is enlarged as a whole by a UI scale of 75–250 % on top of the display scale
the host or system reports, and the scale is saved with the project. Everything is drawn as
vectors and egui rasterises text at the window's pixel density, so the editor is sharp at every
scale; the typeface is Inter (SIL Open Font License). One layout is drawn at every size, which
keeps the layout testable (@sec:editor-tests).]

#decision[No theoretical or derived values are shown (no $cos theta$, $lambda$, FIR length or
accuracy-edge marker): only controls, meters and plain-language labels. Each section groups a
display with the controls it reflects. Every parameter and control has a user-friendly name and a
one-sentence description; the help bar is empty unless a control is hovered (naming rule, D45),
and every help text fits on one line of it at 100 %, clear of the Advanced and Bypass buttons.
Blue means mono throughout (the M meter, the slider's Mono end); amber the stereo widening.]

== Display data from the audio thread

The audio thread publishes, without allocating, locking or waiting: the largest output sample of
each channel and of the mono sum since the editor last read it (an atomic maximum), the measured
correlation, the engine status (latency, and whether a structural change is still being designed
or crossfaded) when it changes, and, only while the editor is open, scope samples at
$f_s\/round(f_s\/12 "kHz")$ through a wait-free queue. A full queue drops data.

== Quadrature scope

The scope plots the output's mid $M = (L + R)\/2$ upwards against its side $S = (L - R)\/2$ with
$+S$ to the left, so left-only content lies on the upper-left diagonal ($L = M + S$) and right-only
content on the upper-right one. Both axes share one gain, which follows the largest excursion
with a 0.4 s glide. A pure tone draws a vertical line at width 0 %, an ellipse with axis ratio
$tan(theta\/2)$ in between and a circle at 100 %. For a sum of tones the trajectory is not a
circle, so the scope shows the output low-passed at 100 Hz (24 dB/oct), where a bass line is
dominated by its fundamental. The trace is fully bright for the newest 60 ms — more than one
period at 20 Hz — and fades out by 150 ms, like a phosphor screen, so a periodic signal shows no
open end.

== Correlation meter

#decision[The meter shows the Pearson correlation of the output on a scale from $-1$ to $+1$
with a centre mark at 0, as a bar from 0 to the value.
- *Integration:* exponentially weighted sums with a time constant of 0.3 s, accumulated on the
  audio thread. The reading follows the music without flicker, as common correlation meters do.
- *Colour:* continuous, without a threshold. Neutral at and above 0, blending to amber at
  $-0.25$ and on to red at $-1$, so a reading of $-0.01$ looks almost neutral while a clearly
  negative one stands out.
- *Minimum hold:* a marker keeps the lowest recent value for 2 s, then returns to the current
  value at 0.5 per second, so a short negative excursion stays visible long enough to be seen.

With the quadrature law and a mono source the correlation is $cos theta >= 0$
(@thm:law); negative values come only from stereo input content.]

== Presets <sec:presets>

A preset holds the musical settings only: width, level anchor, phase rotation, swap sides, keep
original stereo and output. It never holds Low reach, the Mono audition, bypass or the editor size,
so loading a preset never changes the latency. Loading applies each changed
parameter as one host gesture; an asterisk marks settings changed since the preset was loaded,
and the preset in use is saved with the project.

#figure(
  table(
    columns: (auto, auto, auto, 1fr),
    align: (left, right, left, left),
    table.hline(),
    [Factory preset], [Width], [Level anchor], [Description shown in the editor],
    table.hline(stroke: 0.5pt),
    [Default], [100 %], [Centre], [Full width with the level difference split evenly between mono and stereo playback.],
    [Club sub], [80 %], [Mono], [Wide, while the mono sum keeps its level: for club systems and other mono playback.],
    [Headphones wide], [100 %], [Stereo], [Full width with a steady stereo loudness: for headphones and streaming.],
    [Gentle], [50 %], [Centre], [Half width, for a noticeable but moderate spread.],
    [Subtle], [30 %], [Centre], [A hint of width, for full mixes or bass that is already stereo.],
    [Classic quadrature], [100 %], [Stereo], [The original two-channel trick: one channel unchanged, the other phase-shifted by 90° (phase rotation 45°, @cor:classic).],
    table.hline(),
  ),
  caption: [Factory presets (read-only). All other settings are at their defaults.],
) <tab:presets>

User presets are human-readable JSON files, one per preset, in `Documents\Zinc\Orthogon\Presets`:
a format tag, a format version (1), the name, and the values under the frozen parameter IDs. A
missing value takes its default and an unknown one is ignored, so presets from newer releases
load as far as they can. Files are read and written by the editor, never by the audio thread; every
access is confined to the preset folder, whatever name a saved project refers to. The host's own
presets (the whole plug-in state) work alongside.

== Mono audition

#decision[Listening to the mono fold-down is an editor action, not a parameter (D50). Pressing and
holding the Mono button plays the mono sum while it is held. A click (shorter than 0.3 s) keeps
it on, and a second click releases it. While it is on, the Output section has an amber outline and
the top bar reads "Monitoring: Mono". The audition is not automatable, not a host parameter and
never saved with the project or in a preset, and it ends when the editor closes, so a project
always opens, and the plug-in always plays, the normal output unless the audition is visibly on.]

== Tests <sec:editor-tests>

The editor runs headless in the test suite, with the real parameter objects:

- every host parameter has a control and a description;
- at every combination of Windows display scale 100–200 % and UI scale 75–250 %, nothing is drawn
  outside the canvas, no two texts overlap, and every text lies inside one layout region;
- mouse and keyboard input reach the parameters and the preset files (preset browser, slider
  detent, knob drag, advanced settings, save-as dialog);
- the Level anchor shows its value only while hovered or dragged;
- the Mono audition sounds while held, stays on after a click, is released by a second click and
  ends when the editor closes;
- the help bar is empty unless a control is hovered, and every hover text fits on one line;
- the top bar shows no latency; Low reach shows the latency it gives while it changes, and the
  applied latency agrees;
- the engine reports "updating" while a structural change is applied, and stops afterwards; a
  Low reach drag is designed once, for the value it settles on, and the latency changes once;
- the scope draws a circle, an ellipse with axis ratio $tan(theta\/2)$ and a line for a pure tone
  at 100 %, 50 % and 0 % width, and left-only content on the upper-left diagonal.

A preview application (`cargo run --release -p orthogon-plugin --example preview`) opens the
editor without a host, with the real engine running on a test bass line; `orthogon-tools
screenshot` renders the editor without a window by rasterising egui's triangles on the CPU.
