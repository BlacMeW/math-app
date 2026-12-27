#!/usr/bin/env python3
"""Render a VisualPayload JSON to a PNG plot with Matplotlib.

Usage: plot.py '<json>' <output.png>

JSON shape mirrors src/solution.rs::VisualPayload:
  {"window": {"x_min":..,"x_max":..,"y_min":..,"y_max":..},
   "curves": [{"label":..,"c0":..,"c1":..,"c2":..,"fill":bool,"color":"#rrggbb"}],
   "points": [{"x":..,"y":..,"open":bool,"label":".."}]}

Dark-navy theme matched to the app UI.
"""
import io
import json
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np

BG = "#0a1120"
GRID = "#94a3b8"
TEXT = "#e2e8f0"
ACCENT = "#fbbf24"


def render(payload: dict, out_path: str) -> None:
    w = payload["window"]
    x_min, x_max = float(w["x_min"]), float(w["x_max"])
    y_min, y_max = float(w["y_min"]), float(w["y_max"])

    plt.rcParams.update({
        "figure.facecolor": BG,
        "axes.facecolor": BG,
        "savefig.facecolor": BG,
        "text.color": TEXT,
        "axes.labelcolor": TEXT,
        "xtick.color": TEXT,
        "ytick.color": TEXT,
        "font.size": 10,
    })

    fig, ax = plt.subplots(figsize=(8, 4), dpi=200)

    ax.set_xlim(x_min, x_max)
    ax.set_ylim(y_min, y_max)
    ax.grid(True, color=GRID, alpha=0.12, linewidth=0.8)
    for spine in ax.spines.values():
        spine.set_color(GRID)
        spine.set_alpha(0.4)
    ax.axhline(0, color=GRID, alpha=0.5, linewidth=1.0)
    if x_min <= 0 <= x_max:
        ax.axvline(0, color=GRID, alpha=0.5, linewidth=1.0)

    xs = np.linspace(x_min, x_max, 400)

    for curve in payload.get("curves", []):
        c0, c1, c2 = float(curve["c0"]), float(curve["c1"]), float(curve["c2"])
        ys = c0 + c1 * xs + c2 * xs * xs
        color = curve.get("color") or "#38bdf8"
        if curve.get("fill"):
            ax.fill_between(xs, ys, 0, color=color, alpha=0.18, linewidth=0)
        label = curve.get("label") or ""
        ax.plot(xs, ys, color=color, linewidth=2.2, label=label)

    for p in payload.get("points", []):
        px, py = float(p["x"]), float(p["y"])
        if p.get("open"):
            ax.scatter([px], [py], s=70, facecolor=BG, edgecolor=ACCENT,
                       linewidth=1.8, zorder=5)
        else:
            ax.scatter([px], [py], s=70, color=ACCENT, zorder=5)
        label = p.get("label") or ""
        if label:
            ax.annotate(str(label), (px, py), textcoords="offset points",
                        xytext=(9, 8), color=TEXT, fontsize=10)

    handles, labels = ax.get_legend_handles_labels()
    if labels:
        leg = ax.legend(handles, labels, loc="upper right", frameon=False)
        for t in leg.get_texts():
            t.set_color(TEXT)

    fig.tight_layout(pad=1.0)
    fig.savefig(out_path, dpi=200)
    plt.close(fig)


def main() -> int:
    if len(sys.argv) != 3:
        print("usage: plot.py '<json>' <output.png>", file=sys.stderr)
        return 2
    payload = json.loads(sys.argv[1])
    render(payload, sys.argv[2])
    return 0


if __name__ == "__main__":
    sys.exit(main())
