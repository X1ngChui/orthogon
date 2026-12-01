# Orthogon

A mono-safe stereo widener for sub-bass by Zinc. Orthogon places a Hilbert-transformed
(90°-shifted) copy of the signal in the side channel, so the image widens without any phase
cancellation when the mix is folded to mono. Targets: VST3 and CLAP on Windows.

## Repository

| Path | Contents |
|---|---|
| `crates/orthogon-dsp` | DSP core (no plug-in or GUI dependencies), unit and verification tests, benchmarks |
| `tools/orthogon-tools` | FIR length calibration, figure data, verification and benchmark reports |
| `tools/vectors` | Generator for reference test vectors |
| `tools/figures` | Renders the design document's figures (SVG) |
| `docs/theory` | Design reference (Typst): mathematics, algorithms, verification results |
| `docs/decisions.md` | Changes to the original specification and design decisions |

## Common commands

```sh
cargo test -p orthogon-dsp                       # unit and verification tests
cargo bench -p orthogon-dsp --bench dsp          # benchmarks
cargo deny check && cargo machete                # licence policy, unused dependencies

# Regenerate the design document's generated content, then build it:
ORTHOGON_VERIFY_DIR="$PWD/target/verification" cargo test -p orthogon-dsp
cargo run --release -p orthogon-tools -- verify-report
cargo run --release -p orthogon-tools -- bench-report      # after cargo bench
cargo run --release -p orthogon-tools -- figure-data
python -B tools/figures/make_figures.py
typst compile docs/theory/main.typ
```

## Licence

MIT, see `LICENSE`.
