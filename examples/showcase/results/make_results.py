"""Regenerate the showcase result files (deterministic, standard library only).

    python3 results/make_results.py

growth.json      Plotly: max |u| per step for r below, at and above 1/2.
amplification.json  Vega-Lite: |g(k dx)| = |1 - 4 r sin^2(k dx / 2)| for three r.
"""
import json
import math
from pathlib import Path

HERE = Path(__file__).parent


def ftcs_step(u, r):
    nxt = list(u)
    for i in range(1, len(u) - 1):
        nxt[i] = u[i] + r * (u[i + 1] - 2.0 * u[i] + u[i - 1])
    return nxt


def growth(r, n=41, steps=300):
    # A smooth hot spot plus a tiny grid-scale wiggle, as round-off would add.
    u = [math.sin(math.pi * i / (n - 1)) + 1e-6 * (-1) ** i for i in range(n)]
    u[0] = u[-1] = 0.0
    out = []
    for _ in range(steps + 1):
        out.append(max(abs(x) for x in u))
        u = ftcs_step(u, r)
    return out


def write(name, obj):
    (HERE / name).write_text(json.dumps(obj, indent=1, sort_keys=True) + "\n")


rs = [0.45, 0.5, 0.55]
write(
    "growth.json",
    {
        "data": [
            {
                "type": "scatter",
                "mode": "lines",
                "name": f"r = {r}",
                "x": list(range(301)),
                "y": [float(f"{v:.6g}") for v in growth(r)],
            }
            for r in rs
        ],
        "layout": {
            "xaxis": {"title": {"text": "time step n"}},
            "yaxis": {"title": {"text": "max |u|"}, "type": "log"},
            "margin": {"t": 20, "r": 20},
            "legend": {"x": 0.02, "y": 0.98},
        },
    },
)
write(
    "amplification.json",
    {
        "$schema": "https://vega.github.io/schema/vega-lite/v6.json",
        "width": "container",
        "height": 260,
        "data": {
            "values": [
                {
                    "kdx": round(k * math.pi / 60, 4),
                    "r": str(r),
                    "abs_g": round(abs(1 - 4 * r * math.sin(k * math.pi / 120) ** 2), 4),
                }
                for r in rs
                for k in range(61)
            ]
        },
        "mark": {"type": "line"},
        "encoding": {
            "x": {"field": "kdx", "type": "quantitative", "title": "k Δx"},
            "y": {"field": "abs_g", "type": "quantitative", "title": "|g|"},
            "color": {"field": "r", "type": "nominal", "title": "r"},
        },
    },
)
