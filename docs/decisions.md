# Design decisions and changes to the original specification

This file records every change to the original specification (`orthogon-spec-en/`, revision 1.0)
and every open point it left that has been decided. The design reference `docs/theory` states
the current design; this file keeps the history: what the original said, what changed, and why.

Numbers marked *(analysis)* were computed with the specification's own Python scripts during the
planning review; numbers marked *(tests)* come from the Rust test suite.

## Changes to the test matrix (Table 5)

### T1 — Row 9, latency, zero-latency part (2026-12-01) — superseded by D46 (zero-latency part removed)

- **Original:** "Latency | impulse at n = 0: mid-path peak position | exactly D_tot (FIR), 0 (IIR)".
- **New:** "FIR: mid-path impulse response peaks at exactly D + B, and the reported latency equals
  D + B. IIR: reported latency 0, and the output responds at sample 0 (y[0] = ∏ c_U ≠ 0)."
- **Why:** the IIR mid path U is a dispersive all-pass cascade; its impulse response does not peak
  at sample 0. For n = 12, fe = 10 Hz, 48 kHz: h[0] = 0.0429, peak |h| = 0.681 at n = 4 (0.08 ms)
  *(analysis)*. The original criterion cannot hold for any non-trivial all-pass.

### T2 — Rows 4 and 10, level conservation and peak level, linear-phase engine (2026-12-01)

- **Original:** row 4 "in-band sine: mono and stereo power gains vs. λ | ±0.01 dB of formula";
  row 10 "in-band sine amplitude per channel | A·gM/cos(θ/2) ± 0.01 dB".
- **New:** for the linear-phase engine the reference is the law evaluated with the realised kernel
  amplitudes, |M| = |1 + (gM − 1)·α_a(ω)| and |S| = gS·|A(ω)| (A = A_h, or A_b with focus); the
  tolerance stays ±0.01 dB. The ideal formula is additionally checked at tolerance 0.01 dB. The
  zero-latency engine is checked against the ideal formula.
- **Why:** the Hilbert kernel's amplitude may deviate from 1 by its design tolerance. At 0.1 dB
  (N = 5871, 48 kHz, fe = 20 Hz) *(analysis)*: A(40 Hz) = 1.005016 (+0.0218 dB stereo power at
  θ = 90°), A(50 Hz) = 0.994526 (−0.0238 dB), A(60 Hz) = 1.003203 (+0.0139 dB),
  A(100 Hz) = 0.997686 (−0.0101 dB); max |A − 1| on [40, 20 000] Hz = 0.00654. The original
  criterion therefore fails by construction at the default tolerance. Measured with the new
  reference: worst 3.41e-3 dB (row 4) and 3.41e-3 dB (row 10) *(tests)*.

### T3 — Row 6, level-difference bound with a Linkwitz–Riley focus (2026-12-01) — superseded: row 6 removed (D46)

- **Original:** "IIR, focus on, θ = 90°: ILD over sweep | ≤ bound + 1e-3 dB"; Theorem 6.6 stated
  that the bound "holds globally".
- **New:** "IIR, focus on, θ = 90°: ILD over [fe, fs/2 − fe] ≤ bound + 1e-3 dB; values below fe
  are recorded, not failed." The theorem is restated on [fe, fs/2 − fe].
- **Why:** below fe the pair's phase error grows towards 90°, and the focus profile only
  attenuates it. Maximum ILD on [5 Hz, fs/2 − fe], 48 kHz, n = 12, fH = 250 Hz *(analysis)*:

  | slope | fe / fL (Hz) | max ILD (dB) | bound (dB) |
  |---|---|---|---|
  | LR4 | 5 / 15 | 0.0294 | 0.0294 |
  | LR4 | 10 / 20 | 0.0159 | 0.0159 |
  | LR4 | 15 / 30 | 0.0106 | 0.0106 |
  | LR4 | 20 / 40 | 0.0089 | 0.0077 |
  | LR4 | 30 / 60 | 0.0073 | 0.0047 |
  | LR2 | 10 / 20 | 0.1561 | 0.0159 |
  | LR2 | 10 / 30 | 0.0719 | 0.0159 |
  | LR2 | 15 / 30 | 0.1596 | 0.0106 |
  | LR2 | 20 / 40 | 0.1486 | 0.0077 |
  | LR2 | 30 / 60 | 0.1336 | 0.0047 |

### T4 — Row 7, Linkwitz–Riley identities (2026-12-02, owner's decision) — superseded: row 7 removed (D46, D47)

- **Original:** "cascaded LR responses on a dense grid | both |LP + HP − P| and |Im(HP/P)| ≤ 1e-9".
- **New:** "cascaded LR responses on a dense grid | |Im(HP/P)| ≤ 1e-9 and |LP + HP − P| ≤ 1e-8"
  (second order: |Im(−HP/P)| ≤ 1e-9 and |LP − HP − P| ≤ 1e-8).
