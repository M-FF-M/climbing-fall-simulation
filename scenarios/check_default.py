"""Verify the resolved start against the JS run, initial replay frame and force channels."""
import argparse
import csv
import hashlib
import io
import json
import math
from pathlib import Path
import subprocess
import zipfile

from scenario import load, native_start, node_rope_masses, require, validate

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
CASES = ("default-fall", "uiaa-fall", "uiaa-hanging", "staggered", "staggered-frictionless", "free-ends")


def close(a, b, tol, label):
    require(abs(a - b) <= tol, f"{label}: got {a:.17g}, expected {b:.17g}")


def archive_inputs(case):
    with zipfile.ZipFile(ROOT / f"baselines/js-sls/{case}.zip") as archive:
        raw = archive.read(f"{case}-run.json")
        # The recorder puts one complete frame on each line after the header.
        with archive.open(f"{case}-replay.json") as replay:
            for line in replay:
                if b'"time":0,' in line:
                    frame, _ = json.JSONDecoder().raw_decode(line[line.index(b'{"time"'):].decode())
                    break
            else:
                raise ValueError("archive has no initial replay frame")
        with archive.open(f"{case}-channels.csv") as f:
            channels = next(csv.DictReader(io.TextIOWrapper(f, encoding="utf-8")))
    return raw, frame, channels


def fine_mesh(scene, raw):
    """Rebuild the archived route with twice as many material intervals and verify their alignment."""
    process = subprocess.run(["node", "--preserve-symlinks", "--preserve-symlinks-main",
                              str(HERE / "from-sls-archive.cjs"), "--double-mesh"],
                             cwd=ROOT, input=raw, stdout=subprocess.PIPE, check=True)
    fine = json.loads(process.stdout)
    validate(fine)
    require(fine["bodies"] == scene["bodies"] and fine["rope"]["guides"] == scene["rope"]["guides"],
            "mesh refinement changed the attachments")

    def material_nodes(s):
        return [n["position_m"] for n in s["rope"]["mesh"]["nodes"] if "body" not in n]

    original, refined = material_nodes(scene), material_nodes(fine)
    require(len(refined) == 2 * len(original) + 1 and all(
        math.dist(a, b) < 1e-12 for a, b in zip(original, refined[1::2], strict=True)
    ), "refinement moved an original material node")
    return fine


