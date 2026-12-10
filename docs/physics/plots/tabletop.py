"""Reproduce the two archived tabletop pushes with and without Rust bending."""
import csv
import gzip
import io
import json
from pathlib import Path
import subprocess
import zipfile

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np

from latexplot import LatexPlot

ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "docs/physics/tabletop"
CASES = {"tabletop": "Initial bow", "tabletop-random": "Random offsets"}
MODES = ("js", "hinged", "elastic")
COLORS = {"js": "#236778", "elastic": "#b34c24"}
LABELS = {"js": "JavaScript · free hinges", "elastic": "Rust · elastic bending"}


def archive(case):
    with zipfile.ZipFile(ROOT / f"baselines/js-sls/{case}.zip") as z:
        run = json.loads(z.read(f"{case}-run.json"))
        frames = json.loads(z.read(f"{case}-replay.json"))["result"]
        rows = np.genfromtxt(io.BytesIO(z.read(f"{case}-channels.csv")), delimiter=",", names=True)
    points = np.array([next(b for b in f["bodies"] if b["type"] == "rope")
                       ["visibleState"]["segmentPositions"] for f in frames])
    np.testing.assert_allclose([f["time"] for f in frames], rows["time_s"], rtol=0, atol=1e-14)
    np.testing.assert_array_equal(points[0], [b["position"] for b in run["initialRopeBodies"]])
    return run, rows, points


def record(case, run, mode, *, step_s=None, mesh=None, output=None, bend_probe=None):
    fixture = run["tabletop"]
    rope = run["resolvedInput"]["ropeSettings"]
    settings = [run["dt_s"] if step_s is None else step_s, run["captureHz"], fixture["duration_s"], fixture["driveTime_s"],
                fixture["travel_m"], run["restLength_m"], fixture["floor_y_m"],
                rope["elasticityConstant"], rope["stretchDamping"], rope["bendDamping"]]
    nodes = run["initialRopeBodies"]
    springs = run["initialSprings"]
    # The JS archive stores the actual floating-point length of each nominal
    # 25 mm piece. Check this and its relaxed Maxwell state before using Rust's uniform mesh.
    rest = np.array([s["restLength_m"] for s in springs])
    lengths = np.linalg.norm(np.diff([b["position"] for b in nodes], axis=0), axis=1)
    np.testing.assert_allclose(rest, run["restLength_m"] / len(springs), atol=2e-16, rtol=0)
    np.testing.assert_allclose(lengths - rest, [s["viscousExtension_m"] for s in springs],
                               atol=2e-16, rtol=0)
    if mesh is not None:
        nodes = mesh
    np.testing.assert_allclose(sum(b["mass_kg"] for b in nodes),
                               run["restLength_m"] * rope["weightPerMeter"], atol=1e-15, rtol=0)
    data = [settings] + [[*b["position"], *b["velocity"], b["mass_kg"]] for b in nodes]
    payload = "\n".join(" ".join(map(str, row)) for row in data)
    raw = output if output is not None else ROOT / "target/tabletop" / f"{case}-{mode}.csv"
    raw.parent.mkdir(parents=True, exist_ok=True)
    with raw.open("wb") as stream:
        subprocess.run(["cargo", "run", "--quiet", "--release", "--offline", "--locked",
                        "-p", "fall-core", "--example", "tabletop", "--", mode,
                        *([str(bend_probe)] if bend_probe is not None else [])],
                       cwd=ROOT, input=payload.encode(), stdout=stream, check=True)
    return raw


def read_native(path, js, reference_points, initial_points=None):
    data = np.loadtxt(path, delimiter=",", skiprows=1)
    assert np.isfinite(data).all()
    np.testing.assert_allclose(data[:, 0], js["time_s"], atol=1e-12, rtol=0)
    points = data[:, 3:].reshape((len(js), -1, 3))
    np.testing.assert_array_equal(points[0], reference_points[0] if initial_points is None else initial_points)
    np.testing.assert_allclose(points[:, [0, -1]], reference_points[:, [0, -1]], atol=2e-15, rtol=0)
    np.testing.assert_array_equal(points[:, :, 1], 0)
    return points, data[:, 2], data[0, 1]


