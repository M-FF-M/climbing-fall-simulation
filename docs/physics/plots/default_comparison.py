"""Plot the synchronized 1 ms channels and tabulate the Rust refinement runs."""
import csv
import gzip
import json
from pathlib import Path

from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent
DATA = HERE.parents[2] / "scenarios/comparisons/default-fall"


def panel(rows, name, channels, time_ticks, y_ticks, y_limits, label, scale=1, wide=False, prefix="default",
          series=("rust", "js"), xlabel="$t$ (s)"):
    p = LatexPlot()
    # Keep every sample in the time window. The plotting library simplifies
    # the drawn path in physical page coordinates after applying axis scales.
    start, stop = time_ticks[0], time_ticks[-1]
    selection = [r for r in rows if start - 1e-12 <= r["time_s"] <= stop + 1e-12]
    times = [r["time_s"] for r in selection]
    for engine, (color, style) in zip(series, (("sectionblue", "-"), ("tumOrange", "--")), strict=True):
        for channel in channels:
            p.plot(times, [scale * r[f"{engine}_{channel}"] for r in selection],
                   color=color, linestyle=style, linewidth=1.05, pathtolerance=0.005)
    p.xlabel(xlabel)
    p.ylabel(label)
    p.xlim(start, stop)
    p.ylim(*y_limits)
    p.tex_xticks(time_ticks)
    p.tex_yticks(y_ticks)
    p.tex_axes_at_lower_bounds()
    p.tex_width(11.6 if wide else 6)
    p.tex_height(3.2)
    p.tex_code_length(1)
    p.tex_save_to_file(str(HERE / f"{prefix}-{name}.tex"))
    p.show_tex()


def main():
    with gzip.open(DATA / "channels.csv.gz", "rt", encoding="ascii", newline="") as f:
        rows = [{k: float(v) for k, v in r.items()} for r in csv.DictReader(f)]
    full = [0, 1, 2, 3, 4]
    panel(rows, "heights", ["climber_y_m", "belayer_y_m"], full,
          [0, 2, 4, 6], (0, 6.1), "Height (m)")
    panel(rows, "rebound", ["climber_y_m"], [1, 1.1, 1.2, 1.3, 1.4],
          [2.2, 2.25, 2.3], (2.18, 2.34), "Climber height (m)")
    for who in ("climber", "belayer"):
        panel(rows, who + "-span", [who + "_span_N"], full, [0, 1, 2], (-0.2, 2.6),
              who.capitalize() + " strand (kN)", scale=0.001)
    panel(rows, "catch-force", ["climber_rope_force_N"], [0.6, 0.7, 0.8, 0.9, 1.0],
          [0, 1, 2], (0, 2.6), "Rope force on climber (kN)", scale=0.001, wide=True)

    metrics = json.loads((DATA / "summary.json").read_text(encoding="utf-8"))
    table = []
    for engine, run in [("JS", metrics["js"]), *(("Rust", r) for r in metrics["rust"])]:
        peak = run["first_catch_sampled_peaks"]["climber_rope_force_N"]
        table.append(f'{engine} & {1e6*run["step_s"]:g} & {run["firstBottom"]["height_m"]:.4f} & '
                     f'{run["firstRebound"]["height_m"]:.4f} & {peak["force_N"]/1000:.3f} & '
                     f'{peak["time_s"]:.3f}' + r" \\")
    (HERE / "default-refinement.tex").write_text("\n".join(table) + "\n", encoding="ascii", newline="\n")


if __name__ == "__main__":
    main()
