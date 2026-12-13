"""Plot the node deflection and mass-weighted speed of the two held routes."""
import csv

from default_comparison import HERE, panel


def main():
    data = HERE.parents[2] / "scenarios/comparisons/settling"
    history = {}
    with (data / "history.csv").open(encoding="ascii", newline="") as stream:
        for r in csv.DictReader(stream):
            t = float(r["time_s"])
            sample = history.setdefault(t, {"time_s": t})
            for name in ("deflection_m", "rms_m_s"):
                sample[r["route"] + "_" + name] = float(r[name])

    # Holding the same supports in a standalone run must reproduce the
    # release geometry and residual motion in the full fall simulations.
    with (data / "summary.csv").open(encoding="ascii", newline="") as stream:
        for r in csv.DictReader(stream):
            sample = history[float(r["settle_s"])]
            for name in ("deflection_m", "rms_m_s"):
                assert sample[r["route"] + "_" + name] == float(r[name])
    ticks = [0, 0.125, 0.25, 0.375, 0.5]
    axes = dict(prefix="settling", series=("straight", "traverse"), xlabel="Hold time (s)")
    rows = list(history.values())
    panel(rows, "speed", ["rms_m_s"], ticks, [0, 1, 2, 3], (0, 3),
          "RMS speed (m/s)", **axes)
    panel(rows, "sag", ["deflection_m"], ticks, [0, 5, 10, 15], (0, 15),
          "Deflection (cm)", scale=100, **axes)


if __name__ == "__main__":
    main()
