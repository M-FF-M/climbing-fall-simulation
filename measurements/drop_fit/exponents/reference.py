"""Reproduce the fixed-p controls and reconstruct the four IFT drop gauges.

Pass only the catalogue triple to a production fit. For the historical
comparison, supply the pooled v1 calibration explicitly to the same executable.
All lengths in the CSV headers are millimetres. Heights there are negative.
"""
import csv
import json
import os
from pathlib import Path
import re
import subprocess
from time import perf_counter

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
MEASUREMENTS = ROOT / "measurements"
BIN = ROOT / "target/release/examples"
FIT = BIN / ("catalogue_fit.exe" if os.name == "nt" else "catalogue_fit")
# Phase C's pooled softening fraction, recovery-time seed (s), slope and
# intercept (s). Holding these fixed isolates the exponent in a comparison.
POOLED = (0.4138289547797266, 1.669926385244782, 4.656758888380741, -3.7569363665101845)
CASES = {
    "boa": (8.8, 32, 9.3),
    "ui": (8.8, 32, 5.5),
    "matched": (8, 32, 7),
    "wide": (8.35, 32, 8.5),
    "dynamic": (8.35, 32, 2),
    "approx": (9, 40, 6),
    "invalid": (8, 41, 7),
}
SLS = json.loads((ROOT / "baselines/js-sls/ratings.json").read_text(encoding="utf-8"))
SYNTHETIC = tuple(SLS[k] for k in ("impactForce_kN", "dynamicElongation_percent",
                                   "staticElongation_percent"))


def build():
    subprocess.run(["cargo", "build", "--release", "--offline", "--locked", "-p", "fall-core",
                    "--example", "catalogue_fit", "--example", "single_mass_drop"],
                   cwd=ROOT, check=True)


def fit(ratings, p=None, step_us=50, defaults=POOLED, synthetic=False, policy=False):
    """Call the native solve and independent replay. Wall time includes process startup."""
    args = [FIT, *map(str, ratings)]
    if synthetic:
        args += ["--synthetic" if p is None else "--synthetic-v1"]
    elif p is not None:
        assert 1000 % step_us == 0
        args += ["--policy" if policy else "--defaults", *map(str, (p, *defaults, 1000 // step_us))]
    else:
        assert step_us == 50 and defaults == POOLED
    start = perf_counter()
    run = subprocess.run(args, cwd=ROOT, capture_output=True, text=True)
    elapsed = perf_counter() - start
    if run.returncode:
        if tuple(ratings) == CASES["invalid"] and "DynamicElongation" in run.stderr:
            return dict(status="InvalidInput(DynamicElongation)"), elapsed
        raise RuntimeError(run.stderr)
    raw, = csv.DictReader(run.stdout.splitlines())
    return {k: v if k in ("status", "version", "outside_ift") else float(v)
            for k, v in raw.items()}, elapsed


def write(name, rows):
    with (HERE / name).open("w", newline="", encoding="utf-8") as file:
        writer = csv.DictWriter(file, rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


def headers():
    rows = []
    for path in sorted(MEASUREMENTS.glob("*_Report_*.csv")):
        fields = [line.split(";")[0] for line in path.read_text(encoding="latin1").splitlines()[:60]]
        def value(label):
            return fields[fields.index(label) + 1].replace(",", ".")
        assert value("Drop mass:") == "80 kg"
        h0, bottom = map(int, re.findall(r"\d+", value("H0 / Hmax:")))
        dynamic = float(value("Dynamic Elongation:").strip("%"))
        fraction = (bottom - h0) / (h0 + 300)
        assert round(100 * fraction, 2) == dynamic
        rows.append(dict(specimen=path.name[0], H0_mm=h0, Hmax_mm=bottom,
                         reference_mm=h0 + 300, reconstructed_pct=round(100 * fraction, 6),
                         reported_pct=dynamic))
    assert len(rows) == 4
    return rows


def record(name, inputs, result):
    peak, dynamic, gauge = inputs
    return dict(case=name, target_kN=peak, target_dynamic_pct=dynamic,
                target_static_pct=gauge, **result)


if __name__ == "__main__":
    build()
    write("gauges.csv", headers())
    rows = []
    for name, inputs in CASES.items():
        result, _ = fit(inputs, 1.25)
        rows.append(record(name, inputs, result))
        print(name, result["status"], result.get("static_pct"))
    write("fixed.csv", rows)
