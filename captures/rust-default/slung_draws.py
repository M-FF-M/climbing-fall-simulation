"""Inputs and legacy playback bodies for the three moving guides."""
import json
import math
from pathlib import Path


SLING_LENGTH = 0.20  # metres, as in JavaScript's ClimbingFallWorld
CARABINER_MASS = 0.04  # kg, excluding rope carried at the guide
FIT_PATH = Path(__file__).with_name("synthetic-sls-power-law-fit.json")


def setup(scene):
    """Keep the resolved bolts and place each eye vertically below its bolt on this overhang."""
    assert scene["wallAngle"] >= 0
    eyes = []
    for x, y, z in scene["boltPositions"]:
        eye_y = y - SLING_LENGTH
        # At some heights subtraction rounds the span a fraction of an ulp
        # beyond 20 cm. Start just inside the inextensible constraint.
        if y - eye_y > SLING_LENGTH:
            eye_y = math.nextafter(eye_y, y)
        eyes.append([x, eye_y, z])
    route = [scene["belayerPosition"], *eyes, scene["climberPosition"]]
    rest = sum(math.dist(a, b) for a, b in zip(route, route[1:])) + scene["slack"]
    fit = json.loads(FIT_PATH.read_text(encoding="utf-8"))
    material = fit["material"]
    extra = [material[k] for k in ("K_N", "p", "Kr0_N", "Kr1_N", "tau_s", "b_s")]
    extra.extend([fit["softening_threshold_in_80kg_test_weights"], SLING_LENGTH, CARABINER_MASS])
    for bolt in scene["boltPositions"]:
        extra.extend(bolt)
    return route, rest, extra, fit


def insert_hardware(bodies, rows):
    """Interleave eye, bolt and sling in the order used by the legacy view."""
    eyes = bodies[2:]
    del bodies[2:]
    for i, (eye, (shape, tension, impulse, rope_force)) in enumerate(zip(eyes, rows, strict=True), 1):
        eye["forces"]["ropeForce_N"] = rope_force
        bolt = {"type": "point mass", "id": f"bolt [{i}]", "name": "bolt",
                "visibleState": {"position": shape[0], "color": "rgb(153, 153, 153)", "radius": 0.04}}
        sling = {"type": "rope", "id": f"sling [{i}]", "name": f"sling {i}",
                 "visibleState": {"segmentPositions": shape, "elongation": 0.0, "radius": 0.015,
                                  "thickness": 0.03, "color": "rgb(102, 102, 102)"},
                 "forces": {"current": tension, "impulseOnBolt_Ns": impulse}}
        bodies.extend([eye, bolt, sling])


def check_frame(hardware, bolts, dt):
    """Audit the pins, link shape and unilateral load at each captured time."""
    assert len(hardware) == 3 * len(bolts)
    for i, fixed in enumerate(bolts):
        eye, bolt, sling = hardware[3*i:3*i+3]
        shape = sling["visibleState"]["segmentPositions"]
        assert shape[0] == bolt["visibleState"]["position"] == fixed
        assert shape[-1] == eye["visibleState"]["position"] and len(shape) > 2
        separation = math.dist(shape[0], shape[-1])
        assert separation <= SLING_LENGTH + 1e-9
        link = SLING_LENGTH / (len(shape) - 1)
        assert all(abs(math.dist(a, b) - link) <= 2e-5 * link for a, b in zip(shape, shape[1:]))
        load = sling["forces"]["current"]
        impulse = math.hypot(*sling["forces"]["impulseOnBolt_Ns"])
        # A step can include several impulses in different directions. Their
        # vector sum is bounded by the sum of magnitudes reported as mean tension.
        assert load >= 0 and impulse <= load * dt + 1e-12
        if separation < SLING_LENGTH - 1e-8:
            assert load == 0