def check_archive(scene, raw, frame, channels):
    run = json.loads(raw)
    case = run["name"]
    require(scene["id"] == case and scene["source"]["archive"] == f"baselines/js-sls/{case}.zip"
            and scene["source"]["member"] == f"{case}-run.json", "wrong baseline source")
    require(hashlib.sha256(raw).hexdigest() == scene["source"]["member_sha256"], "archive member digest differs")
    require(scene["run"] == dict(step_s=run["dt_s"], duration_s=run["configuration"]["simulation-duration"],
                                 capture_interval_s=1/run["captureHz"], force_average_s=run["forceAverage_s"]),
            "run settings differ from JS")
    inp = run["resolvedInput"]
    require(scene["gravity_m_s2"] == [0, -9.807, 0], "gravity differs from the archived engine")
    angle = math.radians(inp["wallAngle"])
    wall_normal = [math.cos(angle), -math.sin(angle), 0]
    reference_planes = [("wall", wall_normal, -inp["belayerWallDistance"] * wall_normal[0]),
                        ("floor", [0, 1, 0], inp["groundLevel"])]
    for plane, (name, normal, offset) in zip(scene["planes"], reference_planes, strict=True):
        require(plane["id"] == name, "wrong surface")
        close(math.dist(plane["normal"], normal), 0, 1e-14, "plane normal")
        close(plane["offset_m"], offset, 1e-14, "plane offset (m)")
    rope = scene["rope"]
    mesh = rope["mesh"]
    close(mesh["nominal_piece_m"], run["restLength_m"] / inp["ropeSegments"], 1e-15, "nominal spacing (m)")
    require(rope["slack_m"] == inp["slack"] and rope["rest_length_m"] == run["restLength_m"]
            and rope["density_kg_m"] == inp["ropeSettings"]["weightPerMeter"], "rope scales differ from JS")
    law = rope["material"]
    require(law["equilibrium_fraction"] == 0.6 and law["relaxation_s"] == 0.1
            and law["flexural_rigidity_N_m2"] == 0 and rope["guide_contact_length_m"] is None
            and mesh["policy"] == "adaptive", "wrong reference material or guide model")
    require(law["compliance_per_N"] == inp["ropeSettings"]["elasticityConstant"]
            and law["axial_damping_N_s"] == inp["ropeSettings"]["stretchDamping"]
            and law["transverse_damping_N_s"] == inp["ropeSettings"]["bendDamping"], "SLS settings differ from JS")
    require(all(g["static_mu"] == g["kinetic_mu"] == inp["frictionCoefficient"] for g in rope["guides"]),
            "friction differs from JS")
    nodes, pieces = mesh["nodes"], mesh["pieces"]
    bodies = {b["id"]: b for b in scene["bodies"]}
    finish = ("tip", "bare") if case == "free-ends" else ("climber", "tied")
    require([(e["body"], e["kind"]) for e in rope["ends"]] == [("belayer", "tied"), finish]
            and all(("sling" in g) == inp["drawSlings"] for g in rope["guides"]), "wrong guide hardware")
    states = [bodies[n["body"]] if "body" in n else n for n in nodes]
    captured = next(b for b in frame["bodies"] if b["name"] == "rope")
    require(frame["time"] == float(channels["time_s"]) == 0
            and [n["position_m"] for n in states] == captured["visibleState"]["segmentPositions"],
            "initial centreline differs from archived playback")
    positions = inp["boltPositions"]
    if inp["drawSlings"]:
        positions = [b["visibleState"]["position"] for b in frame["bodies"] if b["name"] == "quickdraw"]
        bolts = [b["visibleState"]["position"] for b in frame["bodies"] if b["name"] == "bolt"]
        require([g["sling"]["bolt_position_m"] for g in rope["guides"]] == bolts, "wrong bolt positions")
        require(all(bodies[g["body"]]["bare_mass_kg"] == 0.04 and abs(g["sling"]["length_m"] - 0.2) < 1e-13
                    for g in rope["guides"]), "wrong moving eye mass or sling length")
    else:
        require(all(bodies[g["body"]]["motion"] == "fixed" for g in rope["guides"]), "expected fixed eyes")
    require([bodies[g["body"]]["position_m"] for g in rope["guides"]] == positions,
            "draw order or coordinates differ")
    masses = node_rope_masses(pieces)
    guide_ids = {g["body"] for g in rope["guides"]}
    source_segment = -1
    for n, p in zip(nodes[:-1], pieces, strict=True):
        if n.get("body") not in guide_ids:
            source_segment += 1
        require(p["source_segment"] == source_segment, "wrong source material segment")
    require(source_segment + 1 == inp["ropeSegments"], "material segment count differs from JS")
    joints = [(n, kg) for n, kg in zip(states, masses) if n.get("id") not in guide_ids]
    for (n, kg), old in zip(joints, run["initialRopeBodies"], strict=True):
        require(n["velocity_m_s"] == old["velocity"] and n["position_m"] == old["position"], "moved JS rope node")
        close(kg + n.get("bare_mass_kg", 0), old["mass_kg"], 2e-15, "nodal mass (kg)")
    for n, kg in zip(states, masses):
        if n.get("id") in guide_ids:
            close(kg, 0, 0, "eye rope mass (kg)")
    # Independent reference for the geometry, material coordinates and signed
    # loads. The archived CSV records both sides of each draw before integration.
    r = [p["rest_length_m"] for p in pieces]
    contour = [math.dist(a["position_m"], b["position_m"]) for a, b in zip(states, states[1:])]
    close(sum(contour), float(channels["rope_length_m"]), 1e-12, "initial contour (m)")
    k_eq = rope["material"]["equilibrium_fraction"] / rope["material"]["compliance_per_N"]
    forces = [k_eq * ((l - l0) / l0) for l, l0 in zip(contour, r)]
    close(forces[0], float(channels["belayer_span_N"]), 1e-8, "belayer force (N)")
    close(forces[-1], float(channels["climber_span_N"]), 1e-8, "climber force (N)")
    for g, guide in enumerate(rope["guides"], 1):
        i = nodes.index({"body": guide["body"]})
        close(math.fsum(r[:i]), float(channels[f"draw{g}_material_m"]), 1e-12, "guide coordinate (m)")
        for side, force in [("incoming", forces[i-1]), ("outgoing", forces[i])]:
            close(force, float(channels[f"draw{g}_{side}_N"]), 1e-8, f"draw {g} {side} force (N)")
    tip_mass = bodies["tip"]["bare_mass_kg"] if case == "free-ends" else 0
    print(f"JS archive: {len(joints)} material nodes, {len(guide_ids)} guide vertices, "
          f"{len(pieces)} elastic intervals, {math.fsum(masses) + tip_mass:.12f} kg of rope")
    print(f"Contour {math.fsum(contour):.12f} m, rest {math.fsum(r):.12f} m, "
          f"initial signed end force {forces[-1]:.9f} N")


