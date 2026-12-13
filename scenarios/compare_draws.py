"""Trace material passage and both strand forces through the default fall's three eyes."""
import argparse
import csv
import gzip
import json
from pathlib import Path

from compare_default import CHANNELS, HERE, OUTPUT, archived, native, paired_csv
from scenario import load, require

END_S = 0.750
# Inspect the pulse around E1b's largest climber-force difference. Crossings
# in this short window are distinct from the very first differences at release.
PULSE_S = (0.630, 0.646)
DRAWS = ("draw1", "draw2", "draw3")  # belayer end to climber end
RAW = tuple(f"{d}_{field}" for d in DRAWS for field in ("material_m", "incoming_N", "outgoing_N"))
DRAW_CHANNELS = tuple(k.replace("material_m", "passage_m") for k in RAW)


def signed_passage(rows):
    """Positive unloaded metres pass from the incoming to the outgoing span."""
    for row in rows:
        for draw in DRAWS:
            row[draw + "_passage_m"] = rows[0][draw + "_material_m"] - row[draw + "_material_m"]


def check_harnesses(js, rust, reference):
    with gzip.open(reference, "rt", encoding="ascii", newline="") as f:
        archived_pairs = csv.DictReader(f)
        for left, right in zip(js, rust, strict=True):
            previous = next(archived_pairs)
            require(abs(float(previous["time_s"]) - right["time_s"]) < 1e-12, "wrong E1b clock")
            for engine, row in (("js", left), ("rust", right)):
                for k in CHANNELS:
                    require(abs(row[k] - float(previous[f"{engine}_{k}"])) < 1e-9,
                            f"E1b harness mismatch in {engine} {k} at {row['time_s']} s")


def compare_channel(js, rust, key, thresholds, window):
    diffs = [(a["time_s"], b[key] - a[key]) for a, b in zip(js, rust, strict=True)
             if window[0] - 1e-12 <= a["time_s"] <= window[1] + 1e-12]
    time, value = max(diffs, key=lambda item: abs(item[1]))
    return {"first_abs_crossing_s": {str(limit): next((t for t, d in diffs if abs(d) >= limit), None)
                                    for limit in thresholds},
            "largest_signed_difference": value, "time_s": time}


def summary(js, rust):
    whole, pulse = {}, {}
    for k in (*DRAW_CHANNELS, "belayer_span_N", "climber_span_N", "climber_rope_force_N"):
        if k.endswith("_m"):
            whole[k] = compare_channel(js, rust, k, [0.0001, 0.001], (0, END_S))
        else:
            whole[k] = compare_channel(js, rust, k, [25, 50], (0, END_S))
            pulse[k] = compare_channel(js, rust, k, [100], PULSE_S)
    return {"full_window": whole, "catch_pulse": pulse}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output-dir", type=Path, default=OUTPUT)
    args = parser.parse_args()
    scene = load(HERE / "default-fall.v1.json")
    raw_channels = (*CHANNELS, *RAW)
    archived_rows, _ = archived(scene, raw_channels)
    run = dict(scene["run"], duration_s=END_S)
    js = archived_rows[:1 + round(END_S / run["capture_interval_s"])]
    signed_passage(js)
    result = {"scenario": scene["id"], "duration_s": END_S, "capture_interval_s": run["capture_interval_s"],
              "pulse_window_s": PULSE_S, "delta": "Rust minus JavaScript",
              "release_material_m": {draw: js[0][draw + "_material_m"] for draw in DRAWS}, "rust": []}
    for divisor in (1, 2):
        rust, _ = native(dict(scene, run=run), divisor, None, raw_channels, with_draws=True)
        require(len(js) == len(rust), "incomplete guide comparison")
        for k in RAW:
            require(abs(js[0][k] - rust[0][k]) < 1e-9, f"release mismatch in {k}")
        signed_passage(rust)
        result["rust"].append({"step_s": run["step_s"] / divisor, **summary(js, rust)})
        if divisor == 1:
            check_harnesses(js, rust, OUTPUT / "channels.csv.gz")
            paired = paired_csv(js, rust, (*DRAW_CHANNELS, "belayer_span_N", "climber_span_N", "climber_rope_force_N"))
    args.output_dir.mkdir(parents=True, exist_ok=True)
    (args.output_dir / "draws.csv.gz").write_bytes(paired)
    (args.output_dir / "draws-summary.json").write_text(json.dumps(result, indent=2, allow_nan=False)
                                                       + "\n", encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
