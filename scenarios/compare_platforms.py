"""Reproduce the E7 fitted fall in native and Wasm release builds of the same Rust harness."""
import argparse
import csv
import ctypes
import gzip
import hashlib
import io
import json
import math
import platform
import statistics
import struct
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from compare_default import HERE, ROOT
from compare_materials import OUTPUT as E7, matched_release
from scenario import native_input, require

OUTPUT = HERE / "comparisons/native-wasm"
DRAWS = range(1, 6)
FIELDS = ("time_s", *(f"{name}_{a}_m" for name in ("climber", "belayer") for a in "xyz"),
          "climber_rope_force_N", *(f"draw{i}_{k}" for i in DRAWS for k in ("x_m", "y_m", "z_m", "eye_N", "bolt_mean_N")))
EVENTS = (("firstImpact", "force_N"), ("firstBottom", "height_m"), ("firstRebound", "height_m"))


def builds():
    command = ["cargo", "build", "--release", "--locked", "--offline", "-p", "fall-core", "--example", "platform_fall"]
    target = "wasm32-unknown-unknown"
    subprocess.run(command, cwd=ROOT, check=True)
    subprocess.run([*command, "--target", target], cwd=ROOT, check=True)
    metadata = subprocess.check_output(["cargo", "metadata", "--locked", "--offline", "--no-deps", "--format-version", "1"],
                                       cwd=ROOT)
    base = Path(json.loads(metadata)["target_directory"])
    lib = {"Windows": "platform_fall.dll", "Darwin": "libplatform_fall.dylib", "Linux": "libplatform_fall.so"}
    return base / "release/examples" / lib[platform.system()], base / target / "release/examples/platform_fall.wasm"


def native_run(library, input_bytes, capture_path, repetitions):
    module = ctypes.CDLL(str(library))
    module.bench_input.argtypes = [ctypes.c_size_t]
    module.bench_input.restype = ctypes.c_void_p
    module.bench_reset.restype = None
    module.bench_capture.restype = ctypes.c_size_t
    module.bench_output.restype = ctypes.c_void_p
    module.bench_integrate.restype = ctypes.c_double
    ctypes.memmove(module.bench_input(len(input_bytes)), input_bytes, len(input_bytes))
    module.bench_reset()
    start = time.perf_counter()
    length = module.bench_capture()
    integration_and_sampling_s = time.perf_counter() - start
    address = module.bench_output()
    start = time.perf_counter()
    data = ctypes.string_at(address, length * 8)
    output_copy_s = time.perf_counter() - start
    capture_path.write_bytes(data)
    print("Native capture complete", flush=True)
    timings, heights = [], []
    for i in range(repetitions):
        module.bench_reset()
        start = time.perf_counter()
        height = module.bench_integrate()
        timings.append(time.perf_counter() - start)
        heights.append(height)
        print(f"Native integration {i + 1}: {timings[-1]:.2f} s", flush=True)
    return {"integration_s": timings, "integration_and_sampling_s": integration_and_sampling_s,
            "output_copy_s": output_copy_s, "output_bytes": len(data), "final_climber_y_m": heights}


def unpack(path, scene):
    frames = round(scene["run"]["duration_s"] / scene["run"]["capture_interval_s"]) + 1
    raw = path.read_bytes()
    size = 8 * len(FIELDS) * frames
    require(len(raw) == size + 8 * 2 * len(EVENTS), "incomplete capture")
    rows = list(struct.iter_unpack(f"<{len(FIELDS)}d", memoryview(raw)[:size]))
    for i, row in enumerate(rows):
        require(all(map(math.isfinite, row)) and abs(row[0] - i * scene["run"]["capture_interval_s"]) < 1e-12,
                f"invalid frame {i}")
    events = {name: {"time_s": t, field: value} for (name, field), (t, value) in
              zip(EVENTS, struct.iter_unpack("<dd", raw[size:]), strict=True)}
    for event in events.values():
        require(all(map(math.isfinite, event.values())), "invalid event")
    return rows, events


