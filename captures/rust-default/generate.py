"""Reproduce the Rust default fall and serialize the frames for the existing UI."""
import argparse
import json
import math
from pathlib import Path
import subprocess
import zipfile

import slung_draws


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
FPS = 100
# Both replays use the same physics interval and initial 70 pieces so the
# effect of changing the mesh during the fall is visible on the same clock.
SUBSTEPS = 16


def legacy_frame(row, styles):
    time, points, vertices, rope, maxima, kinetic, potential, *hardware = row
    bodies = []
    # Native order follows the rope from the belayer to the climber or bare tip.
    # The UI expects that far endpoint first, then the belayer, draws and rope.
    last = len(points) - 1
    for source, style in zip([last, *range(last)], styles[:-1], strict=True):
        x, y, z, force, average, peak, speed, peak_speed, ke, pe = points[source]
        body = {**style, "visibleState": {**style["visibleState"], "position": [x, y, z]}}
        if hardware or source in (last, 0, last - 1):
            body.update(forces={"current": force, "average": average, "averageWindow": 0.05},
                        speed={"current": speed}, energy={"kinetic": ke, "potential": pe, "overall": ke + pe},
                        runningMaxima={"speed": peak_speed, "force": peak, "forceAvgWindow": 0.05})
        bodies.append(body)
    if hardware:
        slung_draws.insert_hardware(bodies, hardware[0])
    elongation, mean, _, climber, elastic = rope
    speed, peak, belayer_peak, climber_peak, relative = maxima
    style = styles[-1]
    bodies.append({
        **style, "visibleState": {**style["visibleState"], "segmentPositions": vertices, "elongation": elongation},
        "forces": {"current": mean, "climberStretching": climber},
        "runningMaxima": {"speed": speed, "force": peak, "climberStretching": climber_peak,
                          "belayerStretching": belayer_peak, "relativeElongation": relative},
        "energy": {"kinetic": kinetic, "potential": potential, "elastic": elastic,
                   "overall": kinetic + potential + elastic},
    })
    return {"time": time, "bodies": bodies}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--substeps", type=int, default=SUBSTEPS, help="steps per archived 10 µs interval")
    parser.add_argument("--output", type=Path, help="override the default filename for the selected replay")
    parser.add_argument("--guide-contact-length", type=float, metavar="METRES",
                        help="include bending at the eyes of the fitted-rope replay (E0 uses 0.02 m)")
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--remeshed", action="store_true",
                       help="export the default SLS replay with adaptive rope segments")
    modes.add_argument("--slung-power-law", action="store_true",
                       help="export the D15j fitted rope with three slung carabiners")
    modes.add_argument("--terminal-contact", type=Path, metavar="CSV",
                       help="refine the local time step near the first slung eye")
    modes.add_argument("--contact-window", type=Path, metavar="CSV",
                       help="compare accumulated eye impulses and both harness velocities at matched times")
    modes.add_argument("--mesh-trace", type=Path, metavar="CSV",
                       help="write the fixed-node reference measurements instead of the replay")
    modes.add_argument("--adaptive-mesh-trace", type=Path, metavar="CSV",
                       help="measure the same fall with automatic guide splits")
    modes.add_argument("--ordinary-mesh-trace", type=Path, metavar="CSV",
                       help="include ordinary merges and boundary redistribution")
    modes.add_argument("--forced-mesh-trace", type=Path, metavar="CSV",
                       help="also enable stability-triggered merges and report their energy changes")
    modes.add_argument("--mesh-edits", type=Path, metavar="CSV",
                       help="compare draw forces before and after end-of-step mesh edits")
    modes.add_argument("--guide-sides", type=Path, metavar="CSV",
                       help="record rest and chord lengths of the two pieces touching each eye")
    parser.add_argument("--trace-duration", type=float, metavar="SECONDS",
                        help="stop a diagnostic trace early, using the same initial conditions")
    parser.add_argument("--preview-seconds", type=float, metavar="SECONDS",
                        help="end a slung-draw preview on this 100 FPS frame and save it separately")
    args = parser.parse_args()
    contact_length = args.guide_contact_length
    if contact_length is not None and not (
        args.slung_power_law and math.isfinite(contact_length) and contact_length > 0
    ):
        parser.error("--guide-contact-length needs --slung-power-law and a positive finite length in metres")
    if args.substeps < 1:
        parser.error("--substeps must be positive")
    contact = args.terminal_contact or args.contact_window
    slung = args.slung_power_law or contact is not None
    trace = (contact or args.mesh_trace or args.adaptive_mesh_trace or args.ordinary_mesh_trace
             or args.forced_mesh_trace or args.mesh_edits or args.guide_sides)
    with zipfile.ZipFile(ROOT / "baselines/js-sls/default-fall.zip") as archive:
        run = json.loads(archive.read("default-fall-run.json"))
        if trace is None:
            first = json.loads(archive.read("default-fall-replay.json"))["result"][0]
    scene = run["resolvedInput"]
    law = scene["ropeSettings"]
    assert law["ropeModel"] == "sls" and not scene["drawSlings"] and len(scene["boltPositions"]) == 3
    dt = run["dt_s"] / args.substeps
    config = {**run["configuration"], "frame-rate": FPS, "physics-step-size": dt * 1000}
    duration = config["simulation-duration"]
    if args.preview_seconds is not None:
        end = args.preview_seconds
        if not (args.slung_power_law and 0 < end < duration
                and math.isclose(end * FPS, round(end * FPS), rel_tol=0, abs_tol=1e-10)):
            parser.error("--preview-seconds needs a slung-draw replay and an interior 100 FPS frame time")
        duration = config["simulation-duration"] = round(end * FPS) / FPS
    if args.trace_duration is not None:
        if contact:
            parser.error("contact diagnostics run to the measured length checkpoint")
        if trace is None or not 0 < args.trace_duration <= duration:
            parser.error("--trace-duration needs a trace and a positive duration within the archived fall")
        duration = args.trace_duration
    route = [scene["belayerPosition"], *scene["boltPositions"], scene["climberPosition"]]
    rest, extra = run["restLength_m"], []
    if slung:
        route, rest, extra, fit = slung_draws.setup(scene)
        config.update({"draw-slings": True, "rope-model": "rust-power-law",
                       "impact-force": fit["targets"]["impact_force_kN"],
                       "dynamic-elongation": fit["targets"]["dynamic_elongation_percent"],
                       "static-elongation": fit["targets"]["static_elongation_percent"]})
    values = [dt, duration, FPS, law["elasticityConstant"], law["weightPerMeter"],
              law["stretchDamping"], law["bendDamping"], scene["frictionCoefficient"],
              rest, scene["ropeSegments"], scene["wallAngle"], scene["belayerWallDistance"],
              scene["groundLevel"], scene["belayerMass"], scene["climberMass"]]
    for p in route:
        values.extend(p)
    values.extend(extra)
    if contact_length is not None:
        values.append(contact_length)
    command = ["cargo", "run", "--offline", "--locked", "--release", "--quiet",
               "-p", "fall-core", "--example", "default_replay"]
    if slung:
        command.extend(["--", "--slung-power-law"])
        if args.terminal_contact:
            command.append("--terminal-contact")
        elif args.contact_window:
            command.append("--contact-window")
    elif args.remeshed:
        command.extend(["--", "--remeshed"])
    elif trace is not None:
        flag = "--mesh-trace"
        if args.adaptive_mesh_trace:
            flag = "--adaptive-mesh-trace"
        elif args.ordinary_mesh_trace:
            flag = "--ordinary-mesh-trace"
        elif args.forced_mesh_trace:
            flag = "--forced-mesh-trace"
        elif args.mesh_edits:
            flag = "--mesh-edits"
        elif args.guide_sides:
            flag = "--guide-sides"
        command.extend(["--", flag])
    try:
        result = subprocess.run(command, cwd=ROOT, input=" ".join(map(str, values)),
                                text=True, stdout=subprocess.PIPE, check=True)
    except subprocess.CalledProcessError as error:
        if trace is not None and error.stdout:
            partial = trace.with_name(f"{trace.stem}.partial{trace.suffix}")
            partial.write_text(error.stdout, encoding="utf-8", newline="\n")
            print(f"Accepted samples before rejection: {partial}")
        raise
    if trace is not None:
        trace.write_text(result.stdout, encoding="utf-8", newline="\n")
        return
    # Copy only UI identifiers and drawing attributes. All coordinates, loads,
    # velocities, extrema and energies in the output come from the Rust driver.
    styles = [
        {**{k: body[k] for k in ("type", "id", "name")},
         "visibleState": {k: v for k, v in body["visibleState"].items() if k in ("color", "radius", "thickness")}}
        for body in first["bodies"]
    ]
    frames = [legacy_frame(json.loads(line), styles) for line in result.stdout.splitlines()]
    assert len(frames) == round(duration * FPS) + 1
    for i, frame in enumerate(frames):
        assert math.isclose(frame["time"], i / FPS, abs_tol=1e-14)
        climber, belayer, *hardware, rope = frame["bodies"]
        draws = [body for body in hardware if body["name"] == "quickdraw"]
        if args.slung_power_law:
            slung_draws.check_frame(hardware, scene["boltPositions"], dt)
        xyz = rope["visibleState"]["segmentPositions"]
        assert xyz[0] == belayer["visibleState"]["position"] and xyz[-1] == climber["visibleState"]["position"]
        # A clipped draw appears exactly once where the two strands join.
        # Its vertex index can move between frames as rope is split or merged.
        last_index = 0
        for draw, bolt in zip(draws, scene["boltPositions"], strict=True):
            eye = draw["visibleState"]["position"]
            if not args.slung_power_law:
                assert eye == bolt and xyz.count(eye) == 1
            # A tied harness can coincide with the outer eye at a seat. The
            # hardware must still occur exactly once inside the rope route.
            assert xyz[1:-1].count(eye) == 1
            index = xyz.index(eye, 1, len(xyz) - 1)
            assert last_index < index < len(xyz) - 1
            last_index = index
        if i == 0 or not (args.remeshed or args.slung_power_law):
            assert len(xyz) == scene["ropeSegments"] + 1
        if i == 0:
            assert [xyz[0], *(d["visibleState"]["position"] for d in draws), xyz[-1]] == route
        assert all(p[1] >= scene["groundLevel"] - 1e-10 for p in xyz)
        length = sum(math.dist(a, b) for a, b in zip(xyz, xyz[1:]))
        assert math.isclose(length - rest, rope["visibleState"]["elongation"], abs_tol=1e-8)
    filename = "default-fall-remeshed-100fps.json" if args.remeshed else "default-fall-100fps.json"
    saved = {"configuration": config, "result": frames}
    if args.slung_power_law:
        filename = "default-fall-slung-power-law-100fps.json"
        if args.preview_seconds is not None:
            filename = "default-fall-slung-power-law-preview-100fps.json"
        saved["rustCapture"] = {"materialFit": slung_draws.FIT_PATH.name, "material": fit["material"],
                                "ropeRestLength_m": rest, "carabinerMass_kg": slung_draws.CARABINER_MASS,
                                "slingLength_m": slung_draws.SLING_LENGTH,
                                "plannedDuration_s": run["configuration"]["simulation-duration"]}
        if contact_length is not None:
            saved["rustCapture"]["guideContactLength_m"] = contact_length
            filename = filename.replace("power-law", "power-law-guide-bending")
    output = args.output or HERE / filename
    data = json.dumps(saved, allow_nan=False, separators=(",", ":"))
    output.write_bytes((data + "\n").encode())
    print(f"{output.name}: {len(frames)} frames, {len(data) + 1:,} bytes")


if __name__ == "__main__":
    main()
