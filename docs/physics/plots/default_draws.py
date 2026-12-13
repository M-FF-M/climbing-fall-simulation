"""Plot Rust minus JavaScript passage and strand-force samples in the default fall."""
import csv
import gzip

from default_comparison import DATA, HERE
from latexplot import LatexPlot


def main():
    with gzip.open(DATA / "draws.csv.gz", "rt", encoding="ascii", newline="") as f:
        rows = [{k: float(v) for k, v in r.items()} for r in csv.DictReader(f)]
    styles = [("draw1", "sectionblue", "-"), ("draw2", "tumOrange", "--"), ("draw3", "teal", ":")]
    passage, forces = LatexPlot(), LatexPlot()
    pulse = [r for r in rows if 0.630 - 1e-12 <= r["time_s"] <= 0.646 + 1e-12]
    for draw, color, style in styles:
        for panel, samples, channel in ((passage, rows, draw + "_passage_m"),
                                        (forces, pulse, draw + "_outgoing_N")):
            panel.plot([1000 * r["time_s"] for r in samples],
                       [r["rust_" + channel] - r["js_" + channel] for r in samples],
                       color=color, linestyle=style, linewidth=1.2)
    forces.plot([1000 * r["time_s"] for r in pulse],
                [r["rust_climber_span_N"] - r["js_climber_span_N"] for r in pulse],
                color="black", linestyle="-.", linewidth=1.2)
    for plot, name, ylabel, xticks, yticks, ylim in (
            (passage, "passage", r"$\Delta q$ (m)", [0, 250, 500, 750], [-0.6, -0.4, -0.2, 0], (-0.62, 0.08)),
            (forces, "pulse", r"$\Delta F$ (N)", [630, 634, 638, 642, 646], [-400, -200, 0, 100], (-410, 140))):
        plot.xlabel("$t$ (ms)")
        plot.ylabel(ylabel)
        plot.xlim(xticks[0], xticks[-1])
        plot.ylim(*ylim)
        plot.tex_xticks(xticks)
        plot.tex_yticks(yticks)
        plot.tex_axes_at_lower_bounds()
        plot.tex_width(6)
        plot.tex_height(3.4)
        plot.tex_code_length(1)
        plot.tex_save_to_file(str(HERE / f"default-draws-{name}.tex"))
        plot.show_tex()


if __name__ == "__main__":
    main()
