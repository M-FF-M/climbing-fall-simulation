"""Plot the measured sling loads and the belayer's approach in the saved Rust preview."""
import json
import math
from pathlib import Path

from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent
REPLAY = HERE.parents[2] / "captures/rust-default/default-fall-slung-power-law-preview-100fps.json"


def save(plot, filename, ylabel, xlim, ylim, xticks, yticks):
    plot.xlabel("Time (s)")
    plot.ylabel(ylabel)
    plot.xlim(*xlim)
    plot.ylim(*ylim)
    plot.tex_xticks(xticks)
    plot.tex_yticks(yticks)
    plot.tex_axes_at_lower_bounds()
    plot.tex_width(4.9)
    plot.tex_height(2.8)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(HERE / filename))
    plot.show_tex()


if __name__ == "__main__":
    frames = json.loads(REPLAY.read_bytes())["result"]
    times = [f["time"] for f in frames]
    forces = LatexPlot()
    for i, (color, style) in enumerate([("black", ":"), ("tumOrange", "--"), ("sectionblue", "-")], 1):
        slings = [next(b for b in f["bodies"] if b["name"] == f"sling {i}") for f in frames]
        forces.plot(times, [b["forces"]["current"] / 1000 for b in slings],
                    color=color, linestyle=style, linewidth=1.1)
    save(forces, "slung-replay-loads.tex", "Sling load (kN)", (0, 2), (0, 4), [0, 0.5, 1, 1.5, 2], [0, 1, 2, 3, 4])

    approach = LatexPlot()
    end_times, gaps = [], []
    for frame in frames:
        if frame["time"] < 1.70:
            continue
        bodies = frame["bodies"]
        belayer, first_eye = (next(b["visibleState"]["position"] for b in bodies if b["name"] == name)
                              for name in ("belayer", "quickdraw"))
        end_times.append(frame["time"])
        gaps.append(1000 * math.dist(belayer, first_eye))
    approach.plot(end_times, gaps, color="sectionblue", linewidth=1.2)
    approach.scatter(end_times[-1:], gaps[-1:], color="black", tex_markersize=3)
    save(approach, "slung-replay-gap.tex", "End to eye (mm)", (1.7, 1.94), (0, 240),
         [1.7, 1.8, 1.9], [0, 80, 160, 240])
