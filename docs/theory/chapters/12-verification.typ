#import "../template.typ": *

= Verification <ch:verification>

#let ver = json("../generated/verification.json")

#let sci(x) = {
  if x == 0 { [0] } else {
    let a = calc.abs(x)
    if a >= 0.01 and a < 1000 { str(calc.round(x, digits: 4)) } else {
      let e = calc.floor(calc.log(a, base: 10))
      let m = calc.round(x / calc.pow(10.0, e), digits: 2)
      [#m#sym.times;10#super[#e]]
    }
  }
}

Every property proved above has an automated test. Inputs are white noise, band-limited noise,
logarithmic sine sweeps from 5 to 2000 Hz, a two-tone sub signal (40 Hz at $-6$ dBFS plus 55 Hz at
$-12$ dBFS) and random automation trajectories. Tolerances are acceptance criteria: a test that does
not meet one is reported as failing, never loosened.

== Test matrix

The rows keep the numbers of the original specification's test matrix. Rows that tested the
zero-latency engine or the focus band were removed with those features (@app:alternatives); they
are listed as removed so that earlier reports and decisions stay traceable.

#let removed = text(fill: luma(110))[removed]

#figure(
  table(
    columns: (auto, 1fr, 1fr),
    align: (left, left, left),
    table.hline(),
    [Row / property], [Test], [Pass criterion],
    table.hline(stroke: 0.5pt),
    [1. @thm:fir-exact (ii), @prop:automation], [$lambda = 0$, $phi_0 = 0$, random $theta[n]$, $sigma[n]$, $kappa[n]$: compare $1/2(L+R)$ with $x[n - D_"tot"]$], [$max abs(dot) <= 2^(-22) max abs(x)$ (f32 output)],
    [2. @thm:fir-exact (i)], [$phi_0 = 0$, parameter grids: per-frequency ILD from the L/R impulse responses], [$<= 10^(-4)$ dB],
    [3. @thm:law (3), (6)], [noise above $f_e$, $theta in {0, 30, 60, 90} degree$: Pearson $r$ of $L$, $R$], [$abs(r - cos theta) <= 0.005$],
    [4. @thm:conservation], [in-band sine: mono and stereo power gains against the law with realised kernel amplitudes (and the ideal law at $delta = 0.01$ dB)], [$plus.minus 0.01$ dB],
    [5.], [quadrature pair of the zero-latency engine], removed,
    [6.], [level difference with a Linkwitz–Riley focus], removed,
    [7.], [Linkwitz–Riley identities], removed,
    [8.], [reference mode of the zero-latency engine], removed,
    [9. Latency], [impulse at $n = 0$: mid-path peak position, reported latency, and the latency computed from the specification without designing], [exactly $D + B$],
    [10. @prop:peaks (i)], [in-band sine amplitude per channel (realised kernel amplitudes)], [$A g_M \/ cos(theta\/2) plus.minus 0.01$ dB],
    [11. Robustness], [60 s silence after a burst; NaN/Inf injection; structural changes under load], [no NaN/Inf, no subnormals, no allocation],
    table.hline(),
  ),
  caption: [Test matrix.],
) <tab:tests>

#decision[Two criteria differ from the original specification, which would have failed by
construction at the default settings. Rows 4 and 10: the side path's amplitude may deviate from
1 by the design tolerance (up to $plus.minus 0.024$ dB of stereo level at 40–100 Hz for 0.1 dB), so
the engine is compared with the law evaluated with its realised kernel amplitudes, keeping
$plus.minus 0.01$ dB (T2). Row 9 checks the linear-phase latency only (T1, whose zero-latency part
was removed). The changes to rows 6 and 7 (T3, T4) lapsed with those rows. When Source, the Side
monitor and the free choice of tolerance were removed, the test inputs followed the final
parameter set (T5); no criterion changed. Wording, numbers and rationale are recorded in
`docs/decisions.md`.]

Rows 12–15 test the plug-in's integration with hosts (@sec:host). Each is run on the DSP core
and, where it concerns the host interface, on the real plug-in driven by an in-process test host
("plug-in") through the CLAP entry point that test builds export; the plug-in wrapper code under
test is shared with the shipped VST3 interface. The release VST3 bundle additionally passes
pluginval 1.0.4 at strictness level 10 (all sample rates and block sizes it tests, state
restoration, automation, parameter fuzzing, thread safety, the editor). Test builds also enable
nice-plug's allocation checker, which aborts on any allocation inside the process callback, while
structural parameters change on a separate audio thread. The editor's tests are described in
@sec:editor-tests.

#figure(
  table(
    columns: (auto, 1fr, 1fr),
    align: (left, left, left),
    table.hline(),
    [Row / property], [Test], [Pass criterion],
    table.hline(stroke: 0.5pt),
    [12. Host block sizes], [same input and events at the same samples; host block size 1, random sizes, odd sizes, blocks up to $2^20$ samples; DSP core (f64 and f32 paths, with kernel, monitor and latency changes and a reset) and the plug-in (sample-accurate automation and bypass)], [bit-identical to one call per segment],
    [13. Tail and latency], [noise burst, then silence; all monitors, 44.1–192 kHz, with a latency change; reported latency and tail through the test host, also for the longest kernel (Low reach 5 Hz)], [output exactly 0 after the tail; reported $= D + B$ and $(P + 2) B$],
    [14. Reset], [reset during ramps and fades; plug-in: host reset, playback start, stop, jump, loop wrap, continuous playback], [no earlier audio after a reset; same output as a new instance; audio continues across loop wraps],
    [15. Saved state], [state with every parameter and persisted field changed; state without version; state from a newer version with an unknown parameter; save–load–save; parameter numbers], [every value restored; saved version current; byte-identical round trip; numbers $=$ hashes of the frozen IDs],
    [16.], [structural changes of the zero-latency engine], removed,
    table.hline(),
  ),
  caption: [Plug-in integration tests.],
) <tab:tests-host>

== Results

#let status(r) = if r.n_failed == 0 { text(fill: rgb("#2e7d32"))[pass] } else { text(fill: rgb("#c62828"))[*FAIL* (#r.n_failed)] }

#figure(
  table(
    columns: (auto, auto, auto, 1fr, auto, auto, auto),
    align: (center, center, right, left, right, right, center),
    table.hline(),
    [Row], [Tested on], [Cases], [Worst case], [Measured], [Limit], [Result],
    table.hline(stroke: 0.5pt),
    ..ver.rows.map(r => (
      str(r.row),
      if r.engine == "FIR" [DSP core] else [#r.engine],
      str(r.n_cases),
      text(8pt, r.worst.config),
      [#sci(r.worst.measured) #r.unit],
      [#sci(r.worst.limit)],
      status(r),
    )).flatten(),
    table.hline(),
  ),
  caption: [Measured results, generated #ver.date from commit #raw(ver.commit) by
  `ORTHOGON_VERIFY_DIR=… cargo test --workspace` and `orthogon-tools verify-report`; SIMD level
  #ver.simd_level. A "+" after the commit marks changes that were committed together with this
  report. "Worst case" is the case with the largest ratio of measured value to limit.
  Overall: #if ver.all_pass [all rows pass] else [*some rows fail*].],
) <tab:results>
