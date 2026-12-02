#import "../template.typ": *

= Introduction <ch:intro>

Low-frequency content in electronic music is normally kept mono: club systems sum the sub
band, mono playback devices are common, and the usual wideners (Haas delays, chorus,
decorrelating all-pass networks, side-channel delays) comb-filter or cancel when folded down.
A production technique popularised in tutorials places a sub in one channel and its Hilbert
transform — a copy shifted by $90 degree$ at every frequency — in the other. Folded to mono, the
channels add with a constant $90 degree$ offset, so every frequency loses exactly the same
$3.01$ dB and nothing cancels.

Orthogon turns that observation into a processor. Its defining property is that the side signal
is _orthogonal_ to the mid signal — in phase quadrature — at every frequency; the Greek
_orthos_ (right) and _gōnia_ (angle) name the right angle the design is built around.

This document is the project's design reference. It supersedes the original specification
(`orthogon-spec-en/`, revision 1.0): it keeps that document's mathematics, corrects the errors
found during implementation, and specifies the algorithms as they are implemented. Decisions
that differ from, or were left open by, the original are marked like this:

#decision[Boxes of this kind record a design decision or a correction, written into the design
as its current form. The history of each change, with the original wording and the numbers
that motivated it, is kept in `docs/decisions.md`.]

The original specification also described a zero-latency engine (an elliptic all-pass pair) and
a frequency-selective focus band. Both were built, verified and then removed: Orthogon is made
for producers who mix and render offline, where host delay compensation aligns the tracks and
band-limited widening is done by routing through a crossover. @app:alternatives summarises what
was built and measured, and why it was removed.

== Main results

- *Characterisation* (@thm:characterisation). A linear widener keeps both channels equal in
  level for every input if and only if the side is in phase quadrature with the mid. If the
  mono fold-down must also keep the input's waveform, the side is necessarily a Hilbert
  transform (@cor:hilbert-unique).
- *Quadrature law* (@thm:law). The law has correlation $rho = cos theta$, zero inter-channel
  level difference and a mono gain $g_M$.
- *Conservation* (@thm:conservation). Mono level minus stereo power equals
  $10 log_10 ((1+rho)/2)$ dB for any stereo signal; the level law decides only where that
  unavoidable gap goes.
- *Linear-phase realisation* (@thm:fir-exact). An antisymmetric side kernel gives exactly zero
  level difference and, for $lambda = 0$, an exactly delayed mono fold-down, whatever the
  kernel's design error.
- *No free lunch* (@prop:uncertainty). Accurate quadrature down to $f_e$ costs a delay or
  dispersion of order $1\/f_e$ in every realisation.

== Structure

@ch:prelim fixes notation. @ch:characterisation explains why quadrature is the right
principle, and @ch:law defines the widening law and proves its properties. @ch:fir specifies
its linear-phase realisation; @ch:spec fixes parameters and modes; @ch:realtime describes the
real-time architecture and @ch:precision the numerical precision; @ch:editor describes the
editor. @ch:performance and @ch:verification report measured performance and the verification
results, generated from the benchmark and test suites.
