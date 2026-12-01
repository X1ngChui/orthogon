#import "../template.typ": *

= Preliminaries <ch:prelim>

== Conventions

Signals are real sequences $x[n]$ at sample rate $f_s$. The discrete-time Fourier transform is
$X(omega) = sum_n x[n] e^(-j omega n)$ with $omega in (-pi, pi]$; physical frequency is
$f = omega f_s \/ 2 pi$. For real $x$, $X(-omega) = overline(X(omega))$. We set
$op("sgn")(0) = op("sgn")(pi) = 0$. A linear time-invariant (LTI) operator $cal(T)$ with frequency
response $T(omega)$ acts as $(cal(T) x)^and = T X$. Inner product and norm are
$⟨x, y⟩ = sum_n x[n] y[n]$ and $norm(x)^2 = ⟨x, x⟩$; by Parseval
$ ⟨x, y⟩ = 1/(2 pi) integral_(-pi)^pi X(omega) overline(Y(omega)) dif omega. $
The group delay of $T$ is $tau_T (omega) = -dif/(dif omega) arg T(omega)$ in samples.

== Mid/side, mono fold-down and inter-channel measures

#definition(title: [Stereo quantities])[
For a stereo pair $(L, R)$ the mid and side signals are
$M = 1/2 (L + R)$ and $S = 1/2 (L - R)$, so $L = M + S$ and $R = M - S$. The _mono
fold-down_ is $1/2 (L + R) = M$. Per frequency define the stereo power density
$P = 1/2 (abs(L)^2 + abs(R)^2) = abs(M)^2 + abs(S)^2$, the spectral correlation
$ rho = (2 op("Re")(L overline(R)))/(abs(L)^2 + abs(R)^2) = (abs(M)^2 - abs(S)^2)/(abs(M)^2 + abs(S)^2), $
the inter-channel level difference $op("ILD") = 20 log_10 (abs(L)\/abs(R))$ dB and the
inter-channel phase difference $op("IPD") = arg L - arg R$.
] <def:stereo>

The two forms of $rho$ agree because $L overline(R) = abs(M)^2 - abs(S)^2 + (S overline(M) - M overline(S))$
and the bracket is purely imaginary. Note that $rho$ depends only on $abs(M)$ and $abs(S)$. A
broadband correlation meter reads the Pearson coefficient $r = ⟨L, R⟩ \/ (norm(L) norm(R))$,
which equals the $(abs(L)^2 + abs(R)^2)$-weighted mean of $rho(omega)$ when $norm(L) = norm(R)$.

#lemma(title: [Mono–stereo identity])[
For every stereo pair and every frequency, $abs(M)^2 \/ P = (1 + rho)\/2$.
] <lem:mono-stereo>

#proof[$(1+rho)/2 = ((abs(M)^2 + abs(S)^2) + (abs(M)^2 - abs(S)^2))/(2(abs(M)^2 + abs(S)^2)) = abs(M)^2/P$.]

Cancellation ($M = 0$) occurs exactly when $rho = -1$; a widener that keeps $rho >= 0$ loses at
most $10 log_10 (1\/2) = -3.01$ dB relative to the stereo power.

== The discrete Hilbert transform

#definition[The ideal Hilbert transformer $cal(H)$ is the LTI operator with frequency response
$H(omega) = -j op("sgn")(omega)$.]

#proposition(title: [Impulse response])[
$cal(H)$ has impulse response $h[n] = 2\/(pi n)$ for odd $n$ and $h[n] = 0$ for even $n$.
] <prop:hilbert-ir>

#proof[For $n != 0$,
$h[n] = 1/(2 pi) integral_(-pi)^pi (-j op("sgn") omega) e^(j omega n) dif omega
= 1/pi integral_0^pi sin(omega n) dif omega = (1 - (-1)^n)/(pi n)$.
For $n = 0$ the integrand is odd, so $h[0] = 0$.]

#lemma(title: [Basic properties])[
On finite-energy real signals: (i) $norm(cal(H) x) = norm(x)$; (ii) $cal(H)^2 = -cal(I)$;
(iii) $⟨x, cal(H) x⟩ = 0$; (iv) $cal(H)$ annihilates DC and Nyquist, and
$cal(H) cos(omega_0 n + phi) = sin(omega_0 n + phi)$ for $0 < omega_0 < pi$.
] <lem:hilbert-props>

#proof[(i) $abs(H) = 1$ almost everywhere; apply Parseval. (ii) $H^2 = -op("sgn")^2 = -1$
almost everywhere. (iii) $⟨x, cal(H) x⟩ = 1/(2pi) integral j op("sgn")(omega) abs(X)^2 dif omega = 0$
because $abs(X)^2$ is even and $op("sgn")$ odd. (iv) Multiply the components of the cosine
at $plus.minus omega_0$ by $minus.plus j$.]

== Phase rotators

#definition[For $phi in RR$ let $cal(R)_phi = cos phi thin cal(I) + sin phi thin cal(H)$, with
response $R_phi (omega) = e^(-j phi op("sgn")(omega))$: it retards every positive frequency by
$phi$.]

#proposition(title: [Rotation group])[
$cal(R)_alpha cal(R)_beta = cal(R)_(alpha + beta)$, $cal(R)_0 = cal(I)$, $cal(R)_(pi\/2) = cal(H)$,
$cal(R)_pi = -cal(I)$, and every $cal(R)_phi$ is unitary.
] <prop:rotation>

#proof[On responses, $e^(-j alpha op("sgn")) e^(-j beta op("sgn")) = e^(-j(alpha+beta) op("sgn"))$
for $omega != 0, pi$; unitarity follows from $abs(R_phi) = 1$.]
