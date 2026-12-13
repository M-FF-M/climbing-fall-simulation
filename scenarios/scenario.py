"""Read a resolved single-rope scenario with explicit guides and end hardware."""
import json
import math
from pathlib import Path
import subprocess


def require(condition, message):
    if not condition:
        raise ValueError(message)


def number(x):
    return type(x) in (float, int) and math.isfinite(x)


def vector(v):
    return isinstance(v, list) and len(v) == 3 and all(number(x) for x in v)


def load(path):
    scene = json.loads(Path(path).read_text(encoding="utf-8"))
    validate(scene)
    return scene


def validate(scene):
    require(scene["format"] == "fall-scenario" and type(scene["version"]) is int and scene["version"] in (1, 2, 3, 4),
            "expected fall-scenario version 1 through 4")
    run = scene["run"]
    for field in ("step_s", "duration_s", "capture_interval_s", "force_average_s"):
        require(number(run[field]) and run[field] > 0, f"invalid run.{field}")
    require(vector(scene["gravity_m_s2"]), "invalid gravity")
    for plane in scene["planes"]:
        require(vector(plane["normal"]) and math.isclose(math.hypot(*plane["normal"]), 1.0, rel_tol=0, abs_tol=1e-12)
                and number(plane["offset_m"]), "plane needs a unit normal and signed offset")

    bodies = {b["id"]: b for b in scene["bodies"]}
    require(len(bodies) == len(scene["bodies"]), "duplicate body ID")
    for b in bodies.values():
        require(isinstance(b["id"], str) and b["id"] and b["id"] != "-" and len(b["id"].split()) == 1
                and b["id"] == b["id"].strip(), "body IDs must be single tokens")
        require(vector(b["position_m"]) and vector(b["velocity_m_s"]), "invalid body state")
        require((b["motion"] == "moving" and number(b["bare_mass_kg"]) and b["bare_mass_kg"] > 0) or
                (b["motion"] == "fixed" and b["bare_mass_kg"] == 0 and not any(b["velocity_m_s"])),
                "expected a positive moving mass or a stationary fixture")
    rope = scene["rope"]
    material = rope["material"]
    require(type(material["model_version"]) is int and material["model_version"] == 1, "unsupported material version")
    if material["model"] == "signed-sls":
        require(material["initial_memory"] == "equilibrated", "expected equilibrated SLS memory")
        require(number(material["equilibrium_fraction"]) and 0 <= material["equilibrium_fraction"] <= 1,
                "invalid equilibrium stiffness fraction")
        positive = ("compliance_per_N", "relaxation_s")
    else:
        require(scene["version"] >= 4 and material["model"] == "fitted-power-law", "unsupported axial law")
        require(material["initial_memory"] == "recovered", "expected recovered power-law memory")
        positive = ("K_N", "p", "Kr0_N", "Kr1_N", "tau_s")
        require(number(material["b_s"]) and material["b_s"] >= 0, "invalid shortening factor")
    for field in positive:
        require(number(material[field]) and material[field] > 0, f"invalid {field}")
    if material["model"] == "fitted-power-law":
        require(material["Kr1_N"] < material["Kr0_N"], "expected softening after first impact")
    for field in ("axial_damping_N_s", "transverse_damping_N_s", "flexural_rigidity_N_m2"):
        require(number(material[field]) and material[field] >= 0, f"invalid {field}")
    contact = rope["guide_contact_length_m"]
    require(contact is None or (number(contact) and contact > 0), "invalid guide bearing length")
    ends, guides = rope["ends"], rope["guides"]
    kinds = ("tied", "bare") if scene["version"] >= 3 else ("tied",)
    require(len(ends) == 2 and all(e["kind"] in kinds for e in ends), "invalid end hardware")
    for g in guides:
        require(g["initial_speed_m_s"] == 0 and number(g["static_mu"]) and number(g["kinetic_mu"])
                and 0 <= g["kinetic_mu"] <= g["static_mu"], "invalid guide friction or initial speed")
        if "sling" in g:
            mount = g["sling"]
            require(scene["version"] >= 2 and vector(mount["bolt_position_m"]) and number(mount["length_m"])
                    and mount["length_m"] > 0 and bodies[g["body"]]["motion"] == "moving"
                    and math.dist(bodies[g["body"]]["position_m"], mount["bolt_position_m"])
                    <= mount["length_m"] + 1e-13, "invalid mounted eye")
    route = [ends[0]["body"], *(g["body"] for g in guides), ends[1]["body"]]
    mesh = rope["mesh"]
    require(mesh["policy"] in ("adaptive", "fixed"), "unsupported guide mesh policy")
    nodes, pieces = mesh["nodes"], mesh["pieces"]
    require(len(nodes) >= 2 and len(nodes) == len(pieces) + 1, "mesh sizes disagree")
    require(nodes[0].get("body") == route[0] and nodes[-1].get("body") == route[-1]
            and [n["body"] for n in nodes if "body" in n] == route
            and set(route) == set(bodies) and len(set(route)) == len(route), "invalid attachment order")
    states = [bodies[n["body"]] if "body" in n else n for n in nodes]
    require(all(vector(n["position_m"]) and vector(n["velocity_m_s"]) for n in states), "invalid rope node")
    for p in pieces:
        require(number(p["rest_length_m"]) and p["rest_length_m"] > 0, "invalid piece length")
        shares = p["end_mass_kg"]
        require(len(shares) == 2 and all(number(kg) and kg >= 0 for kg in shares) and sum(shares) > 0,
                "invalid piece mass shares")
    masses = node_rope_masses(pieces)
    require(all("body" in n or kg > 0 for kg, n in zip(masses, nodes)), "massless moving rope node")
    for x in (mesh["nominal_piece_m"], rope["density_kg_m"], rope["rest_length_m"]):
        require(number(x) and x > 0, "invalid rope scale")
    rest = math.fsum(p["rest_length_m"] for p in pieces)
    contour = math.fsum(math.dist(a["position_m"], b["position_m"]) for a, b in zip(states, states[1:]))
    require(math.isclose(rest, rope["rest_length_m"], rel_tol=1e-12), "inconsistent rest lengths")
    tip_mass = sum(bodies[e["body"]]["bare_mass_kg"] for e in ends if e["kind"] == "bare")
    require(math.isclose(math.fsum(masses) + tip_mass, rest * rope["density_kg_m"], rel_tol=1e-12),
            "inconsistent rope mass including the bare tip")
    require(number(rope["slack_m"]) and math.isclose(rest - contour, rope["slack_m"], abs_tol=1e-12),
            "slack must equal unloaded length minus initial contour")


