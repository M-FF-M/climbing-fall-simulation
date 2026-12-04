"""Render five top-down views from a tabletop JS replay with identical axes."""
import argparse
import json
from pathlib import Path
import zipfile

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.ticker import MultipleLocator


HERE = Path(__file__).resolve().parent


def render(case):
    with zipfile.ZipFile(HERE.parent / f"{case}.zip") as archive:
        run = json.loads(archive.read(f"{case}-run.json"))
        frames = json.loads(archive.read(f"{case}-replay.json"))["result"]
    random_offsets = case == "tabletop-random"
    output = HERE / "random" if random_offsets else HERE
    output.mkdir(exist_ok=True)

    for time in run["tabletop"]["imageTimes_s"]:
        frame = frames[round(time * run["captureHz"])]
        assert abs(frame["time"] - time) < 1e-12
        rope = next(body for body in frame["bodies"] if body["type"] == "rope")
        # Connect the actual joints with straight edges, as in the solver.
        points = rope["visibleState"]["segmentPositions"]
        x = [100 * p[0] for p in points]
        z = [100 * p[2] for p in points]
        span = x[-1] - x[0]
        travel = round(100 * run["tabletop"]["initialSpan_m"] - span)

        fig, ax = plt.subplots(figsize=(8, 3.2))
        fig.subplots_adjust(left=.09, right=.985, bottom=.22, top=.77)
        title = f"{travel} cm push" + (" · random offsets" if random_offsets else "")
        fig.text(.09, .90, title, size=16, weight="bold", color="#163846")
        fig.text(.985, .91, f"{time:.2f} s   /   {span:.0f} cm between ends",
                 ha="right", size=11, color="#3d5561")
        ax.axhline(0, color="#9bafb4", ls="--", lw=.85)
        ax.plot(x, z, ".-", color="#126879", ms=3, lw=2, solid_capstyle="round")
        ax.plot(x[0], z[0], "s", color="#283948", ms=6, label="Fixed end")
        ax.plot(x[-1], z[-1], "o", color="#bd512e", ms=7, label="Pushed end")
        ax.set(xlim=(-5, 85), ylim=(-5, 16), xlabel="Along the push axis, x (cm)",
               ylabel="Sideways, z (cm)", aspect="equal")
        ax.xaxis.set_major_locator(MultipleLocator(10))
        ax.yaxis.set_major_locator(MultipleLocator(5))
        ax.set_axisbelow(True)
        ax.grid(color="#e0e7e8", lw=.7)
        ax.spines[["top", "right"]].set_visible(False)
        ax.legend(loc="upper right", ncol=2, frameon=False, fontsize=8,
                  columnspacing=1, handlelength=1, borderaxespad=.25)
        fig.savefig(output / f"push-{travel:02d}-cm.png", dpi=160)
        plt.close(fig)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("case", nargs="?", choices=("tabletop", "tabletop-random"), default="tabletop")
    render(parser.parse_args().case)
