"""Draw the first catch and rebound for two full fits to the Boa ratings."""
import csv
from pathlib import Path
from statistics import mean
import sys

from default_comparison import panel

HERE = Path(__file__).resolve().parent
STUDY = HERE.parents[2] / "measurements/drop_fit/exponents"
sys.path.insert(0, str(STUDY))
from histories import TIME, replay
from reference import build


def records(name):
    with (STUDY / (name + ".csv")).open(newline="", encoding="utf-8") as src:
        return list(csv.DictReader(src))


def table(name, rows):
    lines = [" & ".join(row) + r" \\" for row in rows]
    (HERE / f"power-choice-{name}.tex").write_text("\n".join(lines) + "\n", encoding="ascii", newline="\n")


def tables():
    rows = []
    for r in records("boa"):
        if r["step_us"] != "50" or float(r["p"]) not in (1.25, 1.35, 1.40, 1.50):
            continue
        assert r["status"] in ("Matched", "DynamicMatch")
        error = float(r["static_error_pp"])
        rows.append([f"{float(r['p']):.2f}", f"{float(r['K_N'])/1000:.2f}", f"{float(r['Kr0_N'])/1000:.2f}",
                     f"{float(r['tau_s']):.2f}", f"{float(r['static_pct']):.3f}",
                     f"${error:.3f}$" if abs(error) >= 0.0005 else "0.000"])
    assert len(rows) == 4
    table("ratings", rows)

    scores = records("held-out")
    rows = []
    for p in (1.10, 1.25, 1.40, 1.50):
        group = [r for r in scores if float(r["p"]) == p]
        assert len(group) == 4 and all(r["status"] == "Matched" for r in group)
        def mae(key):
            return mean(abs(float(r[key])) for r in group)
        tail = mean(abs(float(r["tail_model_cm"]) - float(r["tail_obs_cm"])) for r in group)
        rows.append([f"{p:.2f}", f"{mae('first_force_rms_kN'):.3f}", f"{mae('apex_error_cm'):.2f}",
                     f"{mae('peak2_error_kN'):.3f}", f"{mae('equilibrium_error_cm'):.2f}", f"{tail:.2f}"])
    table("scores", rows)


def main():
    build()
    tables()
    # Read the fitted coefficients. Recompute the entire history with the
    # actual shortening rule enabled, including the first unloading branch.
    fits = {float(r["p"]): r for r in records("boa-replays") if r["status"] == "Matched"}
    traces = {}
    for power, label in ((1.40, "lower"), (1.50, "higher")):
        row = fits[power]
        material = {k: float(row[k]) for k in ("K_N", "Kr0_N", "Kr1_N", "tau_s", "b_s", "p")}
        traces[label] = replay(material)
    rows = []
    for i, t in enumerate(TIME):
        row = {"time_s": t}
        for label, trace in traces.items():
            row[label + "_force"] = trace["tension_n"][i]
            row[label + "_height"] = trace["height_m"][i]
        rows.append(row)

    def plot(name, channel, times, ticks, bounds):
        force = channel == "force"
        panel(rows, name, [channel], times, ticks, bounds,
              "Tension (kN)" if force else "Height (m)", scale=0.001 if force else 1,
              prefix="power-choice", series=("lower", "higher"))

    plot("first", "force", [0, 0.1, 0.2, 0.3, 0.4], [0, 2, 4, 6, 8], (0, 9.2))
    plot("motion", "height", [0, 1, 2, 3], [-3.5, -3, -2.5, -2], (-3.6, -2))
    plot("apex", "height", [0.65, 0.7, 0.75, 0.8, 0.85], [-2.18, -2.14, -2.1], (-2.2, -2.1))
    plot("second", "force", [1.25, 1.28, 1.31, 1.34], [2.7, 2.9, 3.1, 3.3, 3.5], (2.7, 3.5))


if __name__ == "__main__":
    main()
