"""Render the design document's figures (SVG) from the data exported by the implementation.

Run from the repository root after `cargo run --release -p orthogon-tools -- figure-data`:

    python -B tools/figures/make_figures.py

Reads `docs/theory/data/*.json`, writes `docs/theory/figures/*.svg`.
"""

import json
import os

import matplotlib

matplotlib.use("svg")
import matplotlib.pyplot as plt  # noqa: E402
import numpy as np  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
DATA = os.path.join(ROOT, "docs", "theory", "data")
OUT = os.path.join(ROOT, "docs", "theory", "figures")

plt.rcParams.update(
    {
        "svg.fonttype": "path",
        "path.simplify": False,
        "svg.hashsalt": "orthogon",  # deterministic element ids
        "font.size": 8,
        "axes.labelsize": 8,
        "legend.fontsize": 7,
        "xtick.labelsize": 7,
        "ytick.labelsize": 7,
        "axes.linewidth": 0.6,
        "lines.linewidth": 1.1,
        "grid.linewidth": 0.4,
        "grid.alpha": 0.5,
        "savefig.bbox": "tight",
        "savefig.pad_inches": 0.02,
    }
)
C = ["#1f4e79", "#c0504d", "#4f8f3a", "#7f6000"]


def load(name):
    with open(os.path.join(DATA, name), encoding="utf-8") as fh:
        return json.load(fh)


def logx(ax):
    ax.set_xscale("log")
    ax.grid(True, which="both")
    ax.xaxis.set_major_formatter(plt.FuncFormatter(lambda v, p: f"{v:g}"))


def save(fig, name):
    path = os.path.join(OUT, name)
    fig.savefig(path, metadata={"Date": None})
    plt.close(fig)
    print("wrote", os.path.relpath(path, ROOT))


def fig_fir():
    d = load("fir_amplitude.json")
    f = np.array(d["freqs"])
    fig, ax = plt.subplots(1, 2, figsize=(6.3, 2.3))
    for des, col in zip(d["designs"], C):
        a = np.array(des["amplitude"])
        lab = f"{des['tol_db']:g} dB: N = {des['n']}, β = {des['beta']:.2f}"
        ax[0].plot(f, 20 * np.log10(np.maximum(a, 1e-6)), color=col, label=lab)
        ax[1].plot(f, np.degrees(2 * np.arctan(a)), color=col)
    for a in ax:
        a.axvline(d["fe"], color="k", lw=0.6, ls=":")
        logx(a)
        a.set_xlim(1, 200)
        a.set_xlabel("frequency (Hz)")
    ax[0].set_ylim(-20, 1)
    ax[0].set_ylabel("20 log10 A (dB)")
    ax[0].set_title("(a) Hilbert amplitude, fs = 48 kHz, fe = 20 Hz", fontsize=8)
    ax[0].legend(loc="lower right")
    ax[1].set_ylim(0, 95)
    ax[1].set_yticks([0, 15, 30, 45, 60, 75, 90])
    ax[1].set_ylabel("effective width (deg)")
    ax[1].set_title("(b) effective width at θ = 90°, λ = 0", fontsize=8)
    fig.tight_layout()
    save(fig, "fir_amplitude.svg")


def fig_focus():
    d = load("focus.json")
    f = np.array(d["freqs"])
    fig, ax = plt.subplots(1, 2, figsize=(6.3, 2.3))
    for s, col in zip(d["shapes"], C):
        lab = f"LR{4 if s['slope_db'] == 24 else 2} ({s['slope_db']} dB/oct), peak {s['peak']:.3f}"
        ax[0].plot(f, s["w"], color=col, label=lab)
        ax[1].plot(f, s["w_norm"], color=col)
        ax[1].axvline(s["peak_hz"], color=col, lw=0.6, ls=":")
    for a in ax:
        logx(a)
        a.set_xlim(5, 2000)
        a.set_ylim(0, 1.05)
        a.set_xlabel("frequency (Hz)")
    ax[0].set_ylabel("W")
    ax[0].set_title("(a) Linkwitz–Riley shape, 30–250 Hz", fontsize=8)
    ax[0].legend(loc="lower center")
    ax[1].set_ylabel("W / W_max")
    ax[1].set_title("(b) normalised profile (peak = 1)", fontsize=8)
    fig.tight_layout()
    save(fig, "focus.svg")


def fig_levels():
    d = load("levels.json")
    th = np.array(d["theta_deg"])
    fig, ax = plt.subplots(1, 2, figsize=(6.3, 2.3))
    for law, col in zip(d["laws"], C):
        ax[0].plot(th, law["mono_db"], color=col, label=f"λ = {law['lambda']:g}")
        ax[1].plot(th, law["stereo_db"], color=col, label=f"λ = {law['lambda']:g}")
    for a, t in zip(ax, ("(a) mono fold-down level", "(b) stereo power")):
        a.set_xlabel("width θ (deg)")
        a.set_title(t, fontsize=8)
        a.grid(True)
        a.set_xlim(0, 90)
        a.set_xticks([0, 15, 30, 45, 60, 75, 90])
        a.legend()
    ax[0].set_ylabel("dB re. input")
    ax[0].set_ylim(-3.3, 0.3)
    ax[1].set_ylim(-0.3, 3.3)
    fig.tight_layout()
    save(fig, "levels.svg")


if __name__ == "__main__":
    os.makedirs(OUT, exist_ok=True)
    fig_fir()
    fig_focus()
    fig_levels()
