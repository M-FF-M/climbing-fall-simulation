"""Reproduce the two-engine default-fall comparison and Rust step-size check."""
import argparse
import csv
import gzip
import hashlib
import io
import json
import math
from pathlib import Path
import subprocess
import zipfile

from scenario import load, native_input, require

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
OUTPUT = HERE / "comparisons/default-fall"
HEIGHTS = ("climber_y_m", "belayer_y_m")
FORCES = ("climber_span_N", "belayer_span_N", "climber_rope_force_N")
CHANNELS = (*HEIGHTS, *FORCES)
TURNS = ("firstBottom", "firstRebound")


def samples(lines, run, channels=CHANNELS):
    """Keep the original values and reject dropped, reordered or invalid frames."""
    dt = run["capture_interval_s"]
    rows = []
    for i, row in enumerate(csv.DictReader(lines)):
        values = {k: float(row[k]) for k in ("time_s", *channels)}
        require(all(map(math.isfinite, values.values())), f"nonfinite sample {i}")
        require(abs(values["time_s"] - i * dt) < 1e-12, f"misaligned sample {i}")
        rows.append(values)
    require(len(rows) == 1 + round(run["duration_s"] / dt), "incomplete capture")
    return rows


def archive_samples(scene, channels=CHANNELS):
    source = scene["source"]
    with zipfile.ZipFile(ROOT / source["archive"]) as archive:
        raw = archive.read(source["member"])
        require(hashlib.sha256(raw).hexdigest() == source["member_sha256"], "wrong JS run")
        run = json.loads(raw)
        with archive.open(f"{scene['id']}-channels.csv") as f:
            rows = samples(io.TextIOWrapper(f, encoding="utf-8"), scene["run"], channels)
    return rows, run


def archived(scene, channels=CHANNELS):
    rows, run = archive_samples(scene, channels)
    return rows, {k: run[k] for k in TURNS}


def native(scene, divisor, exe, channels=CHANNELS, *, with_draws=False, first_impact=False, convergence=False,
           axial_fit=None):
    # Refine only the integration interval. The release geometry, friction,
    # output clock and event definitions stay those of the comparison run.
    run = dict(scene["run"], step_s=scene["run"]["step_s"] / divisor)
    command = [exe] if exe else ["cargo", "run", "--release", "--offline", "--locked",
                                 "--quiet", "-p", "fall-core", "--example", "scenario_fall"]
    flags = (["--draws"] if with_draws else []) + (["--first-impact"] if first_impact else [])
    if convergence:
        flags.append("--convergence")
    if flags:
        command.extend(flags if exe else ["--", *flags])
    raw = subprocess.run(command, cwd=ROOT, input=native_input(dict(scene, run=run), axial_fit=axial_fit),
                         stdout=subprocess.PIPE, text=True, check=True).stdout.splitlines()
    turns = {}
    for line in raw:
        if line.startswith("#"):
            if convergence and line.startswith("#convergence,"):
                seconds, plane, sling = map(float, line.split(",")[1:])
                turns["integration_s"] = seconds
                turns["max_plane_penetration_m"] = plane
                turns["max_sling_excess_m"] = sling
                continue
            event, time, value = line[1:].split(",")
            impact = (first_impact or convergence) and event == "firstImpact"
            require((event in TURNS or impact) and event not in turns, f"unexpected event {event}")
            turns[event] = {"time_s": float(time), "force_N" if impact else "height_m": float(value)}
    return samples((s for s in raw if not s.startswith("#")), run, channels), turns


def features(rows, turns, step_s):
    """Find each engine's first-catch peaks on the common output grid."""
    bottom, apex = (turns[k] for k in TURNS)
    require(0 < bottom["time_s"] < apex["time_s"] < rows[-1]["time_s"], "invalid catch times")
    dt = rows[1]["time_s"]
    for event in (bottom, apex):
        i = round(event["time_s"] / dt)
        require(abs(rows[i]["climber_y_m"] - event["height_m"]) < 1e-4, "turn off height trace")
    catch = [r for r in rows if r["time_s"] <= apex["time_s"]]
    peaks = {}
    for k in FORCES:
        peak = max(catch, key=lambda r: r[k])
        peaks[k] = {"force_N": peak[k], "time_s": peak["time_s"]}
    first_kn = next(r["time_s"] for r in catch if r["climber_rope_force_N"] >= 1000)
    return {"step_s": step_s, **turns, "rebound_rise_m": apex["height_m"] - bottom["height_m"],
            "first_climber_1kN_sample_s": first_kn, "first_catch_sampled_peaks": peaks}


def differences(js, rust):
    result = {}
    for k in CHANNELS:
        residuals = [b[k] - a[k] for a, b in zip(js, rust, strict=True)]
        i = max(range(len(residuals)), key=lambda j: abs(residuals[j]))
        result[k] = {"rms": math.sqrt(math.fsum(d*d for d in residuals) / len(residuals)),
                     "largest_signed_difference": residuals[i], "time_s": js[i]["time_s"]}
    return result


def paired_csv(first, second, channels=CHANNELS, *, labels=("js", "rust")):
    stream = io.StringIO(newline="")
    writer = csv.writer(stream, lineterminator="\n")
    writer.writerow(["time_s", *(f"{label}_{k}" for label in labels for k in channels)])
    for a, b in zip(first, second, strict=True):
        writer.writerow([a["time_s"], *(r[k] for r in (a, b) for k in channels)])
    return gzip.compress(stream.getvalue().encode("ascii"), mtime=0)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output-dir", type=Path, default=OUTPUT)
    parser.add_argument("--rust-executable", type=Path, help="use a prebuilt scenario_fall binary")
    args = parser.parse_args()
    scene = load(HERE / "default-fall.v1.json")
    run = scene["run"]
    js, js_turns = archived(scene)
    summary = {"scenario": scene["id"], "capture_interval_s": run["capture_interval_s"],
               "samples_per_engine": len(js), "js": features(js, js_turns, run["step_s"])}
    summary["rust"] = []
    for divisor in (1, 2, 4, 16):
        rows, turns = native(scene, divisor, args.rust_executable)
        for k in CHANNELS:
            require(abs(rows[0][k] - js[0][k]) < 1e-9, f"release mismatch in {k}")
        summary["rust"].append(features(rows, turns, run["step_s"] / divisor))
        if divisor == 1:
            paired = paired_csv(js, rows)
            summary["nominal_rust_minus_js"] = differences(js, rows)
    args.output_dir.mkdir(exist_ok=True, parents=True)
    (args.output_dir / "channels.csv.gz").write_bytes(paired)
    (args.output_dir / "summary.json").write_text(json.dumps(summary, indent=2, allow_nan=False)
                                                  + "\n", encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