def metrics(points, force):
    """3D contour and largest turn between successive oriented pieces, at each instant."""
    edges = np.diff(points, axis=1)
    lengths = np.linalg.norm(edges, axis=2)
    assert (lengths > 0).all()
    before, after = edges[:, :-1], edges[:, 1:]
    angles = np.arctan2(np.linalg.norm(np.cross(before, after), axis=2), (before * after).sum(axis=2))
    return dict(contour_m=lengths.sum(axis=1), min_z_m=points[:, :, 2].min(axis=1),
                max_z_m=points[:, :, 2].max(axis=1), max_turn_deg=np.rad2deg(angles.max(axis=1)),
                jaw_Fx_N=force)


def panels(ax):
    ax.spines[["top", "right"]].set_visible(False)
    ax.grid(color="#dde4e5", linewidth=0.6)
    ax.set_axisbelow(True)


def draw_shapes(data):
    fig, axes = plt.subplots(5, 2, figsize=(11, 10.3), sharex=True, sharey=True)
    fig.subplots_adjust(left=.085, right=.985, bottom=.065, top=.91, wspace=.14, hspace=.17)
    for col, (case, title) in enumerate(CASES.items()):
        info = data[case]
        for row, index in enumerate(info["indices"]):
            ax = axes[row, col]
            for mode in COLORS:
                # Straight edges connect the actual solver nodes. Offset-free
                # dashes keep both curves visible where they coincide at t=0.
                p = info["points"][mode][index] * 100
                ax.plot(p[:, 0], p[:, 2], color=COLORS[mode], label=LABELS[mode],
                        lw=2.2 if mode == "js" else 1.4, ls="-" if mode == "js" else "--",
                        marker=".", ms=2.8)
            ax.scatter(p[[0, -1], 0], p[[0, -1], 2], c="#182d37", s=13, zorder=5)
            t = info["time"][index]
            travel = round(100 * info["travel"][index])
            ax.text(.98, .87, f"{travel} cm push  ·  {t:.2f} s",
                    transform=ax.transAxes, ha="right", fontsize=9)
            # A common centimetre scale on both axes makes turns and height comparable.
            ax.set(xlim=(-4, 83), ylim=(-4, 26), aspect="equal",
                   xticks=[0, 20, 40, 60, 80], yticks=[0, 10, 20])
            panels(ax)
            if row == 0:
                ax.set_title(title, fontsize=13, pad=5)
            if col == 0:
                ax.set_ylabel("z (cm)")
            if row == 4:
                ax.set_xlabel("Along the push axis, x (cm)")
    fig.legend(*axes[0, 0].get_legend_handles_labels(), loc="upper center", ncol=2, frameon=False)
    fig.savefig(OUT / "centrelines.png", dpi=170, bbox_inches="tight", pad_inches=.08)
    plt.close(fig)


def draw_forces(data):
    fig, axes = plt.subplots(2, 2, figsize=(10, 5), sharey="row", layout="constrained")
    for col, (case, title) in enumerate(CASES.items()):
        time = data[case]["time"]
        end = data[case]["indices"][-1]
        for mode, color in COLORS.items():
            force = data[case]["metrics"][mode]["jaw_Fx_N"]
            style = dict(color=color, label=LABELS[mode], linewidth=1.0,
                         linestyle="-" if mode == "js" else "--")
            axes[0, col].plot(time, force, **style)
            axes[1, col].plot(time[end:], 1000 * force[end:], **style)
        axes[0, col].axvspan(time[end], time[-1], color="#727272", alpha=0.09)
        axes[0, col].set(xlim=(0, 3), xlabel="Time (s)", title=title)
        axes[1, col].set(xlim=(time[end], time[-1]), xlabel="Time during hold (s)")
        for ax in axes[:, col]:
            panels(ax)
            ax.axhline(0, color="#62696a", lw=.6)
    axes[0, 0].set_ylabel("Force on jaw (N)")
    axes[1, 0].set_ylabel("Force on jaw (mN)")
    axes[0, 1].legend(frameon=False, loc="upper right", fontsize=9)
    fig.savefig(OUT / "jaw-force.png", dpi=170)
    plt.close(fig)


