"""Reproduce the fixed/adaptive comparison of the D15a marked reversal."""
import csv
import io
from pathlib import Path
import subprocess

from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent


def simulate(steps, mode):
    command = ["cargo", "run", "--release", "--locked", "--offline", "--quiet",
               "-p", "fall-core", "--example", "adaptive_mesh", "--", str(steps), mode]
    data = subprocess.run(command, cwd=HERE.parents[2], check=True, capture_output=True, text=True)
    rows = [{k: float(v) for k, v in r.items()} for r in csv.DictReader(io.StringIO(data.stdout))]
    assert len(rows) == steps + 1
    for r in rows:
        mark = min(.25, max(0, r["paid_m"]))
        assert abs(r["mark_right_m"] - mark) < 1e-12
        assert abs(r["extension_right_m"] - .14*mark) < 1e-11
        assert abs(r["extension_total_m"] - .035) < 1e-11
    last = rows[-1]
    largest = [max(r[k] for r in rows) for k in ("max_rest_m", "max_chord_m", "guide_N")]
    across = next(i for i, r in enumerate(rows) if r["paid_m"] >= .25)
    returned = next(r["time_s"] for r in rows[across:] if r["paid_m"] <= 0)
    if mode == "automatic":
        assert largest[0] <= .375 and largest[1] <= .5
    print(f"{mode}, {1.6e6/steps:.0f} us: final counts {last['left_count']:.0f}, {last['right_count']:.0f}, "
          f"max rest {largest[0]:.6f} m, chord {largest[1]:.6f} m, guide {largest[2]:.4f} N. "
          f"Mark fully across {rows[across]['time_s']:.5f} s, back {returned:.5f} s.")
    return rows


def plot_pair(name, x, lines, ylabel, ylim, ticks):
    plot = LatexPlot()
    for y, color, style in lines:
        plot.plot(x, y, color=color, linestyle=style, linewidth=1.1)
    plot.xlabel("$t$ (s)")
    plot.ylabel(ylabel)
    plot.xlim(0, 1.6)
    plot.ylim(*ylim)
    plot.tex_xticks([0, .4, .8, 1.2, 1.6])
    plot.tex_yticks(ticks)
    plot.tex_axes_at_lower_bounds()
    plot.tex_width(4.9)
    plot.tex_height(3.0)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(HERE / name))
    plot.show_tex()


def main():
    fixed = simulate(16_000, "fixed")
    adaptive = simulate(16_000, "automatic")
    fine = simulate(32_000, "automatic")
    t = [r["time_s"] for r in adaptive]
    common = list(zip(adaptive, fine[::2], strict=True))
    assert all(abs(a["time_s"] - b["time_s"]) < 1e-14 for a, b in common)
    print("Maximum 100 vs 50 us guide force difference "
          f"{max(abs(a['guide_N'] - b['guide_N']) for a, b in common):.4f} N")
    plot_pair("automatic-split-lengths.tex", t,
              [([r["max_rest_m"] for r in fixed], "black", ":"),
               ([r["max_rest_m"] for r in adaptive], "sectionblue", "-")],
              "Longest piece (m)", (0, 1), [0, .25, .5, .75, 1])
    plot_pair("automatic-split-counts.tex", t,
              [([r["left_count"] for r in adaptive], "sectionblue", "-"),
               ([r["right_count"] for r in adaptive], "tumOrange", "--")],
              "Pieces per strand", (7.5, 12.5), [8, 9, 10, 11, 12])


if __name__ == "__main__":
    main()
