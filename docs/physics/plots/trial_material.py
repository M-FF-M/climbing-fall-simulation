"""Plot equilibrium on both branches of the Appendix D rating fit for IFT rope 2."""

import csv
from pathlib import Path

from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent


def main():
    with (HERE.parent / "rope-models/catalogue-fits.csv").open(newline="", encoding="utf-8") as src:
        fit = next(r for r in csv.DictReader(src) if (r["drop"], r["name"]) == ("2", "power"))
    # Appendix D tabulates force in kN against dimensionless strain. At
    # equilibrium the two elements carry the same tension and their strains add.
    k, p, kr0, ratio = (float(fit[field]) for field in ("k", "p", "k2", "ratio"))
    weight_kn = 80 * 9.80665 / 1000
    loads = [i / 100 for i in range(131)]

    def strain_percent(force_kn, kr):
        return 100 * ((force_kn / k)**(1 / p) + force_kn / kr)

    plot = LatexPlot()
    for kr, style in [(kr0, "-"), (ratio * kr0, "--")]:
        plot.plot(loads, [strain_percent(f, kr) for f in loads], linestyle=style, linewidth=1.2)
    equilibria = [strain_percent(weight_kn, kr) for kr in (kr0, ratio * kr0)]
    plot.plot([weight_kn, weight_kn], equilibria, color="black", linestyle=":")
    plot.scatter([weight_kn, weight_kn], equilibria, color="black", tex_markersize=4)
    plot.xlabel("Load (kN)")
    plot.ylabel(r"Total strain (\%)")
    plot.xlim(0, 1.3)
    plot.ylim(0, 40)
    plot.tex_xticks([0.4, 0.8, 1.2])
    plot.tex_yticks([0, 10, 20, 30, 40])
    plot.tex_width(9.5)
    plot.tex_height(3.2)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(HERE / "trial-material.tex"))
    plot.show_tex()


if __name__ == "__main__":
    main()