- **Why:** the sum identity is exact for the ideal sections, but rounding a1 and a2 to `f64`
  perturbs the poles, and LP + HP − P then deviates near DC by a term that scales as
  ε_mach·(fs/fc)². Grid: fc ∈ {5, 15, 30, 100, 250, 1000, 2000} Hz, fs ∈ {44.1, 48, 96, 192} kHz,
  20 000 log-spaced points from 1 Hz to 0.999·fs/2.
  - With the original criterion 117 of 118 cases passed; the fourth-order pair at 15 Hz,
    192 kHz gave |LP + HP − P| = 1.22e-9 *(tests)*.
  - The realised `f64` coefficients were evaluated again in 60-digit arithmetic (Python
    `decimal`, series cos/sin): the deviation is 2.44e-9 with the textbook low-pass numerator and 1.22e-9 with the exact-DC
    numerator of D31, the same as the `f64` evaluation. It is a property of the rounded
    coefficients, not of the evaluation, and remains for any evaluation precision.
  - Removing it would need a differently conditioned section structure (for example coupled-form
    or δ-operator sections), more complex code with no audible benefit.
  - The engine never sums LP and HP. What it relies on is that Q/P is real (the focus filter is in
    phase with its all-pass), and that holds for any rounded coefficients: |Im(HP/P)| ≤ 6.7e-16
    in every case *(tests)*, so its criterion stays at 1e-9.
- **Measured with the new criterion:** all 118 cases pass; worst |LP + HP − P| = 1.22e-9 (LR4,
  15 Hz, 192 kHz; 12 % of the limit), next 6.4e-10 (LR4, 5 Hz, 96 kHz); worst
  |Im(HP/P)| = 6.7e-16 *(tests)*.

### T5 — Rows 9, 11, 12, 13, 15 and the benchmark: inputs adapted to the final parameter set (2026-12-02)

Criteria unchanged; only test inputs follow the removed and changed parameters (D50–D52).

- **Removed parameters:** Source (Left/Right input selection) and the Side monitor no longer
  exist. Rows 11–13 no longer use them in their random structural changes, event scripts and
  monitor lists; row 12's Side event became a Mono event.
- **Kernel sizes:** engines are sized for the longest kernel the Low reach range allows (5 Hz at
  0.1 dB). The DSP tests keep the other tolerances (1, 0.5, 0.01 dB) as inputs within that size,
  since the DSP core still accepts them. The two cases that exceeded it (5 Hz at 0.01 dB, rows 11
  and 13) now use 5 Hz at 0.1 dB, the product's worst case. Row 13 through the plug-in loads
  Low reach 5 Hz instead of fe = 15 Hz at 0.01 dB.
- **Row 9:** additionally checks the latency computed from the specification without designing
  it (what the editor shows live) against D + B. This adds a check; nothing is loosened.
- **Row 15:** the golden states of M2–M4 builds are removed (D52). The row checks a state with
  every parameter and persisted field changed from its default, the round trip, the version
  field, a state without a version, a newer state, and the parameter hashes.
- **Benchmark worst case:** 192 kHz, 5 Hz, 0.1 dB (was 0.01 dB).

### Interpretations (no change of criterion)

- Row 1 "relative" means relative to max|x| (a per-sample relative error is undefined at zero
  crossings).
