"""Reproduce the two frozen-drift curves and check Rust arrival times by bisection."""
import csv
import io
from pathlib import Path
import subprocess

from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent


def travel_curve(row):
    """Integrate frozen tangential loads in physical seconds, independently of the Rust inverse."""
    speed = row["speed_m_s"]
    mass_stretch = row["mass_kg"] * row["mean_stretch"]
    drive, drag = row["drive_n"], row["drag_n"]
    brake = (drive - drag) / mass_stretch
    reverse = (drive + drag) / mass_stretch
    stop = -speed / brake if brake < 0 else float("inf")

    def displacement(t):
        before = min(t, stop)
        return speed * before + 0.5 * brake * before**2 + 0.5 * reverse * (t - before)**2

    return displacement, min(stop, row["window_s"])


def main():
    command = ["cargo", "run", "--release", "--locked", "--offline", "--quiet",
               "-p", "fall-core", "--example", "rope_end_arrival"]
    run = subprocess.run(command, cwd=HERE.parents[2], check=True, capture_output=True, text=True)
    groups = {"coast": [], "reverse": []}
    for data in csv.DictReader(io.StringIO(run.stdout)):
        name = data.pop("case")
        groups[name].append({k: float(v) if v else None for k, v in data.items()})

    figure = LatexPlot()
    tail = 3.0 / 128.0
    figure.plot([0, 31.25], [1000 * tail] * 2, color="gray", linestyle=":", linewidth=0.8)
    for name, rows in groups.items():
        assert len(rows) == 40
        times, lengths, errors = [], [], []
        for i, row in enumerate(rows, start=1):
            curve, peak_time = travel_curve(row)
            distance, hit = row["tail_m"], row["arrival_s"]
            if distance > curve(peak_time):
                assert hit is None
                continue
            assert hit is not None
            if distance == curve(peak_time):
                expected = peak_time  # a double root can round to the peak on both sides
            else:
                lo, hi = 0.0, peak_time
                for _ in range(60):
                    mid = (lo + hi) / 2
                    if curve(mid) < distance:
                        lo = mid
                    else:
                        hi = mid
                expected = (lo + hi) / 2
            errors.append(abs(expected - hit))
            if i % 8 == 0:
                times.append(1000 * hit)
                lengths.append(1000 * distance)
            if distance == tail:
                print(f"{name}, {1000 * tail:.4f} mm tail: {1000 * hit:.6f} ms, "
                      f"outward speed {row['arrival_speed_m_s']:.6f} m/s")
        assert len(errors) == (40 if name == "coast" else 32) and max(errors) < 1e-14
        print(f"{name}: {len(errors)} arrivals in {len(rows)} forecasts, "
              f"largest time difference {max(errors):.2e} s")
        curve, _ = travel_curve(rows[0])
        # Show the coasting line up to the longest tail actually tested.
        end = rows[-1]["arrival_s"] if name == "coast" else rows[0]["window_s"]
        ts = [end * i / 256 for i in range(257)]
        color = "tumOrange" if name == "coast" else "sectionblue"
        figure.plot([1000 * t for t in ts], [1000 * curve(t) for t in ts],
                    color=color, linestyle="--" if name == "coast" else "-", linewidth=1.1)
        figure.scatter(times, lengths, color=color, marker="o", tex_markersize=3.0)

    figure.xlabel("$t$ (ms)")
    figure.ylabel("Feed (mm)")
    figure.xlim(0, 32)
    figure.ylim(0, 42)
    figure.tex_xticks([0, 5, 10, 15, 20, 25, 30])
    figure.tex_yticks([0, 10, 20, 30, 40])
    figure.tex_axes_at_lower_bounds()
    figure.tex_width(10.2)
    figure.tex_height(3.7)
    figure.tex_code_length(1)
    figure.tex_save_to_file(str(HERE / "rope-end-arrival.tex"))
    figure.show_tex()


if __name__ == "__main__":
    main()
