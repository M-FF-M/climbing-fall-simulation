"""Reproduce the fine-world comparison and handbook plots from the Rust example."""
import csv
import io
from pathlib import Path
import subprocess

from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent


def graph(rows, channel, label, limits, ticks, filename):
    p = LatexPlot()
    for stretch, color in [(1.030, "sectionblue"), (1.012, "tumOrange")]:
        windows = [r for r in rows if r["window_us"] == 25 and r["inner_stretch"] == stretch]
        t = [r["time_s"] * 1e6 for r in windows]
        ref = [r["ref_" + channel] for r in windows]
        kick = [r["kick_" + channel] for r in windows]
        if channel == "feed_m_s":
            # The rig starts at rest relative to the eye in the feed coordinate.
            p.plot([0, *t], [0, *ref], color=color, linewidth=1.0)
        else:
            # Each axial load is an interval mean, placed at the midpoint.
            t = [end - 12.5 for end in t]
            p.plot(t, ref, color=color, linewidth=1.0)
        p.scatter(t, kick, color=color, tex_markersize=2)
    p.xlabel(r"$t$ ($\mu$s)")
    p.ylabel(label)
    p.xlim(0, 300)
    p.ylim(*limits)
    p.tex_xticks([0, 100, 200, 300])
    p.tex_yticks(ticks)
    p.tex_axes_at_lower_bounds()
    p.tex_width(4.9)
    p.tex_height(2.6)
    p.tex_code_length(1)
    p.tex_save_to_file(str(HERE / filename))
    p.show_tex()


if __name__ == "__main__":
    example = subprocess.run(
        ["cargo", "run", "--quiet", "--release", "--locked", "--offline",
         "-p", "fall-core", "--example", "terminal_kick"],
        cwd=HERE.parents[2], check=True, capture_output=True, text=True,
    )
    rows = [{key: float(value) for key, value in row.items()}
            for row in csv.DictReader(io.StringIO(example.stdout))]
    graph(rows, "feed_m_s", r"$u$ (m/s)", (-2, 2), [-2, -1, 0, 1, 2],
          "terminal-kick-feed.tex")
    graph(rows, "mean_x_N", r"$\bar F_x$ (N)", (40, 200), [40, 80, 120, 160, 200],
          "terminal-kick-load.tex")
    for width in (100, 50, 25):
        windows = [r for r in rows if r["window_us"] == width]
        feed_error = max(abs(r["kick_feed_m_s"] - r["ref_feed_m_s"]) for r in windows)
        load_error = max(r["impulse_error_Ns"] for r in windows) / (width * 1e-6)
        print(f"{width} us: max feed error {feed_error:.5f} m/s, "
              f"max mean force error {load_error:.3f} N")
