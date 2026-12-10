"""Plot the signed 3D force law at two frozen retarded strains."""

import json
from pathlib import Path

from latexplot import LatexPlot


def main():
    here = Path(__file__).resolve().parent
    with (here.parents[2] / "baselines/js-sls/ratings.json").open() as source:
        compliance = json.load(source)["compliance_per_N"]
    kc = 0.6 / compliance  # relaxed stiffness of the JS comparison rope, N
    plot = LatexPlot()
    plot.plot([-2, 0], [-0.02 * kc, 0], label="Compression", color="black", linewidth=1.5)
    elongation_pct = [i / 10 for i in range(61)]
    for z, color, style in [(0.0, "sectionblue", "-"), (0.02, "tumOrange", "--")]:
        # Same illustrative tensile coefficients as the Rust force and energy check.
        force_n = [8_000 * max(e / 100 - z, 0.0) ** 1.25 for e in elongation_pct]
        plot.plot(elongation_pct, force_n, label=rf"$z={100 * z:.0f}\%$",
                  color=color, linestyle=style, linewidth=1.3)
    plot.xlabel(r"Piece strain (\%)")
    plot.ylabel("Axial force (N)")
    plot.xlim(-2, 6)
    plot.ylim(-160, 250)
    plot.tex_axes_at_lower_bounds()
    plot.tex_xticks([-2, -1, 0, 1, 2, 3, 4, 5, 6])
    plot.tex_yticks([-150, -75, 0, 75, 150, 225])
    plot.tex_width(10.5)
    plot.tex_height(3.8)
    plot.legend(loc="upper left")
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(here / "axial-compression.tex"))
    plot.show_tex()


if __name__ == "__main__":
    main()
