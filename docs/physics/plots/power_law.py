"""Plot the instantaneous force at two fixed internal strains for IFT rope 2."""

import csv
from pathlib import Path

from latexplot import LatexPlot


def main():
    here = Path(__file__).resolve().parent
    fits = here.parents[2] / "measurements/drop_fit/rating-fits.csv"
    with fits.open(encoding="utf-8", newline="") as source:
        fit = next(row for row in csv.DictReader(source)
                   if (row["drop"], row["family"], row["conditioned"]) == ("2", "rebound", "1"))

    # Evaluate the displacement form from the Python fit (metres and kN).
    length = float(fit["length_m"])
    k, p = float(fit["k"]), float(fit["power"])
    elongation_pct = [i / 4 for i in range(121)]
    plot = LatexPlot()
    for z, style in [(0, "-"), (0.05, "--")]:
        forces = [k * max(length * (pct / 100 - z), 0.0)**p for pct in elongation_pct]
        plot.plot(elongation_pct, forces, label=rf"$z={100 * z:.0f}\%$",
                  linestyle=style, linewidth=1.2)
    plot.xlabel(r"Elongation (\%)")
    plot.ylabel("Tension (kN)")
    plot.xlim(0, 30)
    plot.ylim(0, 7)
    plot.tex_xticks([5, 10, 15, 20, 25, 30])
    plot.tex_yticks([2, 4, 6])
    plot.tex_width(10)
    plot.tex_height(3.2)
    plot.legend(loc="upper left")
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(here / "power-law.tex"))
    plot.show_tex()


if __name__ == "__main__":
    main()
