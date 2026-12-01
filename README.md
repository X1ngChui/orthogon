# Orthogon

A mono-safe stereo widener for sub-bass by Zinc. Orthogon places a Hilbert-transformed
(90°-shifted) copy of the signal in the side channel, so the image widens without any phase
cancellation when the mix is folded to mono. Targets: VST3 and CLAP on Windows.

## Repository

| Path | Contents |
|---|---|
| `crates/orthogon-dsp` | DSP core (no plug-in or GUI dependencies), unit and verification tests, benchmarks |
| `crates/orthogon-plugin` | VST3/CLAP plug-in (nice-plug): parameters, engine, saved state; end-to-end tests through an in-process CLAP host |
| `tools/orthogon-tools` | FIR length calibration, figure data, verification and benchmark reports, plug-in bundles |
| `tools/vectors` | Generator for reference test vectors |
| `tools/figures` | Renders the design document's figures (SVG) |
| `docs/theory` | Design reference (Typst): mathematics, algorithms, verification results |
| `docs/decisions.md` | Changes to the original specification and design decisions |

## Common commands

```sh
cargo test --workspace                           # unit, verification and plug-in tests
cargo bench -p orthogon-dsp --bench dsp          # benchmarks
cargo deny check && cargo machete                # licence policy, unused dependencies
cargo run --release -p orthogon-tools -- bundle  # target/bundled/Orthogon.vst3 and Orthogon.clap

# Regenerate the design document's generated content, then build it
# (ORTHOGON_VERIFY_DIR must be an absolute path):
ORTHOGON_VERIFY_DIR="$PWD/target/verification" cargo test --workspace
cargo run --release -p orthogon-tools -- verify-report
cargo run --release -p orthogon-tools -- bench-report      # after cargo bench
cargo run --release -p orthogon-tools -- figure-data
python -B tools/figures/make_figures.py
typst compile docs/theory/main.typ
```

## Installing (Windows)

Copy `target/bundled/Orthogon.vst3` (a folder) to `C:\Program Files\Common Files\VST3` and
`target/bundled/Orthogon.clap` to `C:\Program Files\Common Files\CLAP`, then rescan plug-ins in
the host.

## Licence

MIT, see `LICENSE`.
