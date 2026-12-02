"""Illustrate the displacement error using the analytic free-fall speed at each step boundary."""

from pathlib import Path

from latexplot import LatexPlot


def main():
    g = 9.807  # m/s², magnitude of gravitational acceleration
    step_s = 0.25
    times, speeds = [], []
    for step in range(1, 5):
        end = step * step_s
        times.extend([end - step_s, end])
        speeds.extend([g * end, g * end])

    plot = LatexPlot()
    plot.plot([0, 1], [0, g], linewidth=1.2)
    plot.plot(times, speeds, linestyle="--", linewidth=1.2)
    plot.xlabel("Time (s)")
    plot.ylabel("Downward speed (m/s)")
    plot.xlim(0, 1)
    plot.ylim(0, 10)
    plot.tex_xticks([0.25, 0.5, 0.75, 1])
    plot.tex_yticks([5, 10])
    plot.tex_width(10)
    plot.tex_height(2.6)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(Path(__file__).with_name("free-fall-step.tex")))
    plot.show_tex()


if __name__ == "__main__":
    main()
