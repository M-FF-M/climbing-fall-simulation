"""Reproduce the two positive-length trajectories and their refinement table."""
import csv
import io
from pathlib import Path
import subprocess

from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent


def graph(data, key, scale, label, ticks, name):
    p = LatexPlot()
    for stretch, color in [(1.12, "sectionblue"), (1.001, "tumOrange")]:
        for step in (0.05, 1):
            samples = data[stretch, step]
            t = [row["time_s"] * 1e6 for row in samples]
            y = [row[key] * scale for row in samples]
            if step == 1:
                p.scatter(t, y, color=color, tex_markersize=2.8)
            else:
                p.plot(t, y, color=color, linewidth=1)
    p.xlabel(r"$t$ ($\mu$s)")
    p.ylabel(label)
    p.xlim(0, 40)
    p.ylim(ticks[0], ticks[-1])
    p.tex_xticks([0, 10, 20, 30, 40])
    p.tex_yticks(ticks)
    p.tex_axes_at_lower_bounds()
    p.tex_width(4.9)
    p.tex_height(2.6)
    p.tex_code_length(1)
    p.tex_save_to_file(str(HERE / name))
    p.show_tex()


if __name__ == "__main__":
    example = subprocess.run(
        ["cargo", "run", "--quiet", "--release", "--offline", "--locked",
         "-p", "fall-core", "--example", "terminal_interval"],
        cwd=HERE.parents[2], check=True, capture_output=True, text=True,
    )
    data = {}
    for row in csv.DictReader(io.StringIO(example.stdout)):
        values = {k: float(v) for k, v in row.items() if k != "method"}
        data.setdefault((values["inner_stretch"], values["step_us"]), []).append(values)
    graph(data, "feed_m_s", 1, r"$u$ (m/s)", [-1, 0, 1, 2], "terminal-interval-feed.tex")
    graph(data, "tail_rest_m", 1e6, r"$R$ ($\mu$m)", [270, 285, 300, 315, 330],
          "terminal-interval-rest.tex")
    for step in (4, 2, 1, 0.1):
        pairs = [(row, ref) for stretch in (1.12, 1.001)
                 for row, ref in zip(data[stretch, step], data[stretch, 0.05], strict=True)]
        for key in ("feed_m_s", "tail_rest_m", "tip_x_m_s", "retarded_extension_m"):
            error = max(abs(row[key] - ref[key]) for row, ref in pairs)
            print(f"{step:g} us  {key}  {error:.6g}")
