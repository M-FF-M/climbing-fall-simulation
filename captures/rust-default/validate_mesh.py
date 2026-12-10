"""Reproduce the adaptive-mesh benchmark data used by the physics handbook."""
import argparse
import csv
from pathlib import Path
import re
import subprocess
import sys
import zipfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SUBSTEPS = (1, 2, 4, 8, 16, 32, 64)  # subdivisions of the archived 10 microseconds
EDIT_STEPS = (1, 8, 16)
REVERSALS = (16_000, 32_000)  # steps per 1.6 s
ARCHIVE = HERE / "remesh-validation.zip"


def default_runs(work, grids, edits):
    option = "--mesh-edits" if edits else "--forced-mesh-trace"
    prefix = "edits" if edits else "default"
    clocks = []
    for n in EDIT_STEPS if edits else grids:
        dest = work / f"{prefix}-{n}.csv"
        p = subprocess.run([sys.executable, "-B", str(HERE / "generate.py"), "--substeps",
                            str(n), option, str(dest)], stderr=subprocess.PIPE, text=True)
        if p.returncode:
            sys.stderr.write(p.stderr)
            p.check_returncode()
        if not edits:
            clocks.append(clock_row(n, p.stderr))
    if clocks:
        write_clocks(work,clocks)


def clock_row(n, log):
    match = re.search(r"(\d+) nominal steps, (\d+) additional kicks, maximum (\d+) kicks per call", log)
    if not match:
        raise ValueError(f"Missing accepted-interval counts for subdivision {n}")
    return [n, *map(int, match.groups()), log.count("ForcedMerge {")]


def write_clocks(work, rows):
    with (work / "clocks.csv").open("w", newline="", encoding="utf-8") as stream:
        writer = csv.writer(stream, lineterminator="\n")
        writer.writerow(["substeps", "nominal_steps", "extra_kicks", "max_kicks", "forced_edits"])
        writer.writerows(rows)


def guide_sides(work):
    subprocess.run([sys.executable, "-B", str(HERE / "generate.py"), "--substeps", "16",
                    "--guide-sides", str(work / "guide-sides.csv")], check=True)


def reversals(work):
    for n in REVERSALS:
        with (work / f"reversal-{n}.csv").open("wb") as stream:
            subprocess.run(["cargo", "run", "--quiet", "--release", "--offline", "--locked",
                            "-p", "fall-core", "--example", "ordinary_merges", "--",
                            str(n), "adaptive"], cwd=ROOT, stdout=stream, check=True)


def tabletop(work):
    import numpy as np
    sys.path.insert(0, str(ROOT / "docs/physics/plots"))
    from tabletop import archive, metrics, read_native, record

    run, js, points = archive("tabletop")
    runs = []
    for mode, factor in [("elastic", 1), ("elastic-adaptive", 1), ("elastic-adaptive", 2)]:
        probe = work / "bend-cut.csv" if (mode, factor) == ("elastic-adaptive", 1) else None
        path = record("tabletop", run, mode, step_s=run["dt_s"] / factor,
                      output=work / f"raw-{mode}-{factor}.csv", bend_probe=probe)
        p, f, _ = read_native(path, js, points)
        runs.append((p, f, metrics(p, f)))
    (control, force, _), (coarse, f, m), (fine, ff, mf) = runs
    # Compare every original material node, not only the two driven jaws.
    control_dx = np.linalg.norm(coarse-control, axis=2).max(axis=1)
    refinement_dx = np.linalg.norm(coarse-fine, axis=2).max(axis=1)
    with (work / "tabletop.csv").open("w", newline="", encoding="utf-8") as stream:
        out = csv.writer(stream, lineterminator="\n")
        out.writerow(["time_s", "control_dx_m", "control_dF_N", "refinement_dx_m", "refinement_dF_N",
                      "contour_m", "max_z_m", "max_turn_deg", "fine_max_turn_deg"])
        for i, t in enumerate(js["time_s"]):
            out.writerow([t, control_dx[i], abs(f[i]-force[i]),
                          refinement_dx[i], abs(f[i]-ff[i]), m["contour_m"][i],
                          m["max_z_m"][i], m["max_turn_deg"][i], mf["max_turn_deg"][i]])
    with (work / "tabletop-shapes.csv").open("w", newline="", encoding="utf-8") as stream:
        out = csv.writer(stream, lineterminator="\n")
        out.writerow(["time_s", "node", "x_m", "z_m", "fine_x_m", "fine_z_m"])
        for t in (0, 1.2, 2.4, 3.0):
            i = round(t * run["captureHz"])
            for j, (a, b) in enumerate(zip(coarse[i], fine[i], strict=True)):
                out.writerow([t, j, a[0], a[2], b[0], b[2]])


def pack(work, grids):
    # Store only the common sample grids and edit diagnostics. The full raw
    # tabletop polylines can always be regenerated from the resolved inputs.
    members = [*(f"default-{n}.csv" for n in grids), *(f"edits-{n}.csv" for n in EDIT_STEPS),
               *(f"reversal-{n}.csv" for n in REVERSALS), "tabletop.csv", "tabletop-shapes.csv",
               "bend-cut.csv", "clocks.csv", "guide-sides.csv"]
    # Validate presence before replacing a previous archive.
    entries = [(name, (work / name).read_bytes().replace(b"\r\n", b"\n")) for name in members]
    with zipfile.ZipFile(ARCHIVE.with_suffix(".tmp"), "w") as archive:
        for name, data in entries:
            entry = zipfile.ZipInfo(name, date_time=(2026, 1, 1, 0, 0, 0))
            archive.writestr(entry, data, compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)
    ARCHIVE.with_suffix(".tmp").replace(ARCHIVE)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--case", choices=["all", "default", "edits", "sides", "reversal", "tabletop", "pack"],
                        default="all")
    parser.add_argument("--work-dir", type=Path, default=ROOT / "target/remesh-validation")
    parser.add_argument("--finest-substeps", choices=(32, 64), type=int, default=64,
                        help="include the 0.15625 µs cross-check at 64 subdivisions")
    args = parser.parse_args()
    work = args.work_dir.resolve()
    work.mkdir(parents=True, exist_ok=True)
    grids = [n for n in SUBSTEPS if n <= args.finest_substeps]
    for name, action in [("default", lambda: default_runs(work, grids, False)),
                         ("edits", lambda: default_runs(work, grids, True)), ("sides", lambda: guide_sides(work)),
                         ("reversal", lambda: reversals(work)),
                         ("tabletop", lambda: tabletop(work)), ("pack", lambda: pack(work, grids))]:
        if args.case in ("all", name):
            action()
