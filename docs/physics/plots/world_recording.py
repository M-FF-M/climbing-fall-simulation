"""Plot the heights actually stored in the native 100 FPS default replay."""
import json
from pathlib import Path

from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent
REPLAY = HERE.parents[2] / "captures/rust-default/default-fall-100fps.json"


def main():
    frames = json.loads(REPLAY.read_bytes())["result"]
    times = [frame["time"] for frame in frames]
    plot = LatexPlot()
    for name, color, line in [("climber", "sectionblue", "-"), ("belayer", "tumOrange", "--")]:
        heights = [next(b for b in f["bodies"] if b["name"] == name)["visibleState"]["position"][1]
                   for f in frames]
        plot.plot(times, heights, color=color, linestyle=line, linewidth=1.2)
    plot.xlabel("Time (s)")
    plot.ylabel("Height (m)")
    plot.xlim(0, 4)
    plot.ylim(0, 6.2)
    plot.tex_xticks([0, 1, 2, 3, 4])
    plot.tex_yticks([0, 2, 4, 6])
    plot.tex_axes_at_lower_bounds()
    plot.tex_width(10)
    plot.tex_height(3.2)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(HERE / "world-recording.tex"))
    plot.show_tex()


if __name__ == "__main__":
    main()
