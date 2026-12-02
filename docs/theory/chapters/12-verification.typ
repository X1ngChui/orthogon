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

#figure(
  table(
    columns: (auto, 1fr, 1fr),
    align: (left, left, left),
    table.hline(),
    [Row / property], [Test], [Pass criterion],
    table.hline(stroke: 0.5pt),
    [1. @thm:fir-exact (ii), @prop:automation], [FIR, $lambda = 0$, $phi_0 = 0$, random $theta[n]$, $sigma[n]$, $kappa[n]$, focus on/off: compare $1/2(L+R)$ with $x[n - D_"tot"]$], [$max abs(dot) <= 2^(-22) max abs(x)$ (f32 output)],
    [2. @thm:fir-exact (i)], [FIR, $phi_0 = 0$, parameter grids: per-frequency ILD from the L/R impulse responses], [$<= 10^(-4)$ dB],
    [3. @thm:law (3), (6)], [noise where $tilde(W) = 1$, $theta in {0, 30, 60, 90} degree$: Pearson $r$ of $L$, $R$], [$abs(r - cos theta) <= 0.005$],
    [4. @thm:conservation], [in-band sine: mono and stereo power gains; FIR against the law with realised kernel amplitudes (and the ideal law at $delta = 0.01$ dB)], [$plus.minus 0.01$ dB],
    [5. @prop:iir-ripple], [pair response on a dense log grid over $[f_e, f_s\/2 - f_e]$; reference coefficients], [error $<= epsilon + 10^(-6) degree$; coefficients to $10^(-12)$],
    [6. @prop:ild, @thm:lr-focus], [IIR, focus on, $theta = 90 degree$: ILD over $[f_e, f_s\/2 - f_e]$; below $f_e$ recorded], [$<=$ bound $+ 10^(-3)$ dB],
    [7. @lem:lr], [cascaded LR2/LR4 responses on a dense grid], [$abs(op("Im")("HP"\/cal(P))) <= 10^(-9)$, $abs("LP" + "HP" - cal(P)) <= 10^(-8)$],
    [8. @prop:reference], [IIR: companion track in reference mode plus processed sub, against the all-pass of the sum], [$<= 2^(-20)$ relative],
    [9. Latency], [impulse at $n = 0$: FIR mid-path peak position; IIR reported latency and first output sample], [FIR: exactly $D + B$; IIR: latency 0 and $y[0] = product c_U != 0$],
    [10. @prop:peaks (i)], [in-band sine amplitude per channel (FIR: realised kernel amplitudes)], [$A g_M \/ cos(theta\/2) plus.minus 0.01$ dB],
    [11. Robustness], [60 s silence after a burst; NaN/Inf injection; structural changes under load], [no NaN/Inf, no subnormals, no allocation],
    table.hline(),
  ),
  caption: [Test matrix. Rows 1 and 2 concern the linear-phase engine, rows 5–8 the zero-latency
  engine; rows 3, 4, 9, 10 and 11 run on both.],
) <tab:tests>


#decision[Four criteria differ from the original specification. Three would have failed by
construction at the default settings, one in an extreme case. Row 9: the IIR mid path is a dispersive all-pass whose
impulse response peaks at sample 4, not 0, so the test checks the reported latency and that the
output starts at sample 0. Rows 4 and 10: the FIR side path's amplitude may deviate from 1 by the
design tolerance (up to $plus.minus 0.024$ dB of stereo level at 40–100 Hz for 0.1 dB), so the FIR is
compared with the law evaluated with its realised kernel amplitudes, keeping $plus.minus 0.01$ dB.
Row 6: the level-difference bound holds on $[f_e, f_s\/2 - f_e]$ (@thm:lr-focus). Row 7: the sum
identity is checked to $10^(-8)$, because rounding the coefficients to `f64` leaves up to
$1.2 times 10^(-9)$ near DC at low $f_c\/f_s$ (below). Wording, numbers
and rationale are recorded in `docs/decisions.md`.]

Rows 12–15 test the plug-in's integration with hosts (@sec:host). Each is run on the DSP core
and, where it concerns the host interface, on the real plug-in driven by an in-process test host
(engine "plug-in") through the CLAP entry point that test builds export; the plug-in wrapper code
under test is shared with the shipped VST3 interface. The release VST3 bundle additionally passes
pluginval 1.0.4 at strictness level 10 (all sample rates and block sizes it tests, state
restoration, automation, parameter fuzzing, thread safety). Test builds also enable nice-plug's allocation
checker, which aborts on any allocation inside the process callback, while structural parameters
change on a separate audio thread.

#figure(
  table(
    columns: (auto, 1fr, 1fr),
    align: (left, left, left),
    table.hline(),
    [Row / property], [Test], [Pass criterion],
    table.hline(stroke: 0.5pt),
    [12. Host block sizes], [same input and events at the same samples; host block size 1, random sizes, odd sizes, blocks up to $2^20$ samples; DSP core (f64 and f32 paths, with kernel, source, monitor and latency changes and a reset) and the plug-in (sample-accurate automation and bypass)], [bit-identical to one call per segment],
    [13. Tail and latency], [noise burst, then silence; all sources, monitors, 44.1–192 kHz, with a latency change; reported latency and tail through the test host], [linear phase: output exactly 0 after the tail, reported $= D + B$ and $(P + 2) B$; zero latency: output $<= 10^(-6)$ of the input peak after the tail, reported latency 0],
    [14. Reset], [reset during ramps and fades; plug-in: host reset, playback start, stop, jump, loop wrap, continuous playback], [no earlier audio after a reset; same output as a new instance; audio continues across loop wraps],
    [15. Saved state], [golden version-1 state; state without version; state from a newer version; save–load–save; parameter numbers], [all values restored; byte-identical round trip; numbers $=$ hashes of the frozen IDs],
    [16. Zero-latency structural changes], [new focus band, accuracy edge or order, and engine switches both ways, against the same fades applied to processors that ran with the old and the new design from the start], [$<= 10^(-4)$ of the input peak (−80 dB)],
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
    [Row], [Engine], [Cases], [Worst case], [Measured], [Limit], [Result],
    table.hline(stroke: 0.5pt),
    ..ver.rows.map(r => (
      str(r.row),
      r.engine,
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
  #ver.simd_level. A "+" after the commit marks changes that were committed together with this report. "Worst case" is the case with the largest ratio of measured value to limit.
  Overall: #if ver.all_pass [all rows pass] else [*some rows fail*].],
) <tab:results>

Row 7's sum identity is checked to $10^(-8)$ instead of the original $10^(-9)$ (T4, owner's
decision). Rounding $a_1$, $a_2$ to `f64` perturbs the poles, and $"LP" + "HP" - cal(P)$ then deviates
near DC by a term that scales as $epsilon_"mach" (f_s\/f_c)^2$: $1.22 times 10^(-9)$ for the
fourth-order pair at 15 Hz, 192 kHz. Evaluating the realised coefficients in 60-digit arithmetic
gives the same value, so it is a property of the coefficients, not of the evaluation. The engine
never sums LP and HP; the in-phase property it relies on ($op("Im")("HP"\/cal(P)) = 0$) holds for
any rounded coefficients, measured $6.7 times 10^(-16)$, and keeps its $10^(-9)$ criterion.
