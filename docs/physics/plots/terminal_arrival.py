"""Reproduce the point-eye arrival plots and check the archived local refinements."""
import csv
import math
from pathlib import Path

from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent
CAPTURES = HERE.parents[2] / "captures" / "rust-default"


def measurements(filename, rigidity=None):
    with (CAPTURES / filename).open(newline="") as stream:
        rows = [r for r in csv.DictReader(stream)
                if rigidity is None or float(r["rigidity_Nm2"]) == rigidity]
    start = float(rows[0]["time_s"])
    route = float(rows[0]["route_rest_m"])
    length_error = max(abs(float(r["route_rest_m"]) - route) for r in rows)
    if length_error > 1e-12:
        raise ValueError(f"{filename}: unloaded length changed by {length_error:g} m")
    data = []
    for seat in (r for r in rows if (r["case"], r["phase"]) == ("adaptive", "seated")):
        grid = float(seat["local_step_s"])
        time = float(seat["time_s"])
        local = [r for r in rows if float(r["local_step_s"]) == grid and r["case"] == "adaptive"]
        after = [r for r in local if r["phase"] == "after"]
        assert float(seat["tail_rest_m"]) == float(seat["gap_m"]) == 0
        assert after and any(float(r["tail_rest_m"]) > 0 for r in after)
        assert not any(r["phase"] == "rejected_next" for r in local)
        assert float(after[-1]["time_s"]) - time >= 4e-6 - 1e-14
        impulse = [float(seat[f"eye_on_tip_{axis}_Ns"]) * 1000 for axis in "xyz"]
        data.append((grid * 1e6, (time - start) * 1e6, *impulse))
    assert len(data) == len({r["local_step_s"] for r in rows if r["case"] == "adaptive"})
    print(filename, f"maximum length change {length_error:.3g} m")
    for h, t, *impulse in data:
        print(f"  {h:.7f} us    {t:.7f} us    {math.hypot(*impulse):.6f} mN s", impulse)
    return data


def plot(data, columns, colors, ylabel, ylim, ticks, filename):
    graph = LatexPlot()
    halvings = [round(math.log2(data[0][0] / r[0])) for r in data]
    for column, color in zip(columns, colors, strict=True):
        y = [r[column] for r in data]
        graph.plot(halvings, y, color=color, linewidth=1)
        graph.scatter(halvings, y, color=color, tex_markersize=1.6)
    graph.xlabel(r"$k$")
    graph.ylabel(ylabel)
    graph.xlim(0, halvings[-1])
    graph.ylim(*ylim)
    graph.tex_xticks(list(range(0, halvings[-1] + 1, 2)))
    graph.tex_yticks(ticks)
    graph.tex_axes_at_lower_bounds()
    graph.tex_width(4.9)
    graph.tex_height(2.6)
    graph.tex_code_length(1)
    graph.tex_save_to_file(str(HERE / filename))
    graph.show_tex()


if __name__ == "__main__":
    fall = measurements("terminal-contact-arrival.csv")
    measurements("terminal-one-eye-arrival.csv", 0.0004)
    plot(fall, [1], ["sectionblue"], r"Arrival ($\mu$s)", (12.30, 12.39),
         [12.30, 12.33, 12.36, 12.39], "terminal-arrival-time.tex")
    plot(fall, [2, 3, 4], ["sectionblue", "tumOrange", "black"], r"$J$ (mN\,s)",
         (-30, 20), [-30, -20, -10, 0, 10, 20], "terminal-arrival-impulse.tex")
