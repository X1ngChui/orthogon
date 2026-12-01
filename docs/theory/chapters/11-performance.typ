#import "../template.typ": *

= Performance <ch:performance>

#let bench = json("../generated/bench.json")

Cost is measured with `cargo bench -p orthogon-dsp --bench dsp` (criterion, mean over many
iterations of 4096 stereo frames, after a warm-up past the start-up) and collected by
`orthogon-tools bench-report`. The CPU load is the processing time per frame times the sample
rate, as a percentage of one core; "per channel" divides the stereo instance's load by two. Most
of the work (the convolutions of the source) is shared between the channels, so the per-channel
figure is a bookkeeping convention, not a separable cost.

#figure(
  table(
    columns: 5,
    align: (left, left, right, right, right),
    table.hline(),
    [Engine], [Configuration], [ns / frame], [% of one core], [% per channel],
    table.hline(stroke: 0.5pt),
    ..bench.rows.map(r => (
      r.at("engine", default: "linear phase"),
      r.label,
      str(calc.round(r.ns_per_frame, digits: 1)),
      str(calc.round(r.cpu_percent, digits: 3)),
      str(calc.round(r.cpu_percent_per_channel, digits: 3)),
    )).flatten(),
    table.hline(),
  ),
  caption: [One stereo instance of each engine. Generated #bench.date from commit
  #raw(bench.commit); SIMD level detected by `fearless_simd`: #bench.simd_level. Reference machine:
  AMD Ryzen 9 9950X3D, Windows 11.],
) <tab:bench>

At the default settings an instance costs well under 0.1 % of one core. The worst case allowed by
the parameter ranges (192 kHz, $f_e = 5$ Hz, $delta = 0.01$ dB: a 139 k-tap kernel) with every
kernel active is dominated by the frequency-domain multiply-accumulate over 544 uniform
partitions. Non-uniform partitioning would reduce it several-fold; following the project's
preference for simple code, it is not used unless the measured cost becomes a problem in practice.

The zero-latency engine's cost is the recursive sections: $n$ pair sections and nine profile
sections, each on four lanes, independent of the sample rate per sample. The linear-phase
engine's input transforms keep running alongside it (two FFTs per block), so a switch back is
immediate.
