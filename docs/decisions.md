# Design decisions and changes to the original specification

This file records every change to the original specification (`orthogon-spec-en/`, revision 1.0)
and every open point it left that has been decided. The design reference `docs/theory` states
the current design; this file keeps the history: what the original said, what changed, and why.

Numbers marked *(analysis)* were computed with the specification's own Python scripts during the
planning review; numbers marked *(tests)* come from the Rust test suite.

## Changes to the test matrix (Table 5)

### T1 — Row 9, latency, zero-latency part (2026-12-01)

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

### T3 — Row 6, level-difference bound with a Linkwitz–Riley focus (2026-12-01)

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
| D1 | 2026-12-01 | Focus profile normalised to peak 1 (W̃ = W / W_max, closed-form peak). | Original used W, whose peak is 0.972 (LR4) / 0.797 (LR2) at 30–250 Hz, so full width never reached 90°. |
| D2 | 2026-12-01 | With both edges on, fH ≥ 2·fL; the design raises fH to 2·fL otherwise. Confirmed by the owner (2026-12-01). | Not in the original. Bounds the normalisation gain (≤ 1.56 LR4, ≤ 2.25 LR2) and with it the amplification of the FIR kernels' design error. |
| D3 | 2026-12-01 | 12 dB/oct focus uses −HP_L (in-phase LR2 high-pass); LR2 uses first-order sections. | Original wrote HP_L·LP_H for both slopes. |
| D4 | 2026-12-01 | Zero-latency engine: always-on LR4 high-pass at fe on the side, matching all-pass on the mid ("infrasonic guard"). | Without it, DC/infrasound is panned: ILD 1.3 dB at 5 Hz, 6.8 dB at 2 Hz, 32 dB at 0.1 Hz (fe = 10 Hz, 48 kHz, focus off). With it: max ILD 0.17 dB, width at 40 Hz 89.8°, +13 ms group delay at 20 Hz *(analysis)*. |
| D5 | 2026-12-01 | IIR order: auto, least n with ε ≤ 0.1°; manual 6–16 kept. | Original default n = 12 gives ε = 0.194° at 96 kHz, violating the ±0.01 dB per-channel criterion. |
| D6 | 2026-12-01 | Reference monitor processes L and R independently. | Original (P_ref x, P_ref x) collapsed stereo companion tracks to mono. |
| D7 | 2026-12-01 | Latency changes (engine, FIR fe or δ) use fade-out / swap / fade-in (20 ms each); equal-latency changes use the 20 ms equal-gain crossfade. | A crossfade between outputs ΔD apart is a 20 ms echo. |
| D8 | 2026-12-01 | FIR length rule D = ⌈c_δ·fs/fe⌉ with calibrated c_δ = 0.6510 / 1.1012 / 1.2241 / 1.8125 (1 / 0.5 / 0.1 / 0.01 dB), 0.5 % margin on a 6 × 111 grid. | Table 1's 1 dB constant fails at 7 of 12 tested (fs, fe) points; the margin covers off-grid edges. |
| D9 | 2026-12-01 | Two accuracy-edge parameters (FIR default 20 Hz, IIR default 10 Hz); fe ≤ fL/2 shown as a warning, not enforced. | Original had one parameter with two defaults; enforcing would change latency silently. |
| D10 | 2026-12-01 | Width maps linearly, θ = (π/2)·w. Keep-input-side with source Left/Right adds S_in as written. | Original left the mapping open ("cosmetic"). |
| D11 | 2026-12-01 | Own partitioned convolver (uniform, B = 256, shared FDLs for input mid and side, lazy kernel evaluation). | `fft-convolver` resets its input history on every IR change (0.1–0.7 s of wrong side signal per crossfade unless replayed) and needs one convolver per kernel and input; `rt-fft-convolver` is f32-only. |
| D12 | 2026-12-01 | Uniform partitioning only; non-uniform (two-level) partitioning not adopted. | Owner's preference for simple code. Worst case (192 kHz, 5 Hz, 0.01 dB, all kernels): 10.7 % of one core per instance. |
| D13 | 2026-12-01 | SIMD written once against `fearless_simd` (library runtime dispatch); scalar reference kept for tests; no hand-written intrinsics or dispatch. | Owner's instruction. `pulp` comparable; `fearless_simd` chosen for its semver-stable 1.x API, organisation maintenance, zero dependencies and safe API. `rten-simd` lacks f64. |
| D14 | 2026-12-01 | `f64` throughout the DSP core; `f32` only at the host interface. Non-finite input samples replaced by zero. IIR sections carry ±1e-30 dither. | Original required f64 only for IIR state. |
| D15 | 2026-12-01 | Plug-in framework nice-plug (=0.4.2), project licence MIT. | Upstream nih-plug: maintenance mode, egui adapter on egui 0.31 via an archived repository, VST3 bindings GPLv3. nice-plug: egui 0.37, `vst3` 0.3 (MIT/Apache) bindings; a VST3 + CLAP test plug-in builds with MSVC and its dependency tree passes the licence policy. |
| D16 | 2026-12-01 | Vendor "Zinc", CLAP ID `com.zinc.orthogon`; all IDs and vendor strings from one constant (plug-in crate, M2). | Owner's decision. |
| D17 | 2026-12-01 | No internal dry/wet (Mix) parameter; Width is the only control for the amount of widening. Owner's decision. | With the dry path aligned through the reference path, a mix is the same processor at a smaller width (derivation below). |
| D18 | 2026-12-02 | Signal state is cleared on the host's reset, on playback start and stop, and on a position jump while playing; a wrap from the loop end to the loop start is not a jump; ±2 samples count as continuous; a call repeating the previous position is a sub-block of the same buffer. | Owner's requirement (no stale audio). Resetting at loop wraps would cut one latency (66.5 ms at the defaults) out of the end of every loop pass, since delay compensation plays it after the wrap. |
| D19 | 2026-12-02 | Reported tail T = (P + 2)·B samples (latency included); the output is exactly zero once the input has been zero for T samples. | Owner's requirement (renders not truncated). Bound proved from the overlap-save structure and tested (row 13); hosts get it from the last process call. |
| D20 | 2026-12-02 | Saved state carries an integer format version (`state_version` = 1) and is upgraded by a migration chain before it is applied; parameter and enum-variant string IDs are frozen by tests; a golden version-1 state is part of the test suite. | Owner's requirement (old projects keep loading). A state without the field is version 1; a newer one loads what is known. |
| D21 | 2026-12-02 | The convolution block B = 256 is internal and independent of the host's block size; host buffers of any length (1 sample to 2^20 samples tested) give bit-identical output; parameter changes are sample-accurate. | Owner's requirement (FL Studio's variable, sometimes tiny buffers). Tested on the DSP core and through the in-process test host (row 12). |
| D22 | 2026-12-02 | Bypass is latency-compensated: a 20 ms crossfade to the reference path (a pure delay by the latency in the linear-phase engine) with the output gain ramped to 0 dB; it is the host's bypass control. | Constant latency and click-free switching; the bypassed output is the time-aligned input. |
| D23 | 2026-12-02 | Structural parameters (accuracy edge, tolerance, focus, source, monitor) are not host-automatable; width, level law, mono phase, orientation, keep-input-side, output gain and bypass are. | Original table 4 ("Auto." column). |
| D24 | 2026-12-02 | Kernel sets are designed on a worker thread fed by wait-free queues (`rtrb` =0.4.1), woken by `Thread::unpark`; only the newest request is designed; activation designs synchronously. | Real-time rules (no allocation, locking or FFT planning on the audio thread). |
| D25 | 2026-12-02 | Test builds enable nice-plug's `assert_process_allocs` (aborts on any allocation in the process callback); its `nice-assert-no-alloc` crate is BSD-1-Clause, added to the licence allow-list (weaker terms than the allowed BSD-2-Clause; not in release builds). | Checks the real wrapper, not only the DSP core. |
| D26 | 2026-12-02 | Vendor metadata as listed below, all derived from `brand.rs`. Proposals accepted by the owner; placeholders stay until a public release. | Owner's decision. |
| D27 | 2026-12-02 | Orthogon ships as VST3 only. The CLAP entry point is compiled only with the test-only Cargo feature `clap-test-host`, which the test suite enables (self dev-dependency) to drive the real wrapper in-process; the bundler refuses a binary that exports `clap_entry`. | Owner's decision: CLAP cannot be validated in the owner's setup. Keeping the CLAP glue for tests keeps the end-to-end coverage unchanged; the shipped VST3 interface is checked with pluginval (strictness 10) and in FL Studio. |
| D28 | 2026-12-02 | Default level law Balanced, λ = ½ (the −4.5 dB pan-law analogue). Presets named by playback target: "Club / Mono first" (λ = 0), "Balanced" (λ = ½), "Headphones / Streaming first" (λ = 1). The read-outs show the in-band mono-fold and stereo-power level changes side by side. No perceptual compensation term. Implementation and design-document update in M4 (GUI). | Owner's decision. Original: default λ = 0 (mono-locked), presets Mono-locked / Balanced / Power-locked. |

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
