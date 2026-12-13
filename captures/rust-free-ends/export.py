"""Export the E5 reference bending run as a 100 FPS legacy UI playback."""
import argparse
import csv
import gzip
import json
import math
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(ROOT / "scenarios"))
sys.path.insert(0, str(HERE.parent / "rust-default"))
from check_default import archive_inputs
from compare_traverse import OUTPUT as E5_DATA
from generate import legacy_frame
from scenario import load, native_input, require

OUTPUT = HERE / "free-ends-bending-100fps.json"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rust-executable", type=Path, help="prebuilt default_replay binary")
    parser.add_argument("--output", type=Path, default=OUTPUT)
    args = parser.parse_args()
    scene = load(ROOT / "scenarios/free-ends.v3.json")
    reference = json.loads((E5_DATA / "summary.json").read_text())["bend"]
    rope = scene["rope"]
    rope["material"]["flexural_rigidity_N_m2"] = reference["rigidity_N_m2"]
    rope["guide_contact_length_m"] = reference["guide_contact_length_m"]
    scene["run"]["capture_interval_s"] = 0.01
    require(scene["run"]["step_s"] == reference["step_s"], "wrong solver step")
    raw, frame_zero, _ = archive_inputs(scene["id"])
    config = json.loads(raw)["configuration"]
    config["frame-rate"] = 100
    # Keep the identities and appearance used by the legacy views. The Rust
    # sampler supplies every position, force, energy and sling centreline.
    styles = [{**{k: b[k] for k in ("type", "id", "name")},
               "visibleState": {k: v for k, v in b["visibleState"].items() if k in ("color", "radius", "thickness")}}
              for b in frame_zero["bodies"] if b["name"] in ("climber", "belayer", "quickdraw", "rope")]
    cmd = ([args.rust_executable] if args.rust_executable else
           ["cargo", "run", "--release", "--offline", "--locked", "--quiet", "-p", "fall-core",
            "--example", "default_replay", "--"])
    output = subprocess.run([*cmd, "--free-traverse"], cwd=ROOT, input=native_input(scene),
                            text=True, stdout=subprocess.PIPE, check=True).stdout
    frames = [legacy_frame(json.loads(row), styles) for row in output.splitlines()]
    shapes = json.loads((E5_DATA / "centrelines.json").read_text())["bend"]
    with gzip.open(E5_DATA / "channels.csv.gz", "rt", encoding="ascii", newline="") as src:
        matched = [row for i, row in enumerate(csv.DictReader(src)) if i % 10 == 0]
    require(len(frames) == len(matched) == 1201, "incomplete playback")
    for i, (frame, row) in enumerate(zip(frames, matched, strict=True)):
        bodies = frame["bodies"]
        xyz = bodies[-1]["visibleState"]["segmentPositions"]
        require(abs(frame["time"] - i / 100) < 1e-12 and xyz[0] == bodies[1]["visibleState"]["position"]
                and xyz[-1] == bodies[0]["visibleState"]["position"], "frame or endpoints differ")
        require(xyz[-1] == [float(row[f"bend_tip_{axis}_m"]) for axis in "xyz"]
                and xyz[0][1] == float(row["bend_belayer_y_m"]), "E5 trajectory mismatch")
        if str(10*i) in shapes:
            require(xyz == shapes[str(10*i)], "E5 centreline mismatch")
        eyes = [b["visibleState"]["position"] for b in bodies if b["name"] == "quickdraw"]
        require([eye in xyz[1:-1] for eye in eyes] == [j < int(row["bend_threaded"]) for j in range(4)],
                "E5 threading mismatch")
        for j, guide in enumerate(rope["guides"]):
            sling = bodies[4+3*j]["visibleState"]["segmentPositions"]
            require(sling[0] == guide["sling"]["bolt_position_m"] and sling[-1] == eyes[j],
                    "sling endpoints differ")
        require(math.isfinite(bodies[-1]["energy"]["overall"]), "nonfinite energy")
    saved = {"configuration": config, "rustCapture": {"scenario": scene["id"], "step_s": reference["step_s"],
             "material": rope["material"], "guideContactLength_m": rope["guide_contact_length_m"],
             "exits_s": reference["exits_s"], "tipLanding_s": reference["tip_landing_s"]}, "result": frames}
    args.output.write_bytes((json.dumps(saved, separators=(",", ":"), allow_nan=False) + "\n").encode())
    print(f"{args.output}: {len(frames)} verified frames")


if __name__ == "__main__":
    main()
