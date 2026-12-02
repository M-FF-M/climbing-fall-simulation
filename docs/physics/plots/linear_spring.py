"""Plot the analytic tensile law and the work stored at 12.5 cm extension."""

from pathlib import Path

from latexplot import LatexPlot


def main():
    stiffness = 8000.0  # N/m
    extension_cm = [-10.0, 0.0, 12.5, 20.0]
    tension_kn = [stiffness * max(cm / 100, 0.0) / 1000 for cm in extension_cm]

    plot = LatexPlot()
    plot.fill_between(extension_cm[1:3], tension_kn[1:3], alpha=0.25)
    plot.plot(extension_cm, tension_kn, linewidth=1.2)
    plot.xlabel(r"$\ell-\ell_0$ (cm)")
    plot.ylabel("Tension (kN)")
    plot.xlim(-10, 20)
    plot.ylim(0, 1.6)
    plot.tex_xticks([-10, -5, 5, 10, 15, 20])
    plot.tex_yticks([0.5, 1.0, 1.5])
    plot.tex_width(10)
    plot.tex_height(2.6)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(Path(__file__).with_name("linear-spring.tex")))
    plot.show_tex()


if __name__ == "__main__":
    main()
