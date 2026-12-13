"""Compare the two axial laws on the same resolved five-draw fall."""
import argparse
import json
from pathlib import Path

from compare_default import CHANNELS, HERE, ROOT, native, paired_csv
from compare_staggered import BOLTS, DRAWS, PAIRED, RAW, add_draw_channels, draw_features
from scenario import load, require

OUTPUT = HERE / "comparisons/rope-laws"
FIT = ROOT / "captures/rust-default/synthetic-sls-power-law-fit.json"
EYES = tuple(d + "_eye_N" for d in DRAWS)


def matched_release():
    """Resolved E7 geometry, shared bending and the corresponding synthetic fit."""
    scene = load(HERE / "staggered.v2.json")
    # Both ropes feel the same bending moments in their spans and at the eyes.
    scene["rope"]["material"]["flexural_rigidity_N_m2"] = 0.0004
    scene["rope"]["guide_contact_length_m"] = 0.02
    fit = json.loads(FIT.read_text(encoding="utf-8"))
    ratings = json.loads((ROOT / fit["source"]).read_text(encoding="utf-8"))
    targets = fit["targets"]
    require((targets["impact_force_kN"], targets["dynamic_elongation_percent"], targets["static_elongation_percent"])
            == (ratings["impactForce_kN"], ratings["dynamicElongation_percent"], ratings["staticElongation_percent"]),
            "stored fit is for different ratings")
    return scene, fit


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rust-executable", type=Path)
    parser.add_argument("--output-dir", type=Path, default=OUTPUT)
    args = parser.parse_args()
    scene, fit = matched_release()
    targets = fit["targets"]
    traces, metrics = {}, {}
    for label, law in (("sls", None), ("power", fit)):
        rows, turns = native(scene, 1, args.rust_executable, (*CHANNELS, *RAW, *BOLTS, *EYES),
                             with_draws=True, first_impact=True, axial_fit=law)
        add_draw_channels(rows)
        result = draw_features(rows, turns, scene["run"]["step_s"])
        catch = [r for r in rows if r["time_s"] <= turns["firstRebound"]["time_s"]]
        for d in DRAWS:
            peak = max(catch, key=lambda r: r[d + "_eye_N"])
            result["draws"][d]["peak_eye_N"] = {"force_N": peak[d + "_eye_N"], "time_s": peak["time_s"]}
        traces[label], metrics[label] = rows, result
        print(f"{label}: first bottom {turns['firstBottom']}, first rebound {turns['firstRebound']}", flush=True)

    # The copied geometry, mass shares, initial slack and speeds give the
    # same compressed equilibrium strand forces for these two particular laws.
    first, second = traces["sls"][0], traces["power"][0]
    for k in (*CHANNELS, *RAW, *BOLTS, *EYES):
        require(abs(first[k] - second[k]) < 1e-8, f"release mismatch in {k}")
    summary = {"scenario": "staggered.v2.json", "run": scene["run"],
               "flexural_rigidity_N_m2": scene["rope"]["material"]["flexural_rigidity_N_m2"],
               "guide_contact_length_m": scene["rope"]["guide_contact_length_m"],
               "fit": str(FIT.relative_to(ROOT).as_posix()), "targets": targets,
               "rating_residuals_1d": fit["rust_replay"]["model_minus_target"], "laws": metrics}
    args.output_dir.mkdir(parents=True, exist_ok=True)
    (args.output_dir / "summary.json").write_text(json.dumps(summary, indent=2, allow_nan=False) + "\n",
                                                  encoding="utf-8", newline="\n")
    (args.output_dir / "channels.csv.gz").write_bytes(paired_csv(traces["sls"], traces["power"], (*PAIRED, *EYES),
                                                                 labels=("sls", "power")))


if __name__ == "__main__":
    main()
