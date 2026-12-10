"""Reproduce the two-mass oscillation and its mechanical energy budget from Rust."""

import csv
import io
from pathlib import Path
import subprocess

from latexplot import LatexPlot


HERE = Path(__file__).resolve().parent
MODES = {"off": "Off", "stretch": "Stretch only", "transverse": "Transverse only", "both": "Both"}
ENERGY = ("mechanical_j", "stretch_loss_j", "transverse_loss_j")


def main():
    cmd = ["cargo", "run", "--quiet", "--offline", "--locked", "-p", "fall-core",
           "--example", "segment_damping"]
    result = subprocess.run(cmd, cwd=HERE.parents[2], check=True, capture_output=True, text=True)
    samples = {}
    for row in csv.DictReader(io.StringIO(result.stdout)):
        key = (row["mode"], int(row["step_us"]))
        samples.setdefault(key, []).append({k: float(v) for k, v in row.items() if k != "mode"})

    table = [r"\begin{tabular}{lrrr}", r"Enabled & Axial loss & Transverse loss & Mechanical energy \\",
             r"\hline"]
    for mode, label in MODES.items():
        residuals = []
        for step_us in (50, 25):
            run = samples[mode, step_us]
            assert [r["time_us"] for r in run] == list(range(0, 1_000_001, 5_000))
            residuals.append(max(abs(sum(r[k] for k in ENERGY) - 0.0375) for r in run))
        assert residuals[1] < 0.51 * residuals[0] and residuals[1] < 0.000005
        last = samples[mode, 25][-1]
        table.append(f"{label} & {1000*last['stretch_loss_j']:.3f} & "
                     f"{1000*last['transverse_loss_j']:.3f} & {1000*last['mechanical_j']:.3f}" + r" \\")
    (HERE / "segment-damping-table.tex").write_text("\n".join([*table, r"\end{tabular}", ""]),
                                                     encoding="utf-8")

    plot = LatexPlot()
    for mode, label, style in [("off", "Damping off", "--"), ("both", "Both enabled", "-")]:
        run = samples[mode, 25]
        plot.plot([r["time_us"] / 1e6 for r in run], [100 * r["extension_m"] for r in run],
                  label=label, linestyle=style, linewidth=1.2)
    plot.xlabel("Time (s)")
    plot.ylabel("Extension (cm)")
    plot.xlim(0, 1)
    plot.ylim(-12, 12)
    plot.tex_axes_at_lower_bounds()
    plot.tex_xticks([0, 0.2, 0.4, 0.6, 0.8, 1])
    plot.tex_yticks([-10, -5, 0, 5, 10])
    plot.tex_width(10)
    plot.tex_height(3.2)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(HERE / "segment-damping.tex"))
    plot.show_tex()


if __name__ == "__main__":
    main()
