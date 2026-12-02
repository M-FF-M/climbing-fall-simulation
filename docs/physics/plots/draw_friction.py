"""Rebuild the handbook figure from the two archived JavaScript SLS runs."""

import csv
from io import TextIOWrapper
from pathlib import Path
from zipfile import ZipFile

from latexplot import LatexPlot


PLOTS = Path(__file__).resolve().parent
CAPTURES = PLOTS.parents[2] / "baselines" / "js-sls"


def add_trace(plot, case, label, linestyle):
    """Plot all 1 ms samples. The archived force is in newtons."""
    with ZipFile(CAPTURES / f"{case}.zip") as archive:
        with archive.open(f"{case}-channels.csv") as data:
            samples = csv.DictReader(TextIOWrapper(data, encoding="utf-8"))
            time_s, force_kN = [], []
            for sample in samples:
                time_s.append(float(sample["time_s"]))
                force_kN.append(float(sample["climber_rope_force_N"]) / 1000)
    plot.plot(time_s, force_kN, label=label, linestyle=linestyle, linewidth=1.2)


def main():
    plot = LatexPlot()
    add_trace(plot, "staggered", r"$\mu=0.125$", "-")
    add_trace(plot, "staggered-frictionless", r"$\mu=0$", "--")
    plot.xlabel("Time (s)")
    plot.ylabel("Rope force (kN)")
    plot.xlim(0, 3)
    plot.ylim(0, 3)
    plot.tex_width(12)
    plot.tex_height(4.5)
    plot.addgrid()
    plot.legend(loc="upper right")
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(PLOTS / "draw-friction.tex"))
    plot.show_tex()


if __name__ == "__main__":
    main()
