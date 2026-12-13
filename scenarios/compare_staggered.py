"""Compare matched five-draw SLS falls with and without carabiner friction."""
import argparse
from copy import deepcopy
import io
import json
import math
from pathlib import Path
import subprocess

from compare_default import (CHANNELS, HERE, ROOT, TURNS, archive_samples, features,
                             native, paired_csv, samples)
from scenario import load, require

OUTPUT = HERE / "comparisons/staggered"
DRAWS = tuple(f"draw{i}" for i in range(1, 6))  # belayer to climber
RAW = tuple(f"{d}_{field}" for d in DRAWS for field in
            ("material_m", "incoming_N", "outgoing_N", "rope_Fx_N", "rope_Fy_N", "rope_Fz_N"))
BOLTS = tuple(d + "_bolt_mean_N" for d in DRAWS)
PAIRED = (*CHANNELS, *(f"{d}_{field}" for d in DRAWS for field in
                      ("passage_m", "incoming_N", "outgoing_N", "rope_N", "bolt_mean_N")))


def check_friction_pair(frictional, frictionless):
    """Guard against changing a randomized coordinate or mount between runs."""
    for k in ("run", "gravity_m_s2", "planes", "bodies"):
        require(frictional[k] == frictionless[k], f"friction pair differs in {k}")
    rope = deepcopy(frictional["rope"])
    require(len(rope["guides"]) == len(DRAWS), "expected five mounted eyes")
    for guide in rope["guides"]:
        require(guide["static_mu"] == guide["kinetic_mu"] == 0.125 and "sling" in guide,
                "unexpected guide in frictional reference")
        guide["static_mu"] = guide["kinetic_mu"] = 0
    require(rope == frictionless["rope"], "rope inputs differ beyond friction")


def add_js_bolt_loads(scene, archive, rows):
    # The archived CSV has the eye forces. Recover the missing bolt reactions
    # by observing the original JS solver and check synchronization every frame.
    command = ["node", "--preserve-symlinks", "--preserve-symlinks-main", str(HERE / "staggered-bolts.cjs")]
    output = subprocess.run(command, input=json.dumps(archive), text=True, cwd=ROOT,
                            stdout=subprocess.PIPE, check=True).stdout
    controls = ("climber_y_m", "belayer_y_m", "climber_span_N")
    replay = samples(io.StringIO(output), scene["run"], (*controls, *BOLTS))
    for row, diagnostic in zip(rows, replay, strict=True):
        require(all(abs(row[k] - diagnostic[k]) < 1e-9 for k in controls),
                f"JS bolt replay differs from archive at {row['time_s']} s")
        row.update((k, diagnostic[k]) for k in BOLTS)


def draw_features(rows, turns, step_s):
    result = features(rows, turns, step_s)
    bottom = rows[round(turns["firstBottom"]["time_s"] / rows[1]["time_s"])]
    catch = [r for r in rows if r["time_s"] <= turns["firstRebound"]["time_s"]]
    result["passage_sample_time_s"] = bottom["time_s"]
    result["draws"] = {}
    for d in DRAWS:
        draw = {"passage_at_first_bottom_m": bottom[d + "_passage_m"]}
        for field in ("rope_N", "bolt_mean_N"):
            peak = max(catch, key=lambda row: row[d + "_" + field])
            draw["peak_" + field] = {"force_N": peak[d + "_" + field], "time_s": peak["time_s"]}
        result["draws"][d] = draw
    return result


def add_draw_channels(rows):
    """Positive passage feeds the climber. The eye channel is the material force resultant."""
    for row in rows:
        for d in DRAWS:
            row[d + "_passage_m"] = rows[0][d + "_material_m"] - row[d + "_material_m"]
            row[d + "_rope_N"] = math.hypot(*(row[f"{d}_rope_F{a}_N"] for a in "xyz"))


def compare(scene, exe):
    raw = (*CHANNELS, *RAW)
    js, archive = archive_samples(scene, raw)
    add_js_bolt_loads(scene, archive, js)
    rust, rust_turns = native(scene, 1, exe, (*raw, *BOLTS), with_draws=True)
    for k in (*raw, *BOLTS):
        require(abs(rust[0][k] - js[0][k]) < 1e-8, f"release mismatch in {k}")
    metrics = {}
    for engine, rows, turns in (("js", js, {k: archive[k] for k in TURNS}), ("rust", rust, rust_turns)):
        add_draw_channels(rows)
        metrics[engine] = draw_features(rows, turns, scene["run"]["step_s"])
    return metrics, paired_csv(js, rust, PAIRED)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output-dir", type=Path, default=OUTPUT)
    parser.add_argument("--rust-executable", type=Path, help="use a prebuilt scenario_fall binary")
    args = parser.parse_args()
    cases = {label: load(HERE / f"{name}.v2.json") for label, name in
             (("frictional", "staggered"), ("frictionless", "staggered-frictionless"))}
    check_friction_pair(*cases.values())
    args.output_dir.mkdir(parents=True, exist_ok=True)
    result = {}
    for label, scene in cases.items():
        result[label], paired = compare(scene, args.rust_executable)
        (args.output_dir / f"{label}.csv.gz").write_bytes(paired)
    result["first_bottom_rise_due_to_friction_m"] = {
        engine: result["frictional"][engine]["firstBottom"]["height_m"]
        - result["frictionless"][engine]["firstBottom"]["height_m"] for engine in ("js", "rust")}
    (args.output_dir / "summary.json").write_text(json.dumps(result, indent=2, allow_nan=False)
                                                 + "\n", encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
