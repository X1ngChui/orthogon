"""Generate reference test vectors from the original specification's Python scripts.

Run from the repository root:

    python -B tools/vectors/gen_vectors.py

`-B` keeps Python from writing bytecode next to the (read-only) reference scripts. The output,
`crates/orthogon-dsp/tests/vectors/spec_reference.json`, is committed, so the Rust test suite
never needs Python.
"""

import json
import os
import sys

import numpy as np

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.join(ROOT, "orthogon-spec-en", "scripts"))

from firdesign import amplitude, hilbert_fir, kaiser_beta  # noqa: E402
from firfocus import focus_W, kernels  # noqa: E402
from firtable import ok  # noqa: E402
from iirdesign import coefficients, ripple_rad  # noqa: E402
from lr import lr_resp  # noqa: E402

OUT = os.path.join(ROOT, "crates", "orthogon-dsp", "tests", "vectors", "spec_reference.json")


def tol_lin(db):
    return 1 - 10 ** (-db / 20)


def sample_indices(n, d, count=40):
    """Centre tap, its neighbourhood, and a spread over the whole kernel."""
    idx = set(range(d - 6, d + 7))
    idx.update(int(i) for i in np.linspace(0, n - 1, count))
    return sorted(i for i in idx if 0 <= i < n)


def main():
    fs = 48000
    out = {"generator": "tools/vectors/gen_vectors.py", "fs": fs}

    # Kaiser windows (numpy.kaiser).
    out["kaiser"] = []
    for n, beta in [(11, 3.255), (101, 5.519), (5871, 3.255)]:
        w = np.kaiser(n, beta)
        idx = list(range(n)) if n <= 101 else sample_indices(n, (n - 1) // 2)
        out["kaiser"].append({"n": n, "beta": beta, "idx": idx, "w": [float(w[i]) for i in idx]})

    # Table 1: reference lengths, Kaiser beta, and the dense-FFT acceptance check of the spec.
    out["table1"] = []
    for db, n in [(1.0, 3123), (0.5, 5279), (0.1, 5871), (0.01, 8695)]:
        beta = kaiser_beta(-20 * np.log10(tol_lin(db)))
        out["table1"].append(
            {"tol_db": db, "n": n, "beta": float(beta), "ok_at_n": bool(ok(n, beta, 20, fs, tol_lin(db)))}
        )

    # Hilbert kernel taps and amplitude for the default design.
    beta = kaiser_beta(-20 * np.log10(tol_lin(0.1)))
    n = 5871
    d = (n - 1) // 2
    h = hilbert_fir(n, beta)
    idx = sample_indices(n, d)
    freqs = [5.0, 10.0, 20.0, 25.0, 30.0, 40.0, 50.0, 60.0, 80.0, 100.0, 200.0, 1000.0, 12000.0]
    out["hilbert"] = {
        "n": n,
        "beta": float(beta),
        "idx": idx,
        "taps": [float(h[i]) for i in idx],
        "freqs": freqs,
        "amplitude": [float(a) for a in amplitude(h, freqs, fs)],
    }

    # Focus shape (unnormalised, LR4) and the frequency-sampled kernels (unnormalised).
    ff = [5.0, 15.0, 30.0, 60.0, 86.6, 120.0, 250.0, 500.0, 2000.0]
    w = focus_W(np.array(ff), fs, 30, 250)
    a, b, _ = kernels(n, beta, fs, 30, 250)
    out["focus"] = {
        "f_low": 30.0,
        "f_high": 250.0,
        "freqs": ff,
        "w": [float(x) for x in w],
        "n": n,
        "beta": float(beta),
        "idx": idx,
        "a": [float(a[i]) for i in idx],
        "b": [float(b[i]) for i in idx],
    }

    # Elliptic quadrature pair (for the zero-latency engine, milestone M3).
    out["iir"] = []
    for f in (44100, 48000, 88200, 96000, 192000):
        for fe in (5, 10, 20, 60):
            for nn in (6, 9, 12, 16):
                u, v = coefficients(nn, fe, f)
                out["iir"].append(
                    {
                        "fs": f,
                        "fe": fe,
                        "n": nn,
                        "u": [float(c) for c in u],
                        "v": [float(c) for c in v],
                        "eps_deg": float(np.degrees(ripple_rad(nn, fe, f))),
                    }
                )

    # Linkwitz-Riley LR4 responses via cascaded biquads (M3).
    lf = np.array([10.0, 20.0, 30.0, 45.0, 100.0, 1000.0])
    lp, hp, ap = lr_resp(30, fs, lf)
    out["lr4_30hz"] = {
        "freqs": lf.tolist(),
        "lp": [[float(z.real), float(z.imag)] for z in lp],
        "hp": [[float(z.real), float(z.imag)] for z in hp],
        "ap": [[float(z.real), float(z.imag)] for z in ap],
    }

    with open(OUT, "w", encoding="utf-8", newline="\n") as fh:
        json.dump(out, fh, indent=1)
        fh.write("\n")
    print("wrote", os.path.relpath(OUT, ROOT))


if __name__ == "__main__":
    main()
