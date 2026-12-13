"""Reproduce the free-end traverse, with independent mesh and time refinements."""
import argparse
import csv
import gzip
import io
import json
import math
from pathlib import Path
import subprocess
import zipfile

from check_default import archive_inputs, check_archive, fine_mesh
from compare_default import HERE, ROOT
from scenario import load, native_input, require

OUTPUT = HERE / "comparisons/free-ends"
FRAMES = (0, 250, 500, 1500, 3000, 5000, 7000, 9000, 12000)
# Nominal material cells, integration interval in seconds, rigidity in N m².
CASES = {"hinge": (56, 1e-5, 0), "bend": (56, 1e-5, 0.0004),
         "half-step": (56, 5e-6, 0.0004), "fine": (112, 1e-5, 0.0004)}
FIELDS = ("tip_x_m", "tip_y_m", "tip_z_m", "belayer_y_m", "threaded", "belayer_strand_N", "belayer_body_50ms_N")


def javascript(scene, archive):
    rows, shapes = [], {}
    with zipfile.ZipFile(ROOT / scene["source"]["archive"]) as src:
        with src.open("free-ends-channels.csv") as data, src.open("free-ends-replay.json") as replay:
            replay.readline()  # configuration header, then one frame per line
            for i, channel in enumerate(csv.DictReader(io.TextIOWrapper(data, encoding="utf-8"))):
                frame, _ = json.JSONDecoder().raw_decode(replay.readline().decode())
                bodies = {b["name"]: b for b in frame["bodies"]}
                tip = bodies["climber"]["visibleState"]["position"]
                belayer = bodies["belayer"]
                t = float(channel["time_s"])
                require(abs(t - i * .001) < 1e-12 and frame["time"] == t, "JS clock mismatch")
                require(tip[1] == float(channel["climber_y_m"]) and
                        belayer["visibleState"]["position"][1] == float(channel["belayer_y_m"]), "JS end mismatch")
                threaded = sum(bool(channel[f"draw{j}_material_m"]) for j in range(1, 5))
                require(belayer["forces"]["averageWindow"] == .05, "wrong JS force window")
                rows.append([*tip, float(channel["belayer_y_m"]), threaded,
                             float(channel["belayer_span_N"]), belayer["forces"]["average"]])
                if i in FRAMES:
                    shapes[i] = bodies["rope"]["visibleState"]["segmentPositions"]
    require(len(rows) == archive["frameCount"] == 12001, "incomplete JS capture")
    ground = archive["ground"]
    summary = {"exits_s": {str(e["exitedDraw"]): e["time_s"] for e in archive["events"]},
               "tip_landing_s": ground["freeTipFirstContact_s"],
               "belayer_range_m": [ground["belayerMinHeight_m"], ground["belayerMaxHeight_m"]]}
    return rows, shapes, summary


