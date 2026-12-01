// Orthogon design reference — shared styling and theorem environments.

#let thm-kind = "thm"

/// Numbered statement (theorem, lemma, …); all kinds share one counter, numbered per chapter.
#let statement(supplement) = (title: none, body) => figure(
  kind: thm-kind,
  supplement: supplement,
  caption: title,
  outlined: false,
  body,
)

#let definition = statement([Definition])
#let theorem = statement([Theorem])
#let lemma = statement([Lemma])
#let proposition = statement([Proposition])
#let corollary = statement([Corollary])
#let remark = statement([Remark])
#let algorithm = statement([Algorithm])

#let proof(body) = block(width: 100%, above: 0.6em, below: 1em)[
  _Proof._ #body #h(1fr) $square$
]

/// A decision or correction relative to the original specification.
#let decision(body) = block(
  width: 100%,
  inset: 7pt,
  radius: 2pt,
  stroke: 0.5pt + rgb("#1f4e79"),
  fill: rgb("#f2f6fa"),
)[#text(weight: "bold", fill: rgb("#1f4e79"))[Design decision.] #body]

#let setup(doc) = {
  set document(title: "Orthogon — design reference", author: "Zinc")
  set page(paper: "a4", margin: (x: 2.3cm, y: 2.4cm), numbering: "1")
  set text(font: "New Computer Modern", size: 10.5pt, lang: "en")
  set par(justify: true, leading: 0.62em)
  set heading(numbering: "1.1")
  show heading.where(level: 1): it => {
    counter(figure.where(kind: thm-kind)).update(0)
    counter(figure.where(kind: image)).update(0)
    counter(figure.where(kind: table)).update(0)
    counter(math.equation).update(0)
    pagebreak(weak: true)
    v(0.5em)
    it
    v(0.4em)
  }
  set math.equation(numbering: n => numbering("(1.1)", counter(heading).get().first(), n))
  set figure(numbering: n => numbering("1.1", counter(heading).get().first(), n))
  show figure: set block(breakable: true)
  show figure.where(kind: thm-kind): it => align(left, block(width: 100%, above: 1.1em, below: 0.8em)[
    #strong[#it.supplement #it.counter.display(it.numbering)]#if it.caption != none [ (#it.caption.body)]. #it.body
  ])
  show figure.where(kind: table): set figure.caption(position: top)
  set table(stroke: none, inset: (x: 5pt, y: 3pt))
  show link: set text(fill: rgb("#1f4e79"))
  doc
}
