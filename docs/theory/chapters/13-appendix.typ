#import "../template.typ": *

#set heading(numbering: "A.1")
#counter(heading).update(0)

= Reference coefficients <app:coef>

Default quadrature pair of the original specification ($n = 12$, $f_e = 10$ Hz), computed with
@prop:iir-ripple in double precision; sections in ascending order ($V$ additionally contains
$z^(-1)$). These are test vectors of the coefficient design (row 5).

#figure(
  table(
    columns: 4,
    align: (left, left, left, left),
    table.hline(),
    [], [44.1 kHz ($epsilon = 0.0969 degree$)], [48 kHz ($epsilon = 0.1052 degree$)], [96 kHz ($epsilon = 0.1938 degree$)],
    table.hline(stroke: 0.5pt),
    [$U$], [0.094456101287], [0.096350244413], [0.112384279206],
    [], [0.549157898716], [0.555922161153], [0.608877893391],
    [], [0.846122488600], [0.850851868404], [0.884809068127],
    [], [0.954239732207], [0.956310876494], [0.970142353094],
    [], [0.987077970335], [0.987831511234], [0.992567968952],
    [], [0.996860045058], [0.997075114729], [0.998368103917],
    table.hline(stroke: 0.5pt),
    [$V$], [0.315423262994], [0.320637658006], [0.363292119150],
    [], [0.729163714864], [0.735375629024], [0.781877627919],
    [], [0.915325121243], [0.918558110617], [0.940907631145],
    [], [0.975546253851], [0.976817639621], [0.985043153527],
    [], [0.993340624278], [0.993766749606], [0.996378735399],
    [], [0.999080119338], [0.999145505698], [0.999534330564],
    table.hline(),
  ),
  caption: [Reference coefficients $c_i$ ($n = 12$, $f_e = 10$ Hz).],
) <tab:coef>

= Notation <app:notation>

#table(
  columns: 2,
  align: (left, left),
  table.hline(),
  [$f_s$, $omega$], [sample rate; normalised angular frequency],
  [$M$, $S$], [mid $1/2 (L+R)$ (the mono fold-down), side $1/2 (L-R)$],
  [$P$, $rho$], [stereo power density, spectral correlation (@def:stereo)],
  [$cal(H)$, $cal(R)_phi$], [Hilbert transformer; phase rotator $cos phi cal(I) + sin phi cal(H)$],
  [$theta$, $Theta(omega)$], [width angle; effective width (@eq:effwidth)],
  [$lambda$, $g_M$, $g_S$], [level law and its gains (@eq:gains)],
  [$sigma$, $phi_0$, $kappa$], [orientation; common rotation; keep-input-side gain],
  [$W$, $W_max$, $tilde(W)$], [Linkwitz–Riley focus shape, its peak, the normalised profile],
  [$f_L$, $f_H$, $p$, $f^*$], [focus edges, slope order, peak frequency],
  [$cal(P)_"ref"$, $cal(P)_f$], [reference all-pass; focus all-pass],
  [$f_e$], [accuracy edge: lowest frequency of accurate quadrature],
  [$N = 2D + 1$, $beta$, $delta$, $c_delta$], [FIR length, Kaiser parameter, tolerance (dB), length constant],
  [$B$, $P$], [convolution block length, number of partitions],
  [$U$, $V$, $n$, $epsilon$], [IIR quadrature pair, number of coefficients, quadrature error],
  table.hline(),
)