def read_native(output):
    rows, shapes, exits = [], {}, {}
    summary = {"exits_s": exits, "tip_landing_s": None}
    # Each bin integrates the applied-force magnitude over 1 ms. As in JS,
    # extend the initial force backward until the 50 ms window is full.
    bins = []
    for line in output.splitlines():
        kind, *v = line.split()
        if kind == "frame":
            t, x, y, z, h, threaded, strand, bin_mean = map(float, v)
            i = len(rows)
            require(abs(t - i * .001) < 1e-12 and all(map(math.isfinite, (x, y, z, h, strand, bin_mean))),
                    "invalid Rust frame")
            bins.append(bin_mean)
            previous = bins[max(1, i - 49):]
            avg = (math.fsum(previous) + (50 - len(previous)) * bins[0]) / 50 if i else 0
            rows.append([x, y, z, h, int(threaded), strand, avg])
        elif kind == "shape":
            i = round(float(v[0]) * 1000)
            xyz = list(map(float, v[1:]))
            require(i in FRAMES and len(xyz) >= 6 and len(xyz) % 3 == 0, "invalid centreline")
            shapes[i] = [xyz[k:k + 3] for k in range(0, len(xyz), 3)]
            require(shapes[i][-1] == rows[i][:3], "centreline lost its free tip")
        elif kind == "exit":
            t, draw = v
            require(draw == f"draw-{4-len(exits)}", "unexpected exit order")
            exits[draw[-1]] = float(t)
        elif kind == "land":
            require(summary["tip_landing_s"] is None, "duplicate first landing")
            summary["tip_landing_s"] = float(v[0])
        elif kind == "stop":
            raise ValueError(f"Rust rejected the step ending at {v[0]} s: {' '.join(v[1:])}")
        elif kind == "belayer":
            summary["belayer_range_m"] = list(map(float, v))
        else:
            raise ValueError(f"unexpected native record {kind}")
    require(len(rows) == 12001 and set(shapes) == set(FRAMES) and "belayer_range_m" in summary,
            "truncated native output")
    require(len(exits) == 4 and summary["tip_landing_s"] is not None, "unfinished traverse")
    times = [*exits.values(), summary["tip_landing_s"]]
    require(times == sorted(times) and 0 < times[0] < times[-1] <= 12, "invalid event times")
    for i, r in enumerate(rows):
        require(r[4] == 4 - sum(t <= i * .001 + 1e-13 for t in exits.values()), "event and route disagree")
    summary["last_frame_s"] = (len(rows) - 1) * .001
    return rows, shapes, summary


def write_comparison(directory, traces, shapes, summary):
    directory.mkdir(exist_ok=True, parents=True)
    stream = io.StringIO(newline="")
    writer = csv.writer(stream, lineterminator="\n")
    writer.writerow(["time_s", *(f"{case}_{k}" for case in traces for k in FIELDS)])
    for i in range(len(traces["js"])):
        writer.writerow([i / 1000, *(v for rows in traces.values() for v in rows[i])])
    (directory / "channels.csv.gz").write_bytes(gzip.compress(stream.getvalue().encode("ascii"), mtime=0))
    for name, result in (("summary", summary), ("centrelines", shapes)):
        formatted = json.dumps(result, indent=2 if name == "summary" else None, allow_nan=False)
        (directory / f"{name}.json").write_text(formatted + "\n", encoding="utf-8", newline="\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rust-executable", type=Path, help="prebuilt free_traverse example")
    parser.add_argument("--output-dir", type=Path, default=OUTPUT)
    args = parser.parse_args()
    scene = load(HERE / "free-ends.v3.json")
    raw, frame, channels = archive_inputs(scene["id"])
    check_archive(scene, raw, frame, channels)
    fine = fine_mesh(scene, raw)
    traces, shapes, summary = {}, {}, {}
    traces["js"], shapes["js"], summary["js"] = javascript(scene, json.loads(raw))
    for label, (count, dt, rigidity) in CASES.items():
        data = fine if count == 112 else scene
        data["run"]["step_s"] = dt
        data["rope"]["material"]["flexural_rigidity_N_m2"] = rigidity
        data["rope"]["guide_contact_length_m"] = 0.02 if rigidity else None
        cmd = ([args.rust_executable] if args.rust_executable else
               ["cargo", "run", "--release", "--offline", "--locked", "--quiet", "-p", "fall-core",
                "--example", "free_traverse", "--"])
        proc = subprocess.run([*cmd, *map(str, FRAMES)], cwd=ROOT, input=native_input(data),
                              stdout=subprocess.PIPE, text=True, check=True)
        traces[label], shapes[label], result = read_native(proc.stdout)
        require(count == 112 or shapes[label][0] == shapes["js"][0], "initial geometry mismatch")
        summary[label] = {"initial_material_segments": count, "step_s": dt, "rigidity_N_m2": rigidity,
                          "guide_contact_length_m": data["rope"]["guide_contact_length_m"], **result}

    write_comparison(args.output_dir, traces, shapes, summary)


if __name__ == "__main__":
    main()
