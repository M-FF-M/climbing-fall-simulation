"""Reproduce the two-engine UIAA-style impact and dynamic elongation ratings."""
import argparse
import json
import math
from pathlib import Path

from compare_default import HERE, ROOT, archive_samples, native, paired_csv
from scenario import load, require

OUTPUT = HERE / "comparisons/uiaa"
HEIGHT = "climber_y_m"
FORCE = "climber_rope_force_N"
FILTERED = "filtered_climber_rope_force_N"


def close(value, reference, label, tol=1e-8):
    require(abs(value - reference) <= tol, f"{label}: {value} differs from {reference}")


def rig(scene):
    rope = scene["rope"]
    bodies = {b["id"]: b for b in scene["bodies"]}
    eye, = rope["guides"]
    draw = bodies[eye["body"]]["position_m"]
    anchor = bodies["belayer"]["position_m"]
    return draw[1], math.dist(draw, anchor)


def filter_forces(rows):
    """Centred 3 ms Gaussian on 1 ms samples; leave the two incomplete ends blank."""
    weights = [math.exp(-0.5 * (j / 3)**2) for j in range(-12, 13)]
    norm = sum(weights)
    for i, row in enumerate(rows):
        row[FILTERED] = None
        if 12 <= i < len(rows) - 12:
            row[FILTERED] = sum(w * rows[i+j-12][FORCE] for j, w in enumerate(weights)) / norm


def ratings(fall, turns, raw_peak, hanging, draw_y, fixed_side):
    filter_forces(fall)
    bottom = turns["firstBottom"]
    apex_s = turns["firstRebound"]["time_s"]
    require(0 < raw_peak["time_s"] <= apex_s and bottom["time_s"] < apex_s, "peak outside first catch")
    # The archive includes the last full frame before the first rebound apex
    # as a filter centre, with later frames supplying its right-hand window.
    end = math.floor(apex_s * 1000)
    peak = max(fall[12:end+1], key=lambda row: row[FILTERED])
    require(raw_peak["force_N"] + 1e-8 >= max(row[FORCE] for row in fall[:end+1]),
            "physics-step peak below an output sample")
    close(min(row[HEIGHT] for row in fall[:end+1]), bottom["height_m"], "sampled bottom", tol=1e-4)

    datum = hanging[-1][HEIGHT]
    last_second = [row[HEIGHT] for row in hanging[-1001:]]
    reference = fixed_side + draw_y - datum
    extra = datum - bottom["height_m"]
    return {"rawImpactForce_kN": raw_peak["force_N"] / 1000, "rawPeakTime_s": raw_peak["time_s"],
            "impactForce_kN": peak[FILTERED] / 1000, "filteredPeakTime_s": peak["time_s"],
            "fallBottomHeight_m": bottom["height_m"], "firstBottomTime_s": bottom["time_s"],
            "firstReboundTime_s": apex_s, "hangingMassHeight_m": datum,
            "hangingLastSecondRange_m": max(last_second) - min(last_second),
            "hangingReferenceLength_m": reference, "extraDescent_m": extra,
            "dynamicElongation_percent": 100 * extra / reference}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output-dir", type=Path, default=OUTPUT)
    args = parser.parse_args()
    fall, hang = (load(HERE / f"uiaa-{case}.v1.json") for case in ("fall", "hanging"))
    draw_y, fixed_side = rig(fall)
    require(rig(hang) == (draw_y, fixed_side) and fall["rope"]["material"] == hang["rope"]["material"],
            "fall and hanging rigs differ")
    close(fall["rope"]["rest_length_m"], hang["rope"]["rest_length_m"], "unloaded length", tol=1e-12)
    require(all(s["run"]["capture_interval_s"] == 0.001 for s in (fall, hang)), "expected 1 kHz output")
    js_fall, drop_run = archive_samples(fall, (HEIGHT, FORCE))
    js_hang, hang_run = archive_samples(hang, (HEIGHT,))
    for run in (drop_run, hang_run):
        close(draw_y, run["drawHeight_m"], "draw height")
        close(fixed_side, run["fixedSide_m"], "fixed side")
    raw = drop_run["peaks"]["climberRopeForce_N"]
    js = ratings(js_fall, drop_run, {"time_s": raw["time_s"], "force_N": raw["value"]}, js_hang, draw_y, fixed_side)
    published = json.loads((ROOT / "baselines/js-sls/ratings.json").read_text(encoding="utf-8"))
    for key in ("rawImpactForce_kN", "impactForce_kN", "dynamicElongation_percent",
                "fallBottomHeight_m", "hangingMassHeight_m", "hangingReferenceLength_m"):
        close(js[key], published[key], f"published JS {key}")
    close(js["filteredPeakTime_s"], drop_run["filteredFirstPeak"]["time_s"], "JS filtered peak time")
    close(js["hangingLastSecondRange_m"], hang_run["finalSecondHeightRange_m"], "JS settling range")

    rust_fall, turns = native(fall, 1, None, (HEIGHT, FORCE), first_impact=True)
    rust_hang, _ = native(hang, 1, None, (HEIGHT,))
    rust = ratings(rust_fall, turns, turns["firstImpact"], rust_hang, draw_y, fixed_side)
    summary = {"nominalStep_s": fall["run"]["step_s"], "captureInterval_s": fall["run"]["capture_interval_s"],
               "drawHeight_m": draw_y, "fixedSide_m": fixed_side, "restLength_m": fall["rope"]["rest_length_m"],
               "fallSamples": len(js_fall), "hangingSamples": len(js_hang), "js": js, "rust": rust}
    args.output_dir.mkdir(parents=True, exist_ok=True)
    (args.output_dir / "fall.csv.gz").write_bytes(paired_csv(js_fall, rust_fall, (HEIGHT, FORCE, FILTERED)))
    (args.output_dir / "hanging.csv.gz").write_bytes(paired_csv(js_hang, rust_hang, (HEIGHT,)))
    (args.output_dir / "ratings.json").write_text(json.dumps(summary, indent=2, allow_nan=False) + "\n",
                                                  encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
