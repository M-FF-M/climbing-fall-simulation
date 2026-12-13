"""Replay the archived static load schedule and compare every millisecond."""
import argparse
import csv
import gzip
import hashlib
import io
import json
import math
from pathlib import Path
import subprocess
import tempfile
import zipfile

from scenario import require

ROOT = Path(__file__).resolve().parents[1]
BASE = ROOT / "baselines/js-sls"
OUTPUT = ROOT / "scenarios/comparisons/static-elongation"
CASE = "static-elongation"


def gauge(light, heavy):
    """Mark one metre under 5 kg, then follow that same part of the specimen."""
    return {"jaw5_m": light, "jaw80_m": heavy, "gauge5_m": 1.0, "gauge80_m": heavy / light,
            "staticElongation_percent": 100 * (heavy / light - 1)}


def fitted_equilibrium(length):
    # The Phase C power law uses standard gravity and its initial (unsoftened)
    # branch for the gauge calculation. Read the actual fit of the JS ratings.
    fit = json.loads((ROOT / "captures/rust-default/synthetic-sls-power-law-fit.json").read_text())
    m = fit["material"]
    def jaw(kg):
        force = kg * 9.80665  # drop_rig::GRAVITY_M_S2 in the catalogue fitter
        strain = (force / m["K_N"])**(1 / m["p"]) + force / m["Kr0_N"]
        return length * (1 + strain)
    result = gauge(jaw(5), jaw(80))
    require(abs(result["staticElongation_percent"] - fit["rust_replay"]["predicted"]["static_elongation_percent"])
            < 1e-10, "equilibrium gauge differs from the archived Rust fit")
    return result


def compare(run, archive_stream, native_stream, material):
    js = csv.DictReader(archive_stream)
    rust = csv.DictReader(native_stream)
    length, gravity = run["restLength_m"], run["gravity_m_s2"]
    compliance, fraction = material["compliance_per_N"], material["equilibrium_fraction"]
    # Keep a compact review trace. All comparisons and maxima below use every
    # 1 ms frame, including the long, effectively motionless rest period.
    trace = io.StringIO(newline="")
    writer = csv.writer(trace, lineterminator="\n")
    writer.writerow(["time_s", "applied_kg", "js_jaw_m", "rust_jaw_m", "sls_equilibrium_jaw_m"])
    schedule = run["schedule_time_s_load_kg"]
    light_ms, heavy_ms = [max(t for t, kg in schedule if kg == load) * 1000 for load in (5, 80)]
    hold_ms = schedule[-2][0] * 1000
    marks, maxima = {}, {"rust_minus_js": (0.0, 0), "rust_minus_sls_equilibrium": (0.0, 0)}
    force_error = 0.0
    for i, (a, b) in enumerate(zip(js, rust, strict=True)):
        require(int(a["time_ms"]) == int(b["step"]) == i, "misaligned static frame")
        kg, other_kg = float(a["applied_kg"]), float(b["applied_kg"])
        require(abs(kg - other_kg) < 1e-10, f"load history differs at {i} ms")
        target = kg * gravity
        force_error = max(force_error, abs(float(a["tension_N"]) - target), abs(float(b["tension_N"]) - target))
        old, new = float(a["jaw_distance_m"]), float(b["jaw_distance_m"])
        equilibrium = length * (1 + target * compliance / fraction)
        for key, delta in (("rust_minus_js", new - old), ("rust_minus_sls_equilibrium", new - equilibrium)):
            if abs(delta) > abs(maxima[key][0]):
                maxima[key] = (delta, i)
        if i in (light_ms, heavy_ms):
            marks[i] = (old, new, equilibrium)
        # Show the final ramp-to-hold transition at higher resolution.
        if i % 100 == 0 or (hold_ms - 1000 <= i <= hold_ms + 2000 and i % 10 == 0):
            writer.writerow([i / 1000, kg, old, new, equilibrium])
    require(i + 1 == run["frameCount"] and force_error < 1e-8, "incomplete run or load balance error")
    result = {k: gauge(light, heavy) for k, light, heavy in
              zip(("js", "rust", "sls_equilibrium"), marks[light_ms], marks[heavy_ms], strict=True)}
    for key in ("jaw5_m", "jaw80_m", "gauge5_m", "gauge80_m", "staticElongation_percent"):
        require(abs(result["js"][key] - run[key]) < 1e-12, f"JS {key} differs from archive")
    result.update(fitted_power_law_equilibrium=fitted_equilibrium(length),
                  signed_extrema_m={k: {"value_m": d, "time_s": ms / 1000} for k, (d, ms) in maxima.items()},
                  max_abs_force_error_N=force_error, frames_compared=i + 1, step_s=run["dt_s"],
                  rest_length_m=length, gravity_m_s2=gravity, compliance_per_N=compliance,
                  equilibrium_fraction=fraction, relaxation_s=material["relaxation_s"],
                  reading_times_s=[light_ms / 1000, heavy_ms / 1000], schedule_time_s_load_kg=schedule)
    return result, gzip.compress(trace.getvalue().encode("ascii"), mtime=0)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output-dir", type=Path, default=OUTPUT)
    args = parser.parse_args()
    material = json.loads((ROOT / "scenarios/uiaa-fall.v1.json").read_text())["rope"]["material"]
    with zipfile.ZipFile(BASE / f"{CASE}.zip") as archive:
        run = json.loads(archive.read(f"{CASE}-run.json"))
        dt = run["dt_s"]
        material_file = "resources/physics-engine/physics-materials.js"
        digest = hashlib.sha256((ROOT / material_file).read_text(encoding="utf-8").encode("utf-8")).hexdigest()
        require(digest == run["hashes"][material_file], "JS material version differs from the static archive")
        require(dt == 0.001 and run["captureHz"] == 1000 and run["configuration"]["rope-model"] == "sls"
                and run["configuration"]["elasticity-constant"] / 1000 == material["compliance_per_N"],
                "expected the archived 1 kHz SLS test")
        params = [material["compliance_per_N"], material["equilibrium_fraction"], material["relaxation_s"],
                  run["restLength_m"], run["gravity_m_s2"], dt]
        for t, kg in run["schedule_time_s_load_kg"]:
            tick = round(t / dt)
            require(math.isclose(tick * dt, t, rel_tol=0, abs_tol=1e-12), "off-grid load change")
            params.extend([tick, kg])
        with tempfile.TemporaryFile(mode="w+t", encoding="ascii", newline="") as rust:
            subprocess.run(["cargo", "run", "--release", "--offline", "--locked", "--quiet",
                            "-p", "fall-core", "--example", "static_gauge"], cwd=ROOT,
                           input=" ".join(map(str, params)), stdout=rust, text=True, check=True)
            rust.seek(0)
            with archive.open(f"{CASE}-channels.csv") as f:
                result, trace = compare(run, io.TextIOWrapper(f, encoding="ascii"), rust, material)
    published = json.loads((BASE / "ratings.json").read_text())
    require(abs(result["js"]["staticElongation_percent"] - published["staticElongation_percent"]) < 1e-12,
            "gauge ratio differs from published baseline rating")
    args.output_dir.mkdir(parents=True, exist_ok=True)
    (args.output_dir / "gauge.csv.gz").write_bytes(trace)
    (args.output_dir / "summary.json").write_text(json.dumps(result, indent=2, allow_nan=False) + "\n",
                                                  encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