def draw_turns(data):
    # Export an additional vector figure for the handbook. The common plot
    # scale covers a straight joint (0°) through a full reversal (180°).
    plot = LatexPlot()
    for case, info in data.items():
        for mode, color in [("js", "sectionblue"), ("elastic", "tumOrange")]:
            plot.plot(info["time"], info["metrics"][mode]["max_turn_deg"], color=color,
                      linewidth=.9, linestyle="--" if case == "tabletop-random" else "-")
    plot.xlabel("Time (s)")
    plot.ylabel(r"Largest turn ($^\circ$)")
    plot.tex_axes_at_lower_bounds()
    plot.xlim(0, 3)
    plot.ylim(0, 180)
    plot.tex_xticks([0, .6, 1.2, 1.8, 2.4, 3])
    plot.tex_yticks([0, 45, 90, 135, 180])
    plot.tex_width(11)
    plot.tex_height(3.2)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(OUT / "turns.tex"))
    plot.show_tex()


def write_metrics(data):
    # Fix the gzip timestamp so regenerating identical numbers gives identical files.
    with (OUT / "histories.csv.gz").open("wb") as raw, gzip.GzipFile(
            fileobj=raw, mode="wb", mtime=0) as compressed, io.TextIOWrapper(
            compressed, encoding="utf-8", newline="") as stream, (OUT / "checkpoints.csv").open(
            "w", encoding="utf-8", newline="") as short:
        history, checkpoints = (csv.writer(f, lineterminator="\n") for f in (stream, short))
        header = ["case", "model", "time_s", "travel_m", "span_m", "contour_m",
                  "min_z_m", "max_z_m", "max_turn_deg", "jaw_Fx_N"]
        for writer in (history, checkpoints):
            writer.writerow(header)
        for case, info in data.items():
            selected = {*info["indices"], len(info["time"]) - 1}
            for mode, values in info["metrics"].items():
                columns = [info["time"], info["travel"], info["span"], *(values[k] for k in header[5:])]
                for i, sample in enumerate(zip(*columns)):
                    row = [case, mode, *(f"{value:.12g}" for value in sample)]
                    history.writerow(row)
                    if i in selected:
                        checkpoints.writerow(row)


def main():
    OUT.mkdir(exist_ok=True)
    data = {}
    for case in CASES:
        run, js, ref = archive(case)
        info = {"time": js["time_s"], "span": js["span_m"], "travel": js["travel_m"],
                "indices": [round(t * run["captureHz"]) for t in run["tabletop"]["imageTimes_s"]],
                "points": {"js": ref}, "metrics": {"js": metrics(ref, js["moving_end_rope_Fx_N"])}}
        data[case] = info
        assert len(ref) == run["frameCount"] == 3001
        for key in ["contour_m", "min_z_m", "max_z_m"]:
            np.testing.assert_allclose(info["metrics"]["js"][key], js[key], atol=2e-15, rtol=0)
        for mode in MODES[1:]:
            points, force, rigidity = read_native(record(case, run, mode), js, ref)
            info["points"][mode] = points
            info["metrics"][mode] = metrics(points, force)
            if mode == "hinged":
                # Independent JS control. Compare every node, every 1 ms frame and the signed force.
                error = np.linalg.norm(points - ref, axis=2).max()
                force_error = np.max(np.abs(force - js["moving_end_rope_Fx_N"]))
                assert rigidity == 0 and error < 1e-6 and force_error < 1e-4
                print(f"{case}: free-hinge max node error {error:.4g} m; force error {force_error:.4g} N")
            else:
                assert rigidity > 0
        hold = slice(info["indices"][-1], None)
        time = info["time"][hold]
        for mode, values in info["metrics"].items():
            force = values["jaw_Fx_N"][hold]
            mean_mn = 1000 * np.sum((force[1:] + force[:-1]) * np.diff(time) / 2) / (time[-1] - time[0])
            print(f"{case} {mode}: hold-mean signed jaw force {mean_mn:.4f} mN")
    write_metrics(data)
    draw_shapes(data)
    draw_forces(data)
    draw_turns(data)


if __name__ == "__main__":
    main()
