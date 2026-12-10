"""Reproduce the force estimates for the handbook's slung-carabiner equilibrium."""
from pathlib import Path

from latexplot import LatexPlot


def main():
    # Two fixed directions at the equilibrium point. Each visit calculates
    # how much of the applied load its constraint must still balance (N).
    sling, wall = [0.0], [0.0]
    for _ in range(10):
        sling.append(max(0.0, 0.6 * (27.0 - wall[-1]) + 0.8 * 20.0))
        wall.append(max(0.0, 27.0 - 0.6 * sling[-1]))

    plot = LatexPlot()
    sweeps = list(range(len(sling)))
    plot.plot(sweeps, sling, color="sectionblue", linewidth=1.2, label="Sling")
    plot.plot(sweeps, wall, color="tumOrange", linestyle="--", linewidth=1.2, label="Wall")
    plot.xlabel("Completed sweeps")
    plot.ylabel("Force estimate (N)")
    plot.xlim(0, 10)
    plot.ylim(0, 35)
    plot.tex_xticks([0, 2, 4, 6, 8, 10])
    plot.tex_yticks([0, 10, 20, 30])
    plot.tex_width(10)
    plot.tex_height(3.4)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(Path(__file__).with_name("coupled-constraints.tex")))
    plot.show_tex()


if __name__ == "__main__":
    main()
