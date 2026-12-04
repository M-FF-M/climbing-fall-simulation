"""Verify the IFT v1 power-law defaults and regenerate the handbook figure."""

import csv
import math
import subprocess
import sys
from dataclasses import asdict
from pathlib import Path

from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
REPORT = HERE.parent / "rope-models"
sys.path.insert(0, str(REPORT / "code"))
from catalogue_study import MEASUREMENTS, read_drop, two_catch_defaults


def verify(defaults, reference, label):
    """Allow floating-point roundoff across NumPy builds in the regression."""
    for field, estimated in asdict(defaults).items():
        archived = float(reference[field])
        if not math.isclose(estimated, archived, rel_tol=1e-13, abs_tol=1e-13):
            raise ValueError(f"{label} {field}: estimator {estimated}, reference {archived}")


def plot_shortening(defaults):
    with (REPORT / "two-catches.csv").open(newline="", encoding="utf-8") as src:
        points = [row for row in csv.DictReader(src)
                  if (row["law"], row["fit_window"]) == ("power", "two catches")]
    # Three vertices show the complete piecewise-linear relationship, including
    # the zero crossing below the range of the four observed recovery times.
    times = [0, -defaults.b_intercept / defaults.b_slope, 2.1]
    plot = LatexPlot()
    plot.plot(times, [defaults.shortening(t) for t in times], linewidth=1.2)
    plot.scatter([float(r["tau"]) for r in points], [float(r["b"]) for r in points],
                 color="black", tex_markersize=4)
    plot.xlabel(r"$\tau$ (s)")
    plot.ylabel(r"$b$ (s)")
    plot.xlim(0, 2.15)
    plot.ylim(0, 6.5)
    plot.tex_xticks([0.5, 1, 1.5, 2])
    plot.tex_yticks([0, 2, 4, 6])
    plot.tex_width(10)
    plot.tex_height(3.0)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(HERE / "calibration-defaults.tex"))
    plot.show_tex()


def main():
    paths = sorted(MEASUREMENTS.glob("*_Report_*.csv"))
    records = [(p, read_drop(p)) for p in paths]
    specimens = [drop.name for _, drop in records]
    if sorted(specimens) != ["1", "2", "3", "4"]:
        raise ValueError(f"Expected the four IFT specimens for v1, found {specimens}")

    with (REPORT / "catalogue-defaults.csv").open(newline="", encoding="utf-8") as src:
        archived = [row for row in csv.DictReader(src) if row["law"] == "power"]
    if sorted(row["held_out"] for row in archived) != sorted(specimens):
        raise ValueError("Expected one archived power-law row per held-out specimen")
    for row in archived:
        held_out = row["held_out"]
        training = [(p, drop) for p, drop in records if drop.name != held_out]
        if sorted(row["training"].split()) != sorted(drop.name for _, drop in training):
            raise ValueError(f"Unexpected training specimens for held-out rope {held_out}")
        defaults = two_catch_defaults(training)[0]["power"]
        verify(defaults, row, f"held-out rope {held_out}")

    pooled = two_catch_defaults(records)[0]["power"]
    print("All four held-out rows match Appendix D. All-four estimator:")
    for field, value in asdict(pooled).items():
        print(f"  {field} = {float(value)!r}")

    # Read the public constants through the compiled API at round-trip precision.
    run = subprocess.run(["cargo", "run", "--quiet", "--offline", "--locked", "-p",
                          "fall-core", "--example", "calibration_defaults"], cwd=ROOT,
                         check=True, stdout=subprocess.PIPE, text=True)
    rust, = csv.DictReader(run.stdout.splitlines())
    if rust["version"] != "ift-two-catch-v1":
        raise ValueError(f"Unexpected Rust calibration version {rust['version']}")
    verify(pooled, rust, rust["version"])
    print(f"All five pooled coefficients match Rust {rust['version']}.")
    plot_shortening(pooled)


if __name__ == "__main__":
    main()
