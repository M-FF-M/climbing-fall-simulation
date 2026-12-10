"""Reproduce the Rust stopper sweep and check the reaction and emerging tail."""
import csv
import io
from pathlib import Path
import subprocess

from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]


def main(output=HERE):
    cmd = ["cargo", "run", "--release", "--locked", "--offline", "--quiet",
           "-p", "fall-core", "--example", "rope_seat"]
    run = subprocess.run(cmd, cwd=ROOT, check=True, capture_output=True, text=True)
    rows = list(csv.DictReader(io.StringIO(run.stdout)))
    pulls = list(range(49))
    assert [int(r["pull_n"]) for r in rows] == pulls
    reaction, lengths = [], []
    for pull, row in zip(pulls, rows):
        gap = max(pull - 32, 0) * 0.001**2 / 0.03
        expected_length = gap / (1.25 + gap)
        assert abs(float(row["reaction_n"]) - max(32 - pull, 0)) < 1e-10
        assert abs(float(row["gap_m"]) - gap) < 1e-14
        assert abs(float(row["tail_rest_m"]) - expected_length) < 1e-14
        assert (row["seated"] == "true") == (pull <= 32)
        reaction.append(float(row["reaction_n"]))
        lengths.append(1000 * float(row["tail_rest_m"]))

    for values, name, ylabel, ticks, color in [
            (reaction, "reaction", "Stop reaction (N)", [0, 8, 16, 24, 32], "sectionblue"),
            (lengths, "length", "Unloaded tail (mm)", [0, 0.1, 0.2, 0.3, 0.4], "tumOrange")]:
        plot = LatexPlot()
        top = max(values) * 1.08
        plot.plot([32, 32], [0, top], color="gray", linestyle=":", linewidth=0.7)
        plot.plot(pulls, values, color=color, linewidth=1.2)
        plot.scatter(pulls[::8], values[::8], color=color, marker="o", tex_markersize=2.8)
        plot.xlabel("Exterior pull (N)")
        plot.ylabel(ylabel)
        plot.xlim(0, 50)
        plot.ylim(0, top)
        plot.tex_xticks([0, 8, 16, 24, 32, 40, 48])
        plot.tex_yticks(ticks)
        plot.tex_axes_at_lower_bounds()
        plot.tex_width(6.1)
        plot.tex_height(3.2)
        plot.tex_code_length(1)
        plot.tex_save_to_file(str(output / f"rope-seat-{name}.tex"))
        plot.show_tex()
    print(f"49 loads checked; 48 N pays out {lengths[-1]:.6f} mm after 1 ms")
    pulse = subprocess.run([*cmd, "--", "--return"], cwd=ROOT, check=True,
                           capture_output=True, text=True)
    print("5 ms pull followed by release")
    print(pulse.stdout.strip())


if __name__ == "__main__":
    main()