def analyze(work, output, scene, input_bytes, timings):
    output.mkdir(parents=True, exist_ok=True)
    native, wasm = (unpack(work / f"{name}.bin", scene) for name in ("native", "wasm"))
    a, ea = native
    b, eb = wasm
    for name, rows in (("native", a), ("wasm", b)):
        require(all(y == rows[-1][FIELDS.index("climber_y_m")] for y in timings[name]["final_climber_y_m"]),
                f"{name}: timed run diverged from observed run")
    # The independent E7 recorder has the two heights and all eleven force
    # channels. Match their definitions and time grid before comparing targets.
    reference_fields = [k for k in FIELDS if k.endswith("_N") or k in ("climber_y_m", "belayer_y_m")]
    with gzip.open(E7 / "channels.csv.gz", "rt", encoding="ascii", newline="") as src:
        for row, ref in zip(a, csv.DictReader(src), strict=True):
            require(row[0] == float(ref["time_s"]) and all(abs(row[FIELDS.index(k)] - float(ref["power_" + k]))
                    < 1e-8 for k in reference_fields), "native capture disagrees with E7")
    original = json.loads((E7 / "summary.json").read_text())["laws"]["power"]
    require(all(ea[k] == original[k] for k, _ in EVENTS), "native events disagree with E7")
    stats = {}
    for j, field in enumerate(FIELDS[1:], 1):
        errors = [y[j] - x[j] for x, y in zip(a, b, strict=True)]
        peak = max(range(len(errors)), key=lambda i: abs(errors[i]))
        stats[field] = {"rms": math.sqrt(statistics.fmean(v * v for v in errors)),
                        "max_abs": abs(errors[peak]), "time_s": a[peak][0]}
    distances = {}
    for body in ("climber", "belayer", *(f"draw{i}" for i in DRAWS)):
        j = FIELDS.index(body + "_x_m")
        gaps = [math.dist(x[j:j+3], y[j:j+3]) for x, y in zip(a, b, strict=True)]
        peak = max(range(len(gaps)), key=gaps.__getitem__)
        distances[body] = {"max_m": gaps[peak], "time_s": a[peak][0],
                           "rms_m": math.sqrt(statistics.fmean(d * d for d in gaps))}
    orders = {name: sorted(e, key=lambda k: e[k]["time_s"]) for name, e in (("native", ea), ("wasm", eb))}
    result = {"scenario": "E7 fitted power law", "input_sha256": hashlib.sha256(input_bytes).hexdigest(),
              "run": scene["run"], "frames": len(a), "events": {"native": ea, "wasm": eb},
              "event_order": orders, "position_separation": distances, "wasm_minus_native": stats}
    # Preserve the paired doubles in round-trip decimal form with a fixed gzip timestamp.
    data = io.StringIO(newline="")
    writer = csv.writer(data, lineterminator="\n")
    writer.writerow(["time_s", *(f"{p}_{k}" for p in ("native", "wasm") for k in FIELDS[1:])])
    for x, y in zip(a, b, strict=True):
        require(x[0] == y[0], "capture clocks differ")
        writer.writerow([x[0], *x[1:], *y[1:]])
    (output / "channels.csv.gz").write_bytes(gzip.compress(data.getvalue().encode("ascii"), mtime=0))
    for file, values in (("summary", result), ("timing", timings)):
        (output / f"{file}.json").write_text(json.dumps(values, indent=2, allow_nan=False) + "\n",
                                             encoding="utf-8", newline="\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output-dir", type=Path, default=OUTPUT)
    parser.add_argument("--repetitions", type=int, default=3, help="timed integrations per target, after capture")
    parser.add_argument("--native-first", action="store_true", help="reverse the order of the two target blocks")
    args = parser.parse_args()
    require(args.repetitions > 0 and sys.byteorder == "little", "expected positive repetitions and little-endian host")
    library, wasm = builds()
    scene, fit = matched_release()
    input_bytes = native_input(scene, axial_fit=fit).encode("utf-8")
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        (work / "release.txt").write_bytes(input_bytes)
        # Run targets sequentially so one integration cannot compete with the other.
        order = ["native", "wasm"] if args.native_first else ["wasm", "native"]
        timings = {"order": order, "platform": platform.platform(), "processor": platform.processor(),
                   "rustc": subprocess.check_output(["rustc", "-Vv"], text=True).strip()}
        for name in order:
            if name == "native":
                timings[name] = native_run(library, input_bytes, work / "native.bin", args.repetitions)
            else:
                subprocess.run(["node", "--preserve-symlinks", "--preserve-symlinks-main",
                                str(HERE / "platform-fall.mjs"), str(wasm), str(work / "release.txt"),
                                str(work / "wasm.bin"), str(work / "wasm.json"), str(args.repetitions)], check=True)
                timings[name] = json.loads((work / "wasm.json").read_text())
        analyze(work, args.output_dir, scene, input_bytes, timings)


if __name__ == "__main__":
    main()