def check_native(scene, channels):
    rope = scene["rope"]
    mesh = rope["mesh"]
    bodies = {b["id"]: b for b in scene["bodies"]}
    states = [bodies[n["body"]] if "body" in n else n for n in mesh["nodes"]]
    masses = node_rope_masses(mesh["pieces"])
    report = [line.split() for line in native_start(scene).splitlines()]
    def rows(kind):
        return (row[1:] for row in report if row[0] == kind)
    for row, g in zip(rows("sling"), (g for g in rope["guides"] if "sling" in g), strict=True):
        require(row[0] == g["body"] and list(map(float, row[1:4])) == g["sling"]["bolt_position_m"],
                "native sling endpoints differ")
        close(float(row[4]), g["sling"]["length_m"], 1e-13, "native sling length")
    clock, = rows("clock")
    run = scene["run"]
    require(list(map(float, clock)) == [run[k] for k in ("step_s", "duration_s", "capture_interval_s", "force_average_s")],
            "native timing settings differ")
    gravity, = rows("gravity")
    require(list(map(float, gravity)) == scene["gravity_m_s2"], "native gravity differs")
    for row, plane in zip(rows("plane"), scene["planes"], strict=True):
        *normal, offset = map(float, row)
        close(math.dist(normal, plane["normal"]), 0, 1e-14, "native plane normal")
        close(offset, plane["offset_m"], 1e-14, "native plane offset (m)")
    for row, n, kg in zip(rows("node"), states, masses, strict=True):
        require(row[0] == n.get("id", "-"), "wrong Rust attachment")
        *kinematics, rope_mass, body_mass = map(float, row[1:])
        require(kinematics == [*n["position_m"], *n["velocity_m_s"]], "Rust node position or velocity differs")
        close(rope_mass, kg, 2e-15, "Rust nodal rope mass (kg)")
        expected = 0 if n.get("motion") == "fixed" else kg + n.get("bare_mass_kg", 0)
        close(body_mass, expected, 2e-15, "Rust inertial mass (kg)")
    forces = []
    for i, (row, p) in enumerate(zip(rows("piece"), mesh["pieces"], strict=True)):
        rest, mass, memory, force = map(float, row)
        require(rest == p["rest_length_m"], "Rust piece changed its unloaded length")
        close(mass, sum(p["end_mass_kg"]), 2e-15, "Rust piece mass (kg)")
        l = math.dist(states[i]["position_m"], states[i+1]["position_m"])
        strain = (l - rest) / rest
        close(memory, strain, 1e-13, "Rust Maxwell dashpot strain")
        law = rope["material"]
        close(force, law["equilibrium_fraction"] / law["compliance_per_N"] * strain, 1e-8, "SLS load (N)")
        forces.append(force)
    archived_errors = [abs(forces[i] - float(channels[col])) for i, col
                       in [(0, "belayer_span_N"), (-1, "climber_span_N")]]
    for j, (row, g) in enumerate(zip(rows("guide"), rope["guides"], strict=True), 1):
        require(row[0] == g["body"], "wrong Rust eye")
        paid, speed, *reaction = map(float, row[1:])
        require(paid == speed == 0, "Rust guide started with non-zero passage")
        i = mesh["nodes"].index({"body": g["body"]})
        for axis, f in zip("xyz", reaction, strict=True):
            archived_errors.append(abs(f - float(channels[f"draw{j}_rope_F{axis}_N"])))
        for side, force in [("incoming", forces[i-1]), ("outgoing", forces[i])]:
            archived_errors.append(abs(force - float(channels[f"draw{j}_{side}_N"])))
    close(max(archived_errors), 0.0, 1e-8, "largest Rust vs archived signed load/component difference (N)")
    print(f"Rust world: all positions, velocities, masses, lengths and Maxwell strains verified; "
          f"largest archived load difference {max(archived_errors):.3g} N")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("case", choices=CASES, nargs="?", default="default-fall")
    parser.add_argument("--regenerate", action="store_true", help="rebuild and verify the tracked scenario")
    args = parser.parse_args()
    raw, frame, channels = archive_inputs(args.case)
    version = 3 if args.case == "free-ends" else 2 if json.loads(raw)["resolvedInput"]["drawSlings"] else 1
    scenario_path = HERE / f"{args.case}.v{version}.json"
    if args.regenerate:
        result = subprocess.run(["node", "--preserve-symlinks", "--preserve-symlinks-main",
                                 str(HERE / "from-sls-archive.cjs")],
                                input=raw, stdout=subprocess.PIPE, check=True, cwd=ROOT)
        candidate = json.loads(result.stdout)
        validate(candidate)
        check_archive(candidate, raw, frame, channels)
        check_native(candidate, channels)
        scenario_path.write_bytes(result.stdout.replace(b"\r\n", b"\n"))
    else:
        scene = load(scenario_path)
        check_archive(scene, raw, frame, channels)
        check_native(scene, channels)


if __name__ == "__main__":
    main()
