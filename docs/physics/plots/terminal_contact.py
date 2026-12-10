"""Plot the approach to the first eye, using the accepted full-world rows."""
import csv
from pathlib import Path

from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent
TRACE = HERE.parents[2] / "captures/rust-default/terminal-contact.csv"


def graph(rows, channel, scale, name, label, top):
    p = LatexPlot()
    start = float(rows[0]["time_s"])
    # Draw the coarser dashed curve last so coincident runs show both colours.
    for step, color, style in [(0.3125e-6, "sectionblue", "-"), (0.625e-6, "tumOrange", "--")]:
        selected = [rows[0]] + [r for r in rows if r["case"] == "adaptive" and r["phase"] == "accepted"
                                and float(r["local_step_s"]) == step]
        t = [(float(r["time_s"]) - start) * 1e6 for r in selected]
        y = [float(r[channel]) * scale for r in selected]
        p.plot(t, y, color=color, linestyle=style, linewidth=1.1)
        p.scatter(t[-1:], y[-1:], color=color, tex_markersize=3)
    p.xlabel(r"$t-t_0$ ($\mu$s)")
    p.ylabel(label)
    p.xlim(0, 12.5)
    p.ylim(0, top)
    p.tex_xticks([0, 3, 6, 9, 12])
    p.tex_yticks([0, top/4, top/2, 3*top/4, top])
    p.tex_axes_at_lower_bounds()
    p.tex_width(4.9)
    p.tex_height(2.6)
    p.tex_code_length(1)
    p.tex_save_to_file(str(HERE / name))
    p.show_tex()


if __name__ == "__main__":
    with TRACE.open(newline="") as src:
        rows = list(csv.DictReader(src))
    graph(rows, "tail_rest_m", 1e6, "terminal-contact-rest.tex", r"$R$ ($\mu$m)", 8)
    graph(rows, "transverse_damping_N", 1e-3, "terminal-contact-load.tex", r"$|F_\perp|$ (kN)", 16)
