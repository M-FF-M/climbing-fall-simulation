"""Vary the solver step and the initial mesh independently on the five-draw frictionless fall."""
import argparse
import csv
import gzip
import io
import json
import platform
from pathlib import Path

from check_default import archive_inputs, check_archive, fine_mesh
from compare_default import HERE, CHANNELS, features, native
from scenario import load, require

OUTPUT = HERE / "comparisons/frictionless-convergence"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rust-executable", type=Path)
    parser.add_argument("--output-dir", type=Path, default=OUTPUT)
    args = parser.parse_args()
    scene = load(HERE / "staggered-frictionless.v2.json")
    raw, frame, channels = archive_inputs(scene["id"])
    check_archive(scene, raw, frame, channels)
    fine = fine_mesh(scene, raw)
    runs, traces, timings = {}, {}, {}
    for data, count, divisors in ((scene, 70, (1, 2, 4)), (fine, 140, (2, 4))):
        require(len(data["rope"]["mesh"]["pieces"]) == count + 5, "unexpected guide subdivisions")
        for divisor in divisors:
            dt = scene["run"]["step_s"] / divisor
            name = f"{count}seg-{1e6*dt:g}us"
            rows, event = native(data, divisor, args.rust_executable, convergence=True)
            timings[name] = event.pop("integration_s")
            runs[name] = {"initial_material_segments": count, **features(rows, event, dt)}
            traces[name] = rows
            print(f"{name} completed in {timings[name]:.2f} integration seconds", flush=True)

    # E4 independently captured this nominal run with the draw diagnostics enabled.
    reference = HERE / "comparisons/staggered/frictionless.csv.gz"
    with gzip.open(reference, "rt", encoding="ascii", newline="") as src:
        for row, prior in zip(traces["70seg-10us"], csv.DictReader(src), strict=True):
            require(all(row[k] == float(prior["rust_" + k]) for k in CHANNELS), "E4 nominal trace changed")
    args.output_dir.mkdir(parents=True, exist_ok=True)
    stream = io.StringIO(newline="")
    writer = csv.writer(stream, lineterminator="\n")
    writer.writerow(["time_s", *(f"{name}_{k}" for name in traces for k in CHANNELS)])
    for group in zip(*traces.values(), strict=True):
        writer.writerow([group[0]["time_s"], *(r[k] for r in group for k in CHANNELS)])
    (args.output_dir / "channels.csv.gz").write_bytes(gzip.compress(stream.getvalue().encode("ascii"), mtime=0))
    for filename, values in (("summary", runs), ("timing", {"platform": platform.platform(),
                              "processor": platform.processor(), "integration_seconds": timings})):
        (args.output_dir / f"{filename}.json").write_text(json.dumps(values, indent=2, allow_nan=False)
                                                         + "\n", encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