- Row 2 "all parameter grids" means grids with φ0 = 0, the theorem's hypothesis. The per-frequency
  ILD of the static, LTI processor is measured from its left/right impulse responses, which
  determine it at every frequency (equivalent to a sweep, without the sweep's windowing error).
- Row 3 runs with the focus band off: the theorem requires W = 1 on the input's support.
- Row 9, FIR: run with φ0 = 0 (for φ0 near 90° the Hilbert term moves the peak to D ± 1).

## Design decisions

| ID | Date | Decision | Original / reason |
|---|---|---|---|
| D1 | 2026-12-01 | **Superseded by D47** (focus band removed). Focus profile normalised to peak 1 (W̃ = W / W_max, closed-form peak). | Original used W, whose peak is 0.972 (LR4) / 0.797 (LR2) at 30–250 Hz, so full width never reached 90°. |
| D2 | 2026-12-01 | **Superseded by D47** (focus band removed). With both edges on, fH ≥ 2·fL; the design raises fH to 2·fL otherwise. Confirmed by the owner (2026-12-01). | Not in the original. Bounds the normalisation gain (≤ 1.56 LR4, ≤ 2.25 LR2) and with it the amplification of the FIR kernels' design error. |
| D3 | 2026-12-01 | **Superseded by D47** (focus band removed). 12 dB/oct focus uses −HP_L (in-phase LR2 high-pass); LR2 uses first-order sections. | Original wrote HP_L·LP_H for both slopes. |
| D4 | 2026-12-01 | **Superseded by D46** (zero-latency engine removed). Zero-latency engine: always-on LR4 high-pass at fe on the side, matching all-pass on the mid ("infrasonic guard"). | Without it, DC/infrasound is panned: ILD 1.3 dB at 5 Hz, 6.8 dB at 2 Hz, 32 dB at 0.1 Hz (fe = 10 Hz, 48 kHz, focus off). With it: max ILD 0.17 dB, width at 40 Hz 89.8°, +13 ms group delay at 20 Hz *(analysis)*. |
| D5 | 2026-12-01 | **Superseded by D46** (zero-latency engine removed). IIR order: auto, least n with ε ≤ 0.1°; manual 6–16 kept. | Original default n = 12 gives ε = 0.194° at 96 kHz, violating the ±0.01 dB per-channel criterion. |
| D6 | 2026-12-01 | **Superseded by D46** (reference mode is no longer a user setting; the reference path remains the bypass path, a pure delay). Reference monitor processes L and R independently. | Original (P_ref x, P_ref x) collapsed stereo companion tracks to mono. |
| D7 | 2026-12-01 | *(Engine switches: superseded by D46; the rule still applies to changes of fe and δ.)* Latency changes (engine, FIR fe or δ) use fade-out / swap / fade-in (20 ms each); equal-latency changes use the 20 ms equal-gain crossfade. | A crossfade between outputs ΔD apart is a 20 ms echo. |
| D8 | 2026-12-01 | FIR length rule D = ⌈c_δ·fs/fe⌉ with calibrated c_δ = 0.6510 / 1.1012 / 1.2241 / 1.8125 (1 / 0.5 / 0.1 / 0.01 dB), 0.5 % margin on a 6 × 111 grid. | Table 1's 1 dB constant fails at 7 of 12 tested (fs, fe) points; the margin covers off-grid edges. |
| D9 | 2026-12-01 | **Superseded by D46** (one accuracy-edge parameter, `fir_edge`, "Accurate down to"), **then D51** (Low reach, `low_reach`). Two accuracy-edge parameters (FIR default 20 Hz, IIR default 10 Hz); fe ≤ fL/2 shown as a warning, not enforced. | Original had one parameter with two defaults; enforcing would change latency silently. |
| D10 | 2026-12-01 | *(Source clause: superseded by D51, the source is always the input mid.)* Width maps linearly, θ = (π/2)·w. Keep-input-side with source Left/Right adds S_in as written. | Original left the mapping open ("cosmetic"). |
| D11 | 2026-12-01 | Own partitioned convolver (uniform, B = 256, shared FDLs for input mid and side, lazy kernel evaluation). | `fft-convolver` resets its input history on every IR change (0.1–0.7 s of wrong side signal per crossfade unless replayed) and needs one convolver per kernel and input; `rt-fft-convolver` is f32-only. |
| D12 | 2026-12-01 | Uniform partitioning only; non-uniform (two-level) partitioning not adopted. | Owner's preference for simple code. Worst case (192 kHz, 5 Hz, 0.01 dB, all kernels): 10.7 % of one core per instance; since D51 (tolerance fixed at 0.1 dB) the worst case is 192 kHz, Low reach 5 Hz, both kernels: 4.3 % *(bench, 2026-12-02)*. |
| D13 | 2026-12-01 | SIMD written once against `fearless_simd` (library runtime dispatch); scalar reference kept for tests; no hand-written intrinsics or dispatch. | Owner's instruction. `pulp` comparable; `fearless_simd` chosen for its semver-stable 1.x API, organisation maintenance, zero dependencies and safe API. `rten-simd` lacks f64. |
| D14 | 2026-12-01 | *(The IIR dither: superseded by D46.)* `f64` throughout the DSP core; `f32` only at the host interface. Non-finite input samples replaced by zero. IIR sections carry ±1e-30 dither. | Original required f64 only for IIR state. |
| D15 | 2026-12-01 | Plug-in framework nice-plug (=0.4.2), project licence MIT. | Upstream nih-plug: maintenance mode, egui adapter on egui 0.31 via an archived repository, VST3 bindings GPLv3. nice-plug: egui 0.37, `vst3` 0.3 (MIT/Apache) bindings; a VST3 + CLAP test plug-in builds with MSVC and its dependency tree passes the licence policy. |
| D16 | 2026-12-01 | Vendor "Zinc", CLAP ID `com.zinc.orthogon`; all IDs and vendor strings from one constant (plug-in crate, M2). | Owner's decision. |
| D17 | 2026-12-01 | No internal dry/wet (Mix) parameter; Width is the only control for the amount of widening. Owner's decision. | With the dry path aligned through the reference path, a mix is the same processor at a smaller width (derivation below). |
| D18 | 2026-12-02 | Signal state is cleared on the host's reset, on playback start and stop, and on a position jump while playing; a wrap from the loop end to the loop start is not a jump; ±2 samples count as continuous; a call repeating the previous position is a sub-block of the same buffer. | Owner's requirement (no stale audio). Resetting at loop wraps would cut one latency (66.5 ms at the defaults) out of the end of every loop pass, since delay compensation plays it after the wrap. |
| D19 | 2026-12-02 | Reported tail T = (P + 2)·B samples (latency included); the output is exactly zero once the input has been zero for T samples. | Owner's requirement (renders not truncated). Bound proved from the overlap-save structure and tested (row 13); hosts get it from the last process call. |
| D20 | 2026-12-02 | *(Golden state: superseded by D52; version 1 is now the first-release format.)* Saved state carries an integer format version (`state_version` = 1) and is upgraded by a migration chain before it is applied; parameter and enum-variant string IDs are frozen by tests; a golden version-1 state is part of the test suite. | Owner's requirement (old projects keep loading). A state without the field is version 1; a newer one loads what is known. |
| D21 | 2026-12-02 | The convolution block B = 256 is internal and independent of the host's block size; host buffers of any length (1 sample to 2^20 samples tested) give bit-identical output; parameter changes are sample-accurate. | Owner's requirement (FL Studio's variable, sometimes tiny buffers). Tested on the DSP core and through the in-process test host (row 12). |
| D22 | 2026-12-02 | Bypass is latency-compensated: a 20 ms crossfade to the reference path (a pure delay by the latency in the linear-phase engine) with the output gain ramped to 0 dB; it is the host's bypass control. | Constant latency and click-free switching; the bypassed output is the time-aligned input. |
| D23 | 2026-12-02 | *(List superseded by D51: the only structural parameter is Low reach.)* Structural parameters (accuracy edge, tolerance, focus, source, monitor) are not host-automatable; width, level law, mono phase, orientation, keep-input-side, output gain and bypass are. | Original table 4 ("Auto." column). |
| D24 | 2026-12-02 | Kernel sets are designed on a worker thread fed by wait-free queues (`rtrb` =0.4.1), woken by `Thread::unpark`; only the newest request is designed; activation designs synchronously. | Real-time rules (no allocation, locking or FFT planning on the audio thread). |
| D25 | 2026-12-02 | Test builds enable nice-plug's `assert_process_allocs` (aborts on any allocation in the process callback); its `nice-assert-no-alloc` crate is BSD-1-Clause, added to the licence allow-list (weaker terms than the allowed BSD-2-Clause; not in release builds). | Checks the real wrapper, not only the DSP core. |
| D26 | 2026-12-02 | Vendor metadata as listed below, all derived from `brand.rs`. Proposals accepted by the owner; placeholders stay until a public release. | Owner's decision. |
| D27 | 2026-12-02 | Orthogon ships as VST3 only. The CLAP entry point is compiled only with the test-only Cargo feature `clap-test-host`, which the test suite enables (self dev-dependency) to drive the real wrapper in-process; the bundler refuses a binary that exports `clap_entry`. | Owner's decision: CLAP cannot be validated in the owner's setup. Keeping the CLAP glue for tests keeps the end-to-end coverage unchanged; the shipped VST3 interface is checked with pluginval (strictness 10) and in FL Studio. |
| D28 | 2026-12-02 | *(Names superseded by D49, "Level anchor"; the restoring of λ = 0 from earlier projects is moot after D52.)* Default level law Balanced, λ = ½ (the −4.5 dB pan-law analogue). Presets named by playback target: "Club / Mono first" (λ = 0), "Balanced" (λ = ½), "Headphones / Streaming first" (λ = 1). The read-outs show the in-band mono-fold and stereo-power level changes side by side. No perceptual compensation term. Implemented in M4: a saved λ is restored as saved, so projects saved with the former default λ = 0 keep it *(tests: row 15)*. The side-by-side level read-out was later removed at the owner's request (D44): the output meters show the mono and stereo levels, and the slider's text names the setting ("Balanced", "Mono 40 %", "Mono first"). | Owner's decision. Original: default λ = 0 (mono-locked), presets Mono-locked / Balanced / Power-locked. |
| D29 | 2026-12-02 | **Superseded by D46.** A new zero-latency coefficient set first runs alongside the active configuration for its warm-up (the slowest pole decays by 80 dB: 0.23–0.96 s at 48 kHz), then is crossfaded in (20 ms); a newer design replaces one still warming up; a reset switches at once. Engine switches: linear phase → zero latency warms up, then fades out/in; zero latency → linear phase fades out/in at once (the FIR history is kept current while the IIR engine runs). | IIR filters start at rest: without the warm-up the crossfade would carry the response to the missing history, comparable to the signal for hundreds of milliseconds. Measured residual against ideal fades: ≤ 9.1e-6 of the input peak (−101 dB), row 16 *(tests)*. Delay accepted by the owner for these non-automatable parameters (2026-12-02); the editor shows an "updating" state on the affected control while a design warms up (M4). |
| D30 | 2026-12-02 | *(Kept after D46, with a general rationale: no subnormal `f32` value reaches the host.)* Output samples below 1e-20 (−400 dBFS) are set to zero. | The zero-latency engine's ±1e-30 anti-denormal dither must not reach the host as subnormal `f32` values; silent input gives exactly zero output once the response has decayed below −400 dBFS, for both engines. |
| D31 | 2026-12-02 | **Superseded by D46/D47** (no Linkwitz–Riley sections remain). Linkwitz–Riley low-pass numerators are taken from the rounded denominator (`b0 = (1 + a1 + a2)/4`, first order `(1 + a1)/2`), so the DC gain is exactly 1. Responses are evaluated as an expansion about z = 1. | At low fc/fs the textbook `b0` leaves a DC-gain error of order ε_mach·(fs/fc)² (1.2e-9 at 15 Hz, 192 kHz), which breaks LP + HP = P by as much; the polynomial form of the response loses up to 1e-8 near DC. |
| D32 | 2026-12-02 | **Superseded by D46.** Zero-latency tail = samples for the slowest pole of any section to decay by 120 dB; linear-phase tail unchanged (D19). | Owner's requirement (renders not truncated). Measured: largest output after the tail ≤ 1.3e-7 of the input peak (row 13) *(tests)*. |
| D33 | 2026-12-02 | **Superseded by D46** (IDs reserved; the reserved list was dropped by D52). Parameters added (append-only IDs): `engine` (linear phase / zero latency, default linear phase), `iir_edge` (5–60 Hz, default 10 Hz), `iir_auto_order` (default on) and `iir_order` (6–16, default 12). | Original table 4; D5 (automatic order). An on/off switch plus a range keeps "auto" out of the numeric range. |
| D34 | 2026-12-02 | **Superseded by D46** (bypass is the delayed input). Bypass with the zero-latency engine crossfades to its reference path (the all-pass U·P), as in reference mode, not to the dry input. | Keeps a bypassed track phase-aligned with companion tracks in reference mode and keeps the bypass click-free; the latency is 0 either way. Confirmed by the owner (2026-12-02): the design reference and the editor's bypass tooltip state that this bypass is phase-aligned with the processed signal, and that a host bypass which removes the plug-in from the path gives the untouched input. |
| D35 | 2026-12-02 | Editor in egui 0.37 through `nice-plug-egui` =0.6.0 (ISC, OpenGL). One fixed canvas of 680 × 448 points (960 × 600, then 960 × 480, before D44 and D47), enlarged as a whole by a UI scale of 75–250 % on top of the display scale the host or system reports; the scale is saved with the project (persisted field `ui_scale`, appended to the frozen list). Everything is drawn as vectors; egui rasterises text at the window's pixel density. | Sharp at every scale on a 4K monitor (owner's requirement); one layout to test. |
| D36 | 2026-12-02 | Typeface Inter 4.1 (Regular, Medium, SemiBold), embedded; SIL Open Font License 1.1, licence text in `crates/orthogon-plugin/assets/fonts/OFL.txt`. | A neutral sans-serif in the manner of `ui-ref/`; the OFL allows embedding in software. |
| D37 | 2026-12-02 | Display data leaves the audio thread through atomics and wait-free queues (`rtrb`): output peaks, the measured correlation (exponential, 0.3 s), scope samples at 12 kHz (only while the editor is open) and the engine status (when it changes). A full queue drops data; nothing on the audio thread allocates, locks or waits. | Real-time rules. |
| D38 | 2026-12-02 | While a structural change is applied (designed, warmed up and crossfaded), the editor shows the control that caused it as "updating" (pulsing outline) and "updating…" next to the latency, until the engine reports the new design active. | Owner's request: the 0.2–1 s warm-up of the zero-latency engine (D29) must not look like an unresponsive control. |
| D39 | 2026-12-02 | Editor tooling: a preview app (`cargo run --release -p orthogon-plugin --example preview`) runs the editor without a host, with the real engine on a test bass line; `orthogon-tools screenshot` renders the editor headless (CPU rasteriser of egui's triangles, blended like egui's OpenGL renderer). Editor tests: every parameter has a control, the layout stays inside the canvas at 75–250 %, mouse input reaches the parameters, the "updating" state ends. | Screenshots at exact scales without a GPU or a host; the tests run in CI-like conditions. |
| D40 | 2026-12-02 | **Superseded by D46.** The default engine is zero latency; the linear-phase engine is the editor's "Phase-exact mode" (Advanced), with its latency shown live. Saved-state version 2: a version-1 state without an `engine` entry (saved by M2, before the parameter existed) is migrated to linear phase; states that store the engine keep it *(tests: row 15, state unit tests)*. Plug-in integration rows 12–14 now load the linear-phase engine explicitly for their linear-phase cases (wording of row 13: "for the linear-phase defaults"); criteria unchanged. | Owner's decision. Old projects must sound as before. |
| D41 | 2026-12-02 | **Superseded by D50** (Mono audition, editor-only; Phase match by D46). Monitor: Mono and Side are listening aids, reset to Stereo whenever a state is loaded; Reference (shown as "Phase match") is a working mode of companion tracks and is saved. While Mono or Side is on, the Output section has an amber outline and the top bar shows "Monitoring: Mono/Side"; while Phase match is on, a blue "Phase match" label, and the Stereo/Mono/Side switch is inactive. Phase match is set in the Advanced drawer. | Owner's decision (monitor safety); a project must never open in an audition mode, but a companion track must keep its role. |
| D42 | 2026-12-02 | *(Source removed by D51; keys renamed and format reset by D52.)* Presets: musical settings only (width, mono/stereo priority, phase rotation, swap sides, keep original stereo, output, source; until D47 also the focus band), never the accuracy settings, monitor, bypass or editor size, so loading a preset never changes the latency. Six read-only factory presets, each with a plain-language description (Default, Club sub, Headphones wide, Gentle, Subtle, Classic quadrature; after D47, without focus presets). User presets: one JSON file per preset (`format` "orthogon-preset", `version` 1, keys = frozen parameter IDs, enum values = frozen variant IDs; missing keys take defaults, unknown keys are ignored) in `Documents\Zinc\Orthogon\Presets`, named by the preset. Browser in the top bar: previous/next, list, save, save as, rename, delete (with confirmation), show folder; "*" marks changed settings. Presets are read, written and applied by the editor through the host (one gesture per changed parameter); the preset in use is saved with the project (persisted field `preset`). FL Studio's own presets (the whole state) are unaffected. | Owner's requirement and answers (2026-12-02). |
| D43 | 2026-12-02 | Quadrature scope: vertical M = (L + R)/2, horizontal S = (L − R)/2 with +S to the left (L = M + S on the upper-left diagonal), one gain for both axes; input low-passed at 100 Hz, 24 dB/oct (or at the focus high edge if lower); trace fully bright for 60 ms and faded out by 150 ms, so a periodic signal shows no open end. Tested: a pure tone is a circle at 100 % (radius within 1 %), an ellipse with axis ratio tan(θ/2) at 50 % (within 1 %) and a vertical line at 0 %, in both engines. | Owner's feedback (geometry, harmonics, gap, labels). |
| D44 | 2026-12-02 | *(Slider: see D49; monitor: see D50.)* No theoretical or derived values in the editor (no cos θ, λ, FIR length or tolerance, accuracy-edge label, sample counts); only controls, meters and plain-language labels. Layout regrouped into sections, each a display above its controls (stereo image: scope, correlation, width, mono/stereo priority slider; output: meters, output, monitor; until D47 also width across frequency with the focus controls); the read-out strip is removed; the Advanced drawer covers the controls row. Latency in milliseconds only while non-zero; correlation red only below −0.1; width shown without decimals; the help bar is empty unless a control is hovered; editor size in a gear menu. A layout test checks, at every Windows display scale 100–200 % combined with every UI scale, that no two texts overlap and that every text lies inside one region. | Owner's feedback on the first screenshots. |
| D45 | 2026-12-02 | **Naming rule (standing, for all current and future parameters and controls):** every parameter and control has a user-friendly display name and a one-sentence plain-language description, used in the editor, its hover help and the parameter list the host shows for automation. Parameter IDs stay frozen; only display names and descriptions change. Descriptions live in `params::DESCRIPTIONS`; a test fails if a parameter has none. | Owner's rule (2026-12-02). |
| D46 | 2026-12-02 | *(Reserved IDs, state version 3 and golden states: superseded by D52.)* **The zero-latency (IIR) engine is removed**; the linear-phase engine is the only engine. Removed with it: the elliptic quadrature pair and its coefficient design, the infrasonic guard, the order and automatic-order parameters, the warm-up before a crossfade, the zero-latency bypass behaviour, Phase match (reference mode as a user setting) and the engine switch. Parameter IDs `engine`, `iir_edge`, `iir_auto_order`, `iir_order` and the monitor value `reference` are reserved forever. Saved-state version 3: a state of any earlier version loads with the linear-phase engine, without focus, in normal operation (monitor `reference` becomes `stereo`); golden states from M2, M3 and M4 builds are tested (row 15). Test-matrix rows 5–8 and 16 and the zero-latency halves of rows 3, 4, 9, 10, 11–14 are removed; the remaining rows keep their numbers. | Owner's decision: the target users make bass music offline, not live, so zero latency is not worth its costs: a dispersive mid path (group delay 29.6 ms at 20 Hz with the guard), the need for Phase match on companion tracks, and phase problems with external crossovers. Host delay compensation aligns other tracks with the linear-phase engine. What was built and measured is summarised in the design reference, appendix "Alternatives considered". |
| D47 | 2026-12-02 | *(Reserved IDs: dropped by D52.)* **The focus band is removed**, with its Linkwitz–Riley filters, the edge rule (D2), the normalisation (D1), the focus parameters (IDs `focus`, `focus_low_on`, `focus_low`, `focus_high_on`, `focus_high`, `focus_slope` reserved) and the "Width across frequency" plot. Band-limited widening is done by routing: a crossover, then Orthogon on the low band. | Owner's decision: with only the linear-phase engine, the host's delay compensation keeps crossover bands aligned, so an internal band filter adds parameters and code without adding capability. |
| D48 | 2026-12-02 | Correlation meter: the Pearson correlation of the output, integrated with a 0.3 s exponential time constant (audio thread), shown on a −1 … +1 scale with a centre mark at 0 as a bar from 0. Colour changes continuously: neutral at and above 0, blending to amber at −0.25 and to red at −1 (no threshold). A min-hold marker keeps the lowest value for 2 s, then returns to the current value at 0.5 per second. | Owner's requirement: a correlation reading fluctuates with the music, so a colour switch at a fixed value misleads; the integration time makes the bar readable, the hold keeps short negative excursions visible. The values follow common practice for correlation meters. |
| D49 | 2026-12-02 | **Level anchor.** The level-law slider is named "Level anchor" in the editor and the host (ID `level_anchor`); its ends are labelled "Mono" (blue) and "Stereo" (amber). Hover text: "Choose which playback keeps its original level as the width increases: mono (club and phone playback) or stereo (headphones). In the middle, both share the difference." No permanent value text: a read-out appears only while the slider is hovered or dragged ("Centre", "Mono 40 %", "Stereo"). The centre is a detent with a small tick on the track; while the handle sits on it, marks above and below the handle show it. | Owner's decision: the name says what the control does, which playback keeps its level. |
| D50 | 2026-12-02 | **Mono audition instead of a monitor mode.** Listening is not a parameter: one "Mono" button in the Output header. Press and hold: the mono sum while held. A click (shorter than 0.3 s) keeps it on; a second click releases it. While it is on, the Output section has an amber outline and the top bar shows "Monitoring: Mono". Editor-only: not automatable, not a host parameter, never saved with the project or in presets; it ends when the editor closes. The Side audition and the Stereo/Mono/Side selector are removed; the freed space gives the meters and the output knob more room. Hover text: "Hold to hear the mono sum; click to keep it on." | Owner's decision (monitor safety): a project can never open in a listening aid, and no listening aid stays on unseen. |
| D51 | 2026-12-02 | **Low reach; fixed tolerance; no Source.** One structural control, "Low reach" (ID `low_reach`), continuous from 5 to 60 Hz, default 20 Hz, shown as e.g. "20 Hz". It replaces "Accurate down to" and "Precision". The Hilbert tolerance is fixed at 0.1 dB, so Low reach alone sets the latency (66.5 ms at the default, 48 kHz). The Advanced drawer shows the resulting latency next to Low reach, computed from the value without designing and updated while it changes. A new value is acted on only after it has been unchanged for 0.25 s: only the settled value is designed, a finished design that is no longer wanted is discarded, and the latency reported to the host changes once (redesign and fades as in D7) *(tests: editor, `low_reach_drag_is_designed_once_it_settles`)*. Hover text: "How far down the widening fully reaches. Lower values widen deeper bass accurately but add latency; the host compensates it automatically." Source (Both / Left / Right) is removed: the widened signal is always the input mid. The drawer has three groups: Input (Keep original stereo), Image (Swap sides, Phase rotation), Quality (Low reach, latency). | Owner's decision. Why 0.1 dB: at equal latency it gives the lowest frequency down to which the widening is accurate (derivation below). A three-step "Quality" selector (35 / 20 / 10 Hz, all 0.1 dB) was planned first and replaced by the continuous control before it was released. |
| D52 | 2026-12-02 | **No backward compatibility before the first release.** The saved-state format and the preset format are reset to version 1, defined by the final parameter set. Removed: the migration chain, the golden states of M2–M4 builds and the lists of reserved IDs. Kept: the versioning mechanism (version field, migration chain mechanism, newer-version and missing-version handling) and its tests. Parameter IDs renamed to describe the final parameters: `width`, `level_anchor`, `phase_rotation`, `swap_sides` (on/off; was the enum `orientation`), `keep_stereo`, `output_gain`, `low_reach`, `bypass`; persisted fields `state_version`, `ui_scale`, `preset`. They are frozen from the first release on (`tests/frozen_ids.rs`). | Owner's decision: nothing has been released, so no project or preset needs to keep loading. |
| D53 | 2026-12-02 | **Editor refinements before the first release.** (1) The Level anchor slider has the title "LEVEL ANCHOR" in the style of the knob labels, level with "WIDTH"; the end labels and the lean read-out are unchanged (the slider moved up 8 points so the read-out clears the title). (2) The top bar no longer shows the latency; it is shown only next to Low reach in the Advanced drawer. "Updating…" stays in the top bar while a change is applied. (3) The Low reach knob has a neutral arc: blue means mono everywhere else. (4) Every hover text fits on one line of the help bar at 100 % (440 points; a test measures them all); the long texts were shortened, e.g. Level anchor: "Which playback keeps its level as width grows: mono (club, phone) or stereo (headphones)."; Low reach: "How far down the widening fully reaches; lower adds latency, which the host compensates." (hover texts of D49 and D51 superseded). | Owner's feedback on the final screenshots: without a title, "Mono … Stereo" read like a width control; the latency was shown twice; blue suggested mono; two-line help text crowded the buttons. |

### Interpretations (zero-latency engine)

- Row 9 (T1 wording "y[0] = ∏ c_U"): the mid path is U·P_f, which since D4 always includes the guard's all-pass (and the focus all-passes when focus is on), so the first output sample is ∏ c_U · ∏ b0(P_f). Measured: equal to 3.5e-16 relative.
- Rows 4 and 10: the sine is placed where the profile is 1 (the profile peak with focus, above 10·fe without).
- Rows 1, 8 and 9 (zero-latency part): since the default level law became λ = ½ (D28), these tests start their processors at λ = 0 explicitly. Their properties assume λ = 0 from the first sample; starting from the default would ramp λ from ½ to 0 during the first 20 ms. Criteria and inputs are unchanged.
- Row 11, silence after a burst: a recursive filter does not reach exact zero after its tail. The check is: at most 1e-6 of full scale after the reported tail, and exactly zero in the last second of the 60 s (D30).

## Vendor metadata

All strings are derived from the constants `VENDOR = "Zinc"` and `PRODUCT = "Orthogon"` in
`crates/orthogon-plugin/src/brand.rs`.

| Item | Value | Status |
|---|---|---|
| Vendor | Zinc | decided |
| Product name, bundle name | Orthogon, `Orthogon.vst3` | decided |
| Reverse-domain ID | `com.zinc.orthogon` (CLAP ID of the test host only) | decided |
| VST3 class ID | `AF8DC568-B11C-67A4-E7B8-4125E067B231` (random, generated once) | fixed forever |
| Web site (VST3 factory) | `https://zinc.invalid/orthogon` | *placeholder* until a public release |
| Support e-mail (VST3 factory) | `support@zinc.invalid` | *placeholder* until a public release |
| Description | "Mono-safe quadrature stereo widener for sub-bass" | accepted |
| Version | 0.1.0 (workspace version) | accepted |
| VST3 categories | Fx, Spatial, Stereo | accepted |

## Derivations

### D51 — Why the tolerance is fixed at 0.1 dB

For three latencies (about 40, 66.5 and 125 ms at 48 kHz), each calibrated tolerance was paired
with the accuracy edge whose latency D + B comes closest, and the realised kernel amplitude A(f)
was measured (`orthogon-tools compare-tolerances`). The columns give the lowest frequency above
which |A − 1| stays within 0.1, 0.5 and 1 dB, and the frequencies at which the widening has
fallen by 1 and 3 dB *(analysis)*:

| Latency | Tolerance | Edge (Hz) | Latency (ms) | 0.1 dB (Hz) | 0.5 dB (Hz) | 1 dB (Hz) | −1 dB (Hz) | −3 dB (Hz) |
|---|---|---|---|---|---|---|---|---|
| ≈ 40 ms | 1 dB | 19.0 | 39.6 | 249.2 | 46.4 | 19.0 | 7.5 | 5.6 |
| | 0.5 dB | 32.0 | 39.8 | 161.6 | 32.0 | 16.9 | 8.7 | 6.4 |
| | **0.1 dB** | 35.5 | 39.8 | **35.5** | **14.2** | **12.6** | 12.6 | 8.8 |
| | 0.01 dB | 52.5 | 39.9 | 23.5 | 19.4 | 16.8 | 16.8 | 11.4 |
| ≈ 66.5 ms | 1 dB | 10.5 | 67.3 | 137.8 | 25.7 | 10.5 | 4.2 | 3.1 |
| | 0.5 dB | 18.0 | 66.5 | 90.9 | 18.0 | 9.5 | 4.9 | 3.6 |
| | **0.1 dB** | 20.0 | 66.5 | **20.0** | **8.0** | **7.1** | 7.1 | 5.0 |
| | 0.01 dB | 29.5 | 66.8 | 13.2 | 10.9 | 9.4 | 9.4 | 6.4 |
| ≈ 125 ms | 1 dB | 5.5 | 123.7 | 72.2 | 13.5 | 5.5 | 2.2 | 1.6 |
| | 0.5 dB | 9.0 | 127.7 | 45.5 | 9.0 | 4.8 | 2.5 | 1.8 |
| | **0.1 dB** | 10.0 | 127.8 | **10.0** | **4.0** | **3.6** | 3.6 | 2.5 |
| | 0.01 dB | 15.0 | 126.2 | 6.7 | 5.5 | 4.8 | 4.8 | 3.3 |

- Within 0.5 dB and within 1 dB (audibly the same widening), 0.1 dB reaches lowest at every
  latency.
- Looser tolerances only push the −1 and −3 dB points lower, by letting the passband ripple grow
  up to the stated tolerance (up to 249 Hz before A is within 0.1 dB at 1 dB tolerance).
- 0.01 dB is accurate within 0.1 dB a little lower, but at a higher edge, so it widens less of the
  lowest octave.


### D17 — A dry/wet mix is a width setting

Notation as in the design reference (`docs/theory`, chapter "The quadrature widening law"):
c = R_φ0·P_ref (rotation and reference path), W̃ the normalised focus profile, X the source,
S_in the input side. The law's output with gains (gM, gS) and keep-input-side gain κ is

    M = c·(X + (gM − 1)·W̃·X),    S = σ·gS·c·H·W̃·X + κ·c·S_in.

The dry signal aligned through the reference path is the same processor at θ = 0 with κ = 1
(gM = 1, gS = 0): M_dry = c·X, S_dry = c·S_in. Both outputs are affine in (gM − 1, gS, κ), so for a
mix amount m ∈ [0, 1]

    (1 − m)·dry + m·wet = law with  gM' = 1 + m·(gM − 1),  gS' = m·gS,  κ' = (1 − m) + m·κ.

- **Defaults (λ = 0, κ = 1):** gM = 1, so gM' = 1, κ' = 1 and gS' = m·tan(θ/2) = tan(θ'/2). The mix
  is *exactly* the width θ' = 2·arctan(m·tan(θ/2)), at every frequency, with focus on or off and
  for any φ0 and σ. Example: θ = 90°, m = 0.5 gives θ' = 53.13°.
- **λ > 0:** the mixed gains are another point of the (gM, gS) plane with effective width
  tan(Θ'/2) = gS'·W̃ / (1 + (gM' − 1)·W̃) < tan(Θ/2). Where W̃ = 1 the generated image (correlation
  cos Θ', phase difference, zero level difference, mono-minus-stereo gap 20·log10 cos(Θ'/2)) is that
  of width θ' = 2·arctan(gS'/gM'); only the level differs, and level is what Level law and Output
  gain control.
- **κ = 0:** the mix would re-inject (1 − m)·S_in, the input side that "keep input side = off"
  exists to remove.

A Mix control therefore offers no image that Width does not, and with the defaults it is only a
re-parametrisation of Width.
