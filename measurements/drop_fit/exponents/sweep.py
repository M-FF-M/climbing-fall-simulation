"""Refit both springs and the recovery time for every exponent and target."""
from concurrent.futures import ThreadPoolExecutor
from itertools import product
from statistics import median

from reference import CASES, build, fit, record, write

POWERS = (1, 1.10, 1.15, 1.20, 1.25, 1.30, 1.35, 1.40, 1.45, 1.50, 1.60, 1.75)
# Explore the eight corners of a rounding box. The manufacturer's actual
# rounding policy and the correlations of the three ratings are unknown.
CORNERS = {f"corner{i}": triple for i, triple in enumerate(
    product((8.75, 8.85), (31.5, 32.5), (9.25, 9.35)), 1)}


def run(job):
    label, target, p, step = job
    result, elapsed = fit(target, p, step)
    # Recover the coefficient partition u from the fitted (possibly different)
    # static gauge. Using the target gauge here would conceal a boundary hit.
    s = result["static_pct"] / 100
    a = (80 * 9.80665 / result["K_N"]) ** (1 / p)
    share = a * (1 - (1 + s) * (5 / 80) ** (1 / p)) / s
    bounds = [(share, 0.005, "u-min"), (share, 0.995, "u-max"),
              (result["tau_s"], 0.01, "tau-min"), (result["tau_s"], 5, "tau-inner"),
              (result["tau_s"], 15, "tau-max")]
    # Numerical bisection need not land exactly at an endpoint. Report
    # proximity within 0.1 ms for times and 0.00001 for the share.
    active = " ".join(name for value, bound, name in bounds
                      if abs(value - bound) < (1e-4 if name.startswith("tau") else 1e-5))
    row = record(label, target, result)
    row.update(step_us=step, share=share, active=active)
    return row, elapsed


if __name__ == "__main__":
    build()
    cases = {k: CASES[k] for k in ("boa", "ui", "dynamic", "approx")}
    jobs = [(name, target, p, dt) for name, target in cases.items()
            for p in POWERS for dt in (50, 25)]
    jobs += [(name, target, p, dt) for name, target in CORNERS.items()
             for p in (1.25, 1.40, 1.50) for dt in (50, 25)]
    with ThreadPoolExecutor(max_workers=4) as pool:
        for name in (*cases, "corners"):
            results = list(pool.map(run, [j for j in jobs if
                           (j[0].startswith("corner") if name == "corners" else j[0] == name)]))
            write(name + ".csv", [row for row, _ in results])
            for step in (50, 25):
                times = [t for row, t in results if row["step_us"] == step]
                print(name, step, "us, median / max wall (s)", median(times), max(times), flush=True)
