#import "../template.typ": *

= Performance <ch:performance>

#let bench = json("../generated/bench.json")

Cost is measured with `cargo bench -p orthogon-dsp --bench dsp` (criterion, mean over many
iterations of 4096 stereo frames, after a warm-up past the start-up) and collected by
`orthogon-tools bench-report`. The CPU load is the processing time per frame times the sample
rate, as a percentage of one core; "per channel" divides the stereo instance's load by two. Most
of the work (the convolutions of the input mid) is shared between the channels, so the per-channel
figure is a bookkeeping convention, not a separable cost.

#figure(
  table(
    columns: 4,
    align: (left, right, right, right),
    table.hline(),
    [Configuration], [ns / frame], [% of one core], [% per channel],
    table.hline(stroke: 0.5pt),
    ..bench.rows.map(r => (
      r.label,
      str(calc.round(r.ns_per_frame, digits: 1)),
      str(calc.round(r.cpu_percent, digits: 3)),
      str(calc.round(r.cpu_percent_per_channel, digits: 3)),
    )).flatten(),
    table.hline(),
  ),
  caption: [One stereo instance. Generated #bench.date from commit
  #raw(bench.commit); SIMD level detected by `fearless_simd`: #bench.simd_level. Reference machine:
  AMD Ryzen 9 9950X3D, Windows 11.],
) <tab:bench>

At the default settings an instance costs well under 0.1 % of one core. The worst case allowed by
the parameter range (192 kHz, Low reach $f_e = 5$ Hz at $delta = 0.1$ dB: a 94 k-tap kernel)
with both convolutions active (phase rotation and a kept stereo input side) is dominated by the
frequency-domain multiply-accumulate over 368 uniform partitions. Non-uniform partitioning would reduce it several-fold; following the project's
preference for simple code, it is not used unless the measured cost becomes a problem in practice.
