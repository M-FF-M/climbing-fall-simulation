"""Reproduce the native and WebAssembly overlays for the complete fitted-rope fall."""
import csv
import gzip
import json
import statistics

from default_comparison import HERE, panel
from latexplot import LatexPlot

DATA = HERE.parents[2] / "scenarios/comparisons/native-wasm"


def bolt_pulse(rows):
    """Draw each measured bolt reaction across the millisecond it actually represents."""
    plot = LatexPlot()
    for name, color, line in (("native", "sectionblue", "-"), ("wasm", "tumOrange", "--")):
        times, loads = [], []
        for ms in range(2011, 2019):
            times.extend([ms - 2001, ms - 2000])
            loads.extend([rows[ms][name + "_draw1_bolt_mean_N"]] * 2)
        plot.plot(times, loads, color=color, linestyle=line, linewidth=1.05)
    plot.xlabel("ms after 2 s")
    plot.ylabel("Bolt 1 load (N)")
    plot.xlim(10, 18)
    plot.ylim(-2, 52)
    plot.tex_xticks([10, 12, 14, 16, 18])
    plot.tex_yticks([0, 20, 40])
    plot.tex_axes_at_lower_bounds()
    plot.tex_width(6)
    plot.tex_height(3.2)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(HERE / "platform-bolt-pulse.tex"))
    plot.show_tex()


def timing_table():
    timings = json.loads((DATA / "timing.json").read_text(encoding="utf-8"))
    lines = []
    for label, key in (("Native", "native"), ("Wasm", "wasm")):
        run = timings[key]
        repeat = run["integration_s"]
        lines.append(f'{label} & {statistics.median(repeat):.2f} & {min(repeat):.2f}--{max(repeat):.2f}'
                     f' & {run["integration_and_sampling_s"]:.2f} & {1000 * run["output_copy_s"]:.3f}' + r" \\")
    (HERE / "platform-timing.tex").write_text("\n".join(lines) + "\n", encoding="ascii", newline="\n")


if __name__ == "__main__":
    with gzip.open(DATA / "channels.csv.gz", "rt", encoding="ascii", newline="") as src:
        rows = [{k: float(v) for k, v in row.items()} for row in csv.DictReader(src)]
    style = dict(series=("native", "wasm"), prefix="platform")
    panel(rows, "height", ["climber_y_m", "belayer_y_m"], [0, 1, 2, 3], [0, 2, 4, 6, 8],
          (-0.1, 8.15), "Harness height (m)", **style)
    panel(rows, "force", ["climber_rope_force_N"], [0, 1, 2, 3], [0, 1, 2],
          (0, 2.7), "Climber rope force (kN)", scale=0.001, **style)
    # Use integer milliseconds relative to 1.75 s to keep the fast transient legible.
    eye = [dict(r, time_s=ms - 1750) for ms, r in enumerate(rows) if 1759 <= ms <= 1767]
    panel(eye, "eye-pulse", ["draw5_eye_N"], [9, 11, 13, 15, 17], [870, 890, 910],
          (855, 925), "Eye 5 force (N)", xlabel="ms after 1.75 s", **style)
    bolt_pulse(rows)
    timing_table()
