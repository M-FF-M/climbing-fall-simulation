"""Compare matched native time steps and the archived JS mesh at 100 FPS."""
import argparse
import csv
import io
import json
import math
from pathlib import Path
import zipfile

from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
CAPTURE = ROOT / "captures/rust-default"


def frames(text):
    """Group per-strand rows in belayer-to-climber order at each physical time."""
    grouped = []
    for row in csv.DictReader(io.StringIO(text)):
        if int(row["span"]) == 0:
            grouped.append([])
        frame = grouped[-1]
        assert int(row["span"]) == len(frame)
        frame.append({key: float(value) if value else None for key, value in row.items()})
    assert len(grouped) == 401
    for i, frame in enumerate(grouped):
        assert len(frame) == 4 and all(abs(r["time_s"] - i / 100) < 1e-14 for r in frame)
    return grouped


def chord_range(frame):
    vertices = next(b for b in frame["bodies"] if b["type"] == "rope")["visibleState"]["segmentPositions"]
    lengths = [math.dist(a, b) for a, b in zip(vertices, vertices[1:])]
    return min(lengths), max(lengths)


def lower_draw_loads(coarse, fine, output_dir):
    """Compare every physics-step load in (1.40, 1.70] s via 10 ms windows."""
    plot = LatexPlot()
    plot.yscale("log", nonpositive="mask")
    positive = []
    for label, run, color, style in [("coarse", coarse, "sectionblue", "-"),
                                     ("fine", fine, "tumOrange", "--")]:
        windows = [f[0] for f in run[141:171]]
        for r in windows:
            assert 0 <= r["mean_guide_N"] <= r["peak_guide_N"] + 1e-10
            assert r["guide_N"] <= r["peak_guide_N"]
            assert r["time_s"] - 0.01 < r["peak_time_s"] <= r["time_s"]
        peak = max(windows, key=lambda r: r["peak_guide_N"])
        highest_mean = max(windows, key=lambda r: r["mean_guide_N"])
        print(f"{label} lower guide (all steps): peak {peak['peak_guide_N']:.1f} N at "
              f"{peak['peak_time_s']:.7f} s, largest 10 ms mean "
              f"{highest_mean['mean_guide_N']:.1f} N ending at {highest_mean['time_s']:.2f} s")
        # Show a horizontal line over the actual extent of each bin.
        t, loads = [], []
        for r in windows:
            t.extend([r["time_s"] - 0.01, r["time_s"]])
            loads.extend([r["peak_guide_N"]] * 2)
        plot.plot(t, loads, color=color, linestyle=style, linewidth=1.1)
        positive.extend(value for value in loads if value > 0)
    low = math.floor(math.log10(min(positive))) if positive else 0
    high = max(low + 1, math.ceil(math.log10(max(positive)))) if positive else 1
    plot.xlabel("Time (s)")
    plot.ylabel("Peak load (N)")
    plot.xlim(1.40, 1.70)
    plot.ylim(10**low, 10**high)
    plot.tex_xticks([1.4, 1.5, 1.6, 1.7])
    plot.tex_yticks([10**p for p in range(low, high + 1)])
    plot.tex_axes_at_lower_bounds()
    plot.tex_width(8)
    plot.tex_height(3.1)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(output_dir / "default-mesh-load.tex"))
    plot.show_tex()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--traces", nargs=2, type=Path, metavar=("COARSE", "FINE"),
                        help="read two fresh per-strand CSVs instead of the D15a reference")
    parser.add_argument("--output-dir", type=Path, default=HERE)
    args = parser.parse_args()
    if args.traces:
        coarse, fine = [frames(p.read_text(encoding="utf-8")) for p in args.traces]
    else:
        with zipfile.ZipFile(CAPTURE / "pre-remesh-traces.zip") as archive:
            coarse, fine = [frames(archive.read(f"default-{n}.csv").decode()) for n in (16, 32)]
        # The independent legacy viewer file also stores the actual simulated
        # vertices. This verifies which mesh the comparison is describing.
        replay = json.loads((CAPTURE / "default-fall-100fps.json").read_bytes())["result"]
        for frame, r in zip(coarse, replay, strict=True):
            small, large = chord_range(r)
            assert abs(min(s["min_chord_m"] for s in frame) - small) < 1e-12
            assert abs(max(s["max_chord_m"] for s in frame) - large) < 1e-12

    # JS includes the draw positions in its polyline. Its 1 kHz recording
    # contains exactly ten frames per 10 ms observation in this comparison.
    with zipfile.ZipFile(ROOT / "baselines/js-sls/default-fall.zip") as archive:
        js = json.loads(archive.read("default-fall-replay.json"))["result"][::10]
    assert len(js) == len(coarse)
    times = [f[0]["time_s"] for f in coarse]
    assert all(abs(f["time"] - t) < 1e-12 for f, t in zip(js, times))
    js_bounds = [chord_range(f) for f in js]

    plot = LatexPlot()
    plot.plot(times, [max(s["max_chord_m"] for s in f) for f in coarse], color="sectionblue", linewidth=1.1)
    plot.plot(times, [b for _, b in js_bounds], color="tumOrange", linestyle="--", linewidth=1.1)
    plot.xlabel("Time (s)")
    plot.ylabel("Longest chord (m)")
    plot.xlim(0, 4)
    plot.ylim(0, 3.4)
    plot.tex_xticks([0, 1, 2, 3, 4])
    plot.tex_yticks([0, 1, 2, 3])
    plot.tex_axes_at_lower_bounds()
    plot.tex_width(8)
    plot.tex_height(2.7)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(args.output_dir / "default-mesh.tex"))
    plot.show_tex()

    print(f"JS longest chord at 1.92 s: {js_bounds[192][1]:.6f} m, "
          f"largest over 401 frames: {max(b for _, b in js_bounds):.6f} m")
    for name, run in [("coarse", coarse), ("fine", fine)]:
        first, _, _, last = run[192]
        print(f"{name} at 1.92 s: shortest lower rest {1e3*first['min_rest_m']:.4f} mm, "
              f"lightest lower node {1e3*first['min_node_kg']:.5f} g; longest upper rest "
              f"{last['max_rest_m']:.5f} m, chord {last['max_chord_m']:.5f} m")
    for channel, strand in [("belayer_y_m", 0), ("climber_y_m", 0), ("guide_N", 0), ("guide_N", 2)]:
        deltas = [abs(c[strand][channel]-f[strand][channel]) for c, f in zip(coarse, fine)]
        i = max(range(len(deltas)), key=deltas.__getitem__)
        rms = math.sqrt(sum(d*d for d in deltas)/len(deltas))
        print(f"{channel}, strand {strand}: RMS difference {rms:.5f}, "
              f"largest {deltas[i]:.5f} at {times[i]:.2f} s")
    lower_draw_loads(coarse, fine, args.output_dir)


if __name__ == "__main__":
    main()
