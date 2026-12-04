"""Reproduce the four Python starting points and plot them beside the archived fits."""

import csv
import sys
from pathlib import Path

from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
REPORT = HERE.parent / "rope-models"
sys.path.insert(0, str(ROOT / "measurements/drop_fit"))
from analyse_ratings import catalogue
from ratings import GAUGE_RATIO, W, explicit_seed


def main():
    with (REPORT / "catalogue-defaults.csv").open(newline="", encoding="utf-8") as src:
        priors = {r["held_out"]: r for r in csv.DictReader(src) if r["law"] == "power"}
    with (REPORT / "catalogue-fits.csv").open(newline="", encoding="utf-8") as src:
        fits = {r["drop"]: r for r in csv.DictReader(src) if r["name"] == "power"}

    fixture = []
    plot = LatexPlot()
    for path in sorted((ROOT / "measurements").glob("*_Report_*.csv")):
        number = path.name.split("_")[0]
        prior = priors[number]
        if set(prior["training"].split()) != {"1", "2", "3", "4"} - {number}:
            raise ValueError(f"Incorrect training set for rope {number}")
        target = catalogue(path)
        p, rho, median_s = (float(prior[k]) for k in ("power", "set_fraction", "tau_seed"))
        seed = explicit_seed(target, p, tau=min(5., max(.01, median_s)), set_fraction=rho)
        fixture.append((number, target.peak, 100*target.dynamic, 100*target.static,
                        p, rho, median_s, prior["b_slope"], prior["b_intercept"],
                        seed.tau, seed.share))

        # Only the comparison symbol uses the final fit. Its published K (kN)
        # recovers A under the test weight, hence the share of the gauge equation.
        fit = fits[number]
        s = float(fit["static_pct"])/100
        instant = (W/float(fit["k"]))**(1/float(fit["p"]))
        fitted = instant * (1-(1+s)*GAUGE_RATIO**(1/float(fit["p"]))) / s
        x = int(number)
        plot.plot([x, x], [100*seed.share, 100*fitted], color="black", linewidth=0.6)
        plot.scatter([x], [100*seed.share], color="b", tex_markersize=5)
        plot.scatter([x], [100*fitted], color="black", marker="s", tex_markersize=5)

    if [row[0] for row in fixture] != ["1", "2", "3", "4"]:
        raise ValueError("Expected one rating triple for each of the four IFT ropes")
    destination = ROOT / "crates/fall-core/tests/data/quarter-sine-seeds.csv"
    with destination.open("w", newline="", encoding="utf-8") as out:
        writer = csv.writer(out, lineterminator="\n")
        writer.writerow(("drop", "impact_kN", "dynamic_pct", "static_pct", "p", "set_fraction",
                         "median_s", "b_slope", "b_intercept_s", "seed_tau_s", "seed_share"))
        writer.writerows(fixture)
    plot.xlabel("IFT rope")
    plot.ylabel(r"Static gauge share $u$ (\%)")
    plot.xlim(0, 4.5)
    plot.ylim(0, 90)
    plot.tex_xticks([1, 2, 3, 4])
    plot.tex_yticks([0, 25, 50, 75])
    plot.tex_width(8)
    plot.tex_height(2.8)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(HERE / "quarter-sine-seed.tex"))
    plot.show_tex()


if __name__ == "__main__":
    main()