def node_rope_masses(pieces):
    """Accumulate each piece's two mass shares on its incident spatial nodes."""
    masses = [0.0] * (len(pieces) + 1)
    for i, p in enumerate(pieces):
        left, right = p["end_mass_kg"]
        masses[i] += left
        masses[i + 1] += right
    return masses


def native_input(scene, *, axial_fit=None):
    """Translate a validated scene to the native harness's private input stream.

    Run cadence travels with the world for the comparison host.
    The route boundaries come from attachment references in the ordered mesh.
    """
    rope = scene["rope"]
    mesh = rope["mesh"]
    nodes, pieces = mesh["nodes"], mesh["pieces"]
    bodies = {b["id"]: b for b in scene["bodies"]}
    boundaries = [i for i, n in enumerate(nodes) if "body" in n]
    run = scene["run"]
    # Version 4 adds a public material choice. The older harness already
    # accepts its coefficients and uses the version 3 geometry layout.
    fields = [f"fall-scenario-v{min(scene['version'], 3)}", run["step_s"], run["duration_s"], run["capture_interval_s"],
              run["force_average_s"], *scene["gravity_m_s2"], len(scene["planes"])]
    for plane in scene["planes"]:
        fields.extend([*plane["normal"], plane["offset_m"]])
    m = rope["material"]
    if axial_fit is None and m["model"] == "signed-sls":
        fields.extend([m["compliance_per_N"], m["equilibrium_fraction"], m["relaxation_s"]])
    else:
        # Older comparisons supply a fit separately from the SLS release.
        coeffs = m if axial_fit is None else axial_fit["material"]
        weights = 2.0 if axial_fit is None else axial_fit["softening_threshold_in_80kg_test_weights"]
        fields.extend(["fitted-power-law", *(coeffs[k] for k in ("K_N", "p", "Kr0_N", "Kr1_N", "tau_s", "b_s")),
                       weights])
    fields.extend([m["axial_damping_N_s"], m["transverse_damping_N_s"], m["flexural_rigidity_N_m2"],
                   mesh["nominal_piece_m"], mesh["policy"], rope["guide_contact_length_m"] or "free", len(boundaries)])
    for i in boundaries:
        b = bodies[nodes[i]["body"]]
        fields.extend([b["id"], b["motion"], b["bare_mass_kg"], *b["position_m"], *b["velocity_m_s"]])
    for start, stop in zip(boundaries, boundaries[1:]):
        fields.append(stop - start)
        for n in nodes[start+1:stop]:
            fields.extend([*n["position_m"], *n["velocity_m_s"]])
        for p in pieces[start:stop]:
            fields.extend([p["rest_length_m"], *p["end_mass_kg"]])
    if scene["version"] >= 3:
        fields.extend(e["kind"] for e in rope["ends"])
    for g in rope["guides"]:
        fields.extend([g["static_mu"], g["kinetic_mu"]])
        if scene["version"] >= 2:
            mount = g.get("sling")
            fields.extend(["sling", *mount["bolt_position_m"], mount["length_m"]] if mount else ["bare"])
    return " ".join(map(str, fields))


def native_start(scene):
    root = Path(__file__).resolve().parents[1]
    return subprocess.run(["cargo", "run", "--release", "--offline", "--locked", "--quiet",
                           "-p", "fall-core", "--example", "scenario_start"], cwd=root,
                          input=native_input(scene), text=True, stdout=subprocess.PIPE, check=True).stdout


if __name__ == "__main__":
    import argparse
    parser = argparse.ArgumentParser(description="Inspect a resolved scenario at time zero with the native Rust world")
    parser.add_argument("scenario", type=Path)
    print(native_start(load(parser.parse_args().scenario)), end="")
