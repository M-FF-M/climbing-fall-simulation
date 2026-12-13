"""Reproduce the 100 FPS gym fall with four swinging quickdraws and the IFT drop 4 rope."""
import argparse
import json
import math
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path[:0] = [str(ROOT / "scenarios"), str(HERE.parent / "rust-default")]
from check_default import archive_inputs
from generate import legacy_frame
from ift_specimen import set_spatial_bending, specimen_fit
from scenario import load, native_input, require, validate

EYES = [(2.70, 0), (3.55, .08), (4.40, -.05), (5.30, .10)]  # height and sideways offset, m
SLING = .20


def release():
    # Reuse the archived gym-like world's wall, masses, damping and friction.
    # Set every release position explicitly so regeneration needs no random seed.
    scene = load(ROOT / "scenarios/staggered.v2.json")
    scene.update(id="gym-ift4", source={"generator": "captures/rust-gym/export.py"})
    scene["run"].update(duration_s=4, capture_interval_s=.01)
    rope = scene["rope"]
    rope["guides"] = rope["guides"][:len(EYES)]
    attachments = {entry["body"] for entry in rope["ends"] + rope["guides"]}
    scene["bodies"] = [b for b in scene["bodies"] if b["id"] in attachments]
    set_spatial_bending(scene)
    bodies = {b["id"]: b for b in scene["bodies"]}
    wall = next(p for p in scene["planes"] if p["id"] == "wall")
    nx, ny, _ = wall["normal"]

    def wall_x(y):
        return (wall["offset_m"] - ny*y)/nx

    bodies["belayer"]["position_m"] = [0, 0, 0]
    climber_y = EYES[-1][0] + 1
    bodies["climber"]["position_m"] = [wall_x(climber_y) + .30, climber_y, EYES[-1][1]]
    route = ["belayer"]
    for guide, (y, z) in zip(rope["guides"], EYES, strict=True):
        bolt_y = y + SLING
        x = wall_x(bolt_y)
        bolt = [x, bolt_y, z]
        eye = [x, y, z]
        guide["sling"] = {"length_m": SLING, "bolt_position_m": bolt}
        bodies[guide["body"]]["position_m"] = eye
        projection = sum(a*b for a, b in zip(wall["normal"], bolt))
        require(abs(projection - wall["offset_m"]) < 1e-14, "bolt off wall")
        require(x > wall_x(y) and abs(math.dist(bolt, eye) - SLING) < 1e-14, "invalid hanging eye")
        route.append(guide["body"])
    route.append("climber")
    points = [bodies[name]["position_m"] for name in route]
    require(abs(points[-1][1] - points[-2][1] - 1) < 1e-14, "incorrect release above top eye")
    lengths = [math.dist(a, b) for a, b in zip(points, points[1:])]
    require(all(gap < 1 for gap in lengths[1:-1]), "unexpected eye spacing")
    contour = sum(lengths)
    rest = contour + rope["slack_m"]
    rope["rest_length_m"] = rest
    # Distribute the ten centimetres of slack uniformly in material length.
    # Put an actual node at each eye and allocate 70 pieces by cumulative distance.
    nodes, pieces = [{"body": route[0]}], []
    for i, length in enumerate(lengths):
        count = round(70 * sum(lengths[:i+1])/contour) - len(pieces)
        piece_m = length / count * rest / contour
        half_mass = piece_m * rope["density_kg_m"] / 2
        for j in range(1, count+1):
            point = [a + (b-a)*j/count for a, b in zip(points[i], points[i+1])]
            nodes.append({"body": route[i+1]} if j == count else
                         {"position_m": point, "velocity_m_s": [0, 0, 0]})
            pieces.append({"rest_length_m": piece_m, "end_mass_kg": [half_mass, half_mass]})
    rope["mesh"].update(nominal_piece_m=rest/70, nodes=nodes, pieces=pieces)
    validate(scene)
    return scene


