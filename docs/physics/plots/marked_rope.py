"""Reproduce the marked-section reversal and compare with material coordinates."""
import csv
import io
from pathlib import Path
import subprocess

from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent


def run(steps_per_ms):
    command = ["cargo", "run", "--locked", "--offline", "--quiet", "-p", "fall-core",
               "--example", "marked_rope", "--", str(steps_per_ms)]
    result = subprocess.run(command, cwd=HERE.parents[2], check=True,
                            capture_output=True, text=True)
    rows = [{key: float(value) for key, value in row.items()}
            for row in csv.DictReader(io.StringIO(result.stdout))]
    assert len(rows) == 49 * steps_per_ms + 1
    for row in rows:
        assert abs(row["rest_m"] - 2) < 1e-13
        assert abs(row["mass_kg"] - .15) < 1e-14
    # After the pulse, the marked interval is [1-width, 1] in the original
    # rope coordinate. The moving boundary between the two spans is 1-q.
    history = rows[11 * steps_per_ms:]
    width = history[0]["marked_right_m"]
    assert .025 < width < .055 and history[0]["marked_left_m"] == 0
    for row in history:
        right = min(width, max(0, row["paid_m"]))
        assert abs(row["marked_right_m"] - right) < 1e-13
        assert abs(row["marked_left_m"] - (width - right)) < 1e-13
    left = next(row["time_s"] for row in history if row["marked_right_m"] == 0)
    returned = next(row["time_s"] for row in history if row["time_s"] > left and row["marked_left_m"] == 0)
    print(f"{1_000/steps_per_ms:7.3f} us    {1000*width:8.4f} mm"
          f"    {1000*left:7.4f} ms    {1000*returned:7.4f} ms")
    return history


def main():
    print("Step           Mark width       Wholly left      Wholly right again")
    for resolution in (10, 20, 40, 80):
        rows = run(resolution)
        if resolution == 20:
            figure_rows = rows
    plot = LatexPlot()
    time = [1000 * r["time_s"] for r in figure_rows]
    plot.plot(time, [1000*r["marked_right_m"] for r in figure_rows], color="sectionblue", linewidth=1.1)
    plot.plot(time, [1000*r["marked_left_m"] for r in figure_rows],
              linestyle="--", color="tumOrange", linewidth=1.1)
    plot.xlabel("$t$ (ms)")
    plot.ylabel("Marked length (mm)")
    plot.xlim(10, 50)
    plot.ylim(-2, 43)
    plot.tex_xticks([10, 20, 30, 40, 50])
    plot.tex_yticks([0, 10, 20, 30, 40])
    plot.tex_axes_at_lower_bounds()
    plot.tex_width(10)
    plot.tex_height(3.0)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(HERE / "marked-rope.tex"))
    plot.show_tex()


if __name__ == "__main__":
    main()
