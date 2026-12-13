"""Use the published IFT drop 4 two-catch fit in a resolved 3D scenario."""
import csv
import json
from pathlib import Path
import re
from scenario import load, validate

ROOT = Path(__file__).resolve().parents[1]
FIT_TABLE = "docs/physics/rope-models/two-catches.csv"


def specimen_fit():
    with (ROOT / FIT_TABLE).open(encoding="utf-8", newline="") as src:
        row, = (r for r in csv.DictReader(src) if
                (r["drop"], r["law"], r["fit_window"]) == ("4", "power", "two catches"))
    k, kr, ratio, p, tau, b = (float(row[key]) for key in ("k", "k2", "ratio", "p", "tau", "b"))
    return {"source": FIT_TABLE, "drop": 4, "fit_window": row["fit_window"],
            "model": "power-law with delayed recovery",
            "material": {"K_N": 1000*k, "p": p, "Kr0_N": 1000*kr, "Kr1_N": 1000*kr*ratio,
                         "tau_s": tau, "b_s": b}, "softening_threshold_in_80kg_test_weights": 2.0}


def set_spatial_bending(scene):
    # Neither coefficient was identified from axial drop tests. Use the same
    # finite guide bearing and centreline rigidity as the E5 bending replay.
    scene["rope"]["material"]["flexural_rigidity_N_m2"] = 0.0004
    scene["rope"]["guide_contact_length_m"] = 0.02


def resolved_norm_fall():
    """Reproduce the E9 release using the public version 4 material fields."""
    scene = load(ROOT / "scenarios/uiaa-fall.v1.json")
    set_spatial_bending(scene)
    fit = specimen_fit()
    scene.update(version=4, id="ift-drop4", source={
        "release": "scenarios/uiaa-fall.v1.json", "material_fit": fit["source"],
        "drop": fit["drop"], "fit_window": fit["fit_window"],
    })
    material = scene["rope"]["material"]
    scene["rope"]["material"] = {
        "model": "fitted-power-law", "model_version": 1, "initial_memory": "recovered",
        **fit["material"], **{key: material[key] for key in
                              ("axial_damping_N_s", "transverse_damping_N_s", "flexural_rigidity_N_m2")},
    }
    validate(scene)
    return scene


if __name__ == "__main__":
    # Keep each coordinate vector or mass pair on one line, as in the
    # archived releases. UTF-8 and LF keep the bytes reproducible.
    output = ROOT / "scenarios/ift-drop4.v4.json"
    content = json.dumps(resolved_norm_fall(), indent=2, allow_nan=False)
    content = re.sub(r"\[\s*([-0-9.eE+,\s]+?)\s*\]",
                     lambda match: "[" + " ".join(match[1].split()) + "]", content)
    output.write_bytes((content + "\n").encode("utf-8"))