def playback_settings(scene):
    raw, frame, _ = archive_inputs("staggered")
    config = json.loads(raw)["configuration"]
    config.update({"climber-height": EYES[-1][0]+1, "climber-sideways": EYES[-1][1],
                   "last-draw-height": EYES[-1][0]+SLING, "draw-number": len(EYES),
                   "simulation-duration": scene["run"]["duration_s"], "frame-rate": 100,
                   "physics-step-size": 1000*scene["run"]["step_s"],
                   "impact-force": 8.33, "dynamic-elongation": 27.09, "static-elongation": 4.70})
    for field in ("sideways", "height", "wall-distance"):
        config.pop(f"draw-4-{field}")
    for i, (y, z) in enumerate(EYES):
        config.update({f"draw-{i}-height": y+SLING, f"draw-{i}-sideways": z, f"draw-{i}-wall-distance": 0})
    # Copy just the colors, sizes and identities understood by the JS loader.
    base = [b for b in frame["bodies"] if b["name"] in ("climber", "belayer", "quickdraw", "rope")]
    styles = [{"type": b["type"], "id": b["id"], "name": b["name"],
               "visibleState": {k: v for k, v in b["visibleState"].items() if k in ("color", "radius", "thickness")}}
              for b in [*base[:2+len(EYES)], base[-1]]]
    return config, styles


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rust-executable", type=Path, help="prebuilt default_replay binary")
    parser.add_argument("--output", type=Path, default=HERE / "gym-ift4-100fps.json")
    args = parser.parse_args()
    scene = release()
    fit = specimen_fit()
    config, styles = playback_settings(scene)
    cmd = ([args.rust_executable] if args.rust_executable else
           ["cargo", "run", "--release", "--locked", "--offline", "--quiet", "-p", "fall-core",
            "--example", "default_replay", "--"])
    result = subprocess.run([*cmd, "--resolved-slings"], input=native_input(scene, axial_fit=fit),
                            cwd=ROOT, text=True, stdout=subprocess.PIPE, check=True)
    frames = [legacy_frame(json.loads(row), styles) for row in result.stdout.splitlines()]
    require(len(frames) == 1 + round(scene["run"]["duration_s"]*100), "incomplete capture")
    for i, frame in enumerate(frames):
        bodies = frame["bodies"]
        xyz = bodies[-1]["visibleState"]["segmentPositions"]
        require(abs(frame["time"] - i/100) < 1e-12 and xyz[0] == bodies[1]["visibleState"]["position"]
                and xyz[-1] == bodies[0]["visibleState"]["position"], "frame or endpoints differ")
        ordered = []
        for j, guide in enumerate(scene["rope"]["guides"]):
            eye, bolt, sling = [b["visibleState"] for b in bodies[2+3*j:5+3*j]]
            shape = sling["segmentPositions"]
            require(shape[0] == bolt["position"] == guide["sling"]["bolt_position_m"]
                    and shape[-1] == eye["position"] and math.dist(shape[0], shape[-1]) <= SLING+1e-8,
                    "invalid sling endpoints")
            ordered.append(xyz.index(eye["position"]))
        require(sorted(set(ordered)) == ordered, "unexpected threading order")
    metadata = {"scenario": scene["id"], "axial_fit": fit, "run": scene["run"], "rope": {
        "rest_length_m": scene["rope"]["rest_length_m"], "density_kg_m": scene["rope"]["density_kg_m"],
        "guide_contact_length_m": scene["rope"]["guide_contact_length_m"],
        "flexural_rigidity_N_m2": scene["rope"]["material"]["flexural_rigidity_N_m2"]}}
    args.output.write_bytes((json.dumps({"configuration": config, "rustCapture": metadata, "result": frames},
                                        separators=(",", ":"), allow_nan=False)+"\n").encode())
    print(f"{args.output}: {len(frames)} verified frames")


if __name__ == "__main__":
    main()
