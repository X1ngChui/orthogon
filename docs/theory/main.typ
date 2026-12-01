// Orthogon — design reference. Build: `typst compile docs/theory/main.typ`.
#import "template.typ": *
#show: setup

#align(center)[
  #v(2cm)
  #text(24pt, weight: "bold")[Orthogon]
  #v(0.3em)
  #text(14pt)[Quadrature stereo widening for low-frequency content]
  #v(0.2em)
  #text(11pt)[Mathematics, algorithms, implementation and verification]
  #v(1em)
  #text(10pt)[Design reference · Zinc · #datetime.today().display("[year]-[month]-[day]")]
  #v(1.5em)
]

#block(inset: (x: 1.5cm))[
  #set par(justify: true)
  #text(9.5pt)[
    *Abstract.* Orthogon widens low-frequency content by placing a Hilbert-transformed copy of
    the signal in the side channel, so that the image widens without any cancellation when the
    mix is folded to mono. This document is the project's design reference. It characterises
    the level-neutral linear wideners, defines a quadrature widening law with a normalised
    focus band and proves its properties; it specifies two realisations — a linear-phase FIR
    engine with exact quadrature and mono fold-down, and a zero-latency polyphase-IIR engine
    with a bounded quadrature error — together with the algorithms actually implemented:
    kernel design and length calibration, partitioned convolution and latency accounting,
    elliptic coefficient computation, Linkwitz–Riley cascades and the infrasonic guard,
    smoothing and crossfades, SIMD data layout, and a numerical precision analysis. The last
    chapters report measured performance and the result of every verification test; both are
    generated from the benchmark and test suites.
  ]
]

#v(1em)
#outline(depth: 2, indent: auto)

#include "chapters/01-introduction.typ"
#include "chapters/02-preliminaries.typ"
#include "chapters/03-characterisation.typ"
#include "chapters/04-law.typ"
#include "chapters/05-focus.typ"
#include "chapters/06-fir.typ"
#include "chapters/07-iir.typ"
#include "chapters/08-specification.typ"
#include "chapters/09-realtime.typ"
#include "chapters/10-precision.typ"
#include "chapters/11-performance.typ"
#include "chapters/12-verification.typ"
#include "chapters/13-appendix.typ"
