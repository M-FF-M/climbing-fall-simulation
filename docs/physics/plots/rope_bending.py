"""Reproduce the analytic three-point bending curves on handbook page 33."""

from pathlib import Path

from latexplot import LatexPlot


def main():
    span_m = 0.10
    reference = 0.0004  # N m², Sabater et al. (2026), section 3
    displacement_mm = [0.0, 2.0]
    plot = LatexPlot()
    for factor, color, style, label in [
        (0.5, "black", ":", r"$B/2$"),
        (1.0, "sectionblue", "-", r"$B$ (reference)"),
        (2.0, "tumOrange", "--", r"$2B$"),
    ]:
        # 48B/L³ gives N/m, numerically also mN/mm.
        force_mn = [48 * factor * reference * d / span_m**3 for d in displacement_mm]
        plot.plot(displacement_mm, force_mn, label=label, color=color,
                  linestyle=style, linewidth=1.3)
    plot.xlabel(r"$\delta$ (mm)")
    plot.ylabel(r"$F$ (mN)")
    plot.xlim(0, 2)
    plot.ylim(0, 80)
    plot.tex_xticks([0.5, 1, 1.5, 2])
    plot.tex_yticks([20, 40, 60, 80])
    plot.tex_width(9.4)
    plot.tex_height(3.3)
    plot.legend(loc="upper left")
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(Path(__file__).with_name("rope-bending.tex")))
    plot.show_tex()


if __name__ == "__main__":
    main()
