"""Reproduce the two harness trajectories and the three sampled sling loads at 100 FPS."""
import argparse
import json
import math
from pathlib import Path

from latexplot import LatexPlot
from slung_replay import save

HERE = Path(__file__).resolve().parent
CAPTURES = HERE.parents[2] / "captures/rust-default"
REPLAY = CAPTURES / "default-fall-slung-power-law-100fps.json"


def read(path):
    replay = json.loads(path.read_bytes())
    fit = json.loads((CAPTURES / replay["rustCapture"]["materialFit"]).read_bytes())
    assert replay["rustCapture"]["material"] == fit["material"]
    frames = replay["result"]
    assert len(frames) == 401 and replay["configuration"]["frame-rate"] == 100
    assert all(abs(frame["time"] - i / 100) < 1e-14 for i, frame in enumerate(frames))
    return frames


def bodies(frames, name):
    return [next(b for b in f["bodies"] if b["name"] == name) for f in frames]


def positions(frames, name):
    return [b["visibleState"]["position"] for b in bodies(frames, name)]


def compare(frames, other):
    for name in ("climber", "belayer"):
        a, b = positions(frames, name), positions(other, name)
        assert a[0] == b[0]
        distance = [math.dist(p, q) for p, q in zip(a, b, strict=True)]
        vertical = [abs(p[1] - q[1]) for p, q in zip(a, b, strict=True)]
        print(f"{name}: max distance {max(distance):.6g} m at {distance.index(max(distance))/100:.2f} s, "
              f"max height difference {max(vertical):.6g} m")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--half-step", type=Path, help="compare two complete runs from release")
    args = parser.parse_args()
    frames = read(REPLAY)
    if args.half_step:
        compare(frames, read(args.half_step))
    times = [f["time"] for f in frames]
    heights = LatexPlot()
    for name, color in (("climber", "sectionblue"), ("belayer", "tumOrange")):
        y = [p[1] for p in positions(frames, name)]
        print(f"{name}: min/max {min(y):.6f}/{max(y):.6f} m, final {y[-1]:.6f} m")
        heights.plot(times, y, color=color, linewidth=1.1)
    save(heights, "slung-playback-heights.tex", "Height (m)", (0, 4), (0, 6.5),
         [0, 1, 2, 3, 4], [0, 2, 4, 6])

    forces = LatexPlot()
    upper = 0
    for i, (color, style) in enumerate((("black", ":"), ("tumOrange", "--"), ("sectionblue", "-")), 1):
        samples = [b["forces"]["current"] / 1000 for b in bodies(frames, f"sling {i}")]
        upper = max(upper, math.ceil(max(samples)))
        print(f"sling {i}: maximum sampled {max(samples):.6f} kN, "
              f"{samples.count(0.0)} frames with zero load")
        forces.plot(times, samples, color=color, linestyle=style, linewidth=1)
    save(forces, "slung-playback-loads.tex", "Sling load (kN)", (0, 4), (0, upper),
         [0, 1, 2, 3, 4], list(range(0, upper + 1, max(1, math.ceil(upper / 5)))))
