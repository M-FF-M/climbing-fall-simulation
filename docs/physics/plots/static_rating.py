"""Plot the two equilibrium gauge readings using the archived IFT rope 2 fit."""
import csv
from pathlib import Path

from latexplot import LatexPlot


def main():
    here = Path(__file__).resolve().parent
    with (here.parents[2] / "measurements/drop_fit/rating-fits.csv").open(newline="") as src:
        fit = next(row for row in csv.DictReader(src)
                   if (row["drop"], row["family"], row["conditioned"]) == ("2", "rebound", "1"))

    # The independent Python fit tabulates kN against extension in metres.
    # At equilibrium each spring supports mg. Divide the extensions by the
    # measured span to show strain relative to unloaded length on both curves.
    mass = list(range(81))
    load = [m * 9.80665 / 1000 for m in mass]
    percent_per_m = 100 / float(fit["length_m"])
    instant = [percent_per_m * (f / float(fit["k"])) ** (1 / float(fit["power"])) for f in load]
    total = [e + percent_per_m * f / float(fit["kr_initial"]) for e, f in zip(instant, load)]
    static_percent = 100 * (total[80] - total[5]) / (100 + total[5])
    assert abs(static_percent - float(fit["rated_static_pct"])) < 1e-6

    plot = LatexPlot()
    plot.plot(mass, total, linewidth=1.2)
    plot.plot(mass, instant, linestyle="--", linewidth=1.2)
    plot.scatter([5, 80], [total[5], total[80]], color="black", tex_markersize=4)
    plot.xlabel("Applied mass (kg)")
    plot.ylabel(r"Equilibrium strain (\%)")
    plot.xlim(0, 83)
    plot.ylim(0, 8)
    plot.tex_xticks([5, 20, 40, 60, 80])
    plot.tex_yticks([2, 4, 6, 8])
    plot.tex_width(10)
    plot.tex_height(2.7)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(here / "static-rating.tex"))
    plot.show_tex()


if __name__ == "__main__":
    main()
