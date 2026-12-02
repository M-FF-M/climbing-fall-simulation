"""Compare the analytic relaxation at fixed strain with the archived JS material."""

import csv
from math import exp
from pathlib import Path

from latexplot import LatexPlot


def main():
    here = Path(__file__).resolve().parent
    fixture = here.parents[2] / "crates/fall-core/tests/data/js-sls-hold.csv"
    with fixture.open(encoding="utf-8", newline="") as source:
        rows = list(csv.DictReader(source))

    # Step from zero to 10% strain in the material used for the JS fall captures.
    force_at_loading_n = 0.1 / 0.079e-3
    times = [float(row["time_s"]) for row in rows]
    exact_kn = [force_at_loading_n * (0.6 + 0.4 * exp(-t / 0.1)) / 1000 for t in times]

    plot = LatexPlot()
    plot.plot(times, exact_kn, linewidth=1.2)
    plot.scatter(times[::5], [float(row["force_n"]) / 1000 for row in rows[::5]], tex_markersize=4)
    plot.xlabel("Time (s)")
    plot.ylabel("Axial force (kN)")
    plot.xlim(0, 0.5)
    plot.ylim(0, 1.3)
    plot.tex_xticks([0.1, 0.2, 0.3, 0.4, 0.5])
    plot.tex_yticks([0.4, 0.8, 1.2])
    plot.tex_width(10)
    plot.tex_height(3.2)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(here / "sls-hold.tex"))
    plot.show_tex()


if __name__ == "__main__":
    main()
