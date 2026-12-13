"""Plot the material coordinates of the three eyes inside their initial JS segments."""
import json
from pathlib import Path

from latexplot import LatexPlot

HERE = Path(__file__).resolve().parent


def main():
    scenario = json.loads((HERE.parents[2] / "scenarios/default-fall.v1.json").read_text(encoding="utf-8"))
    rope = scenario["rope"]
    mesh = rope["mesh"]
    ends, eyes = [], []
    for guide in rope["guides"]:
        i = mesh["nodes"].index({"body": guide["body"]})
        left, right = mesh["pieces"][i-1:i+1]
        assert left["source_segment"] == right["source_segment"]
        a = 1000 * left["rest_length_m"]
        ends.append(a + 1000 * right["rest_length_m"])
        eyes.append(a)
    plot = LatexPlot()
    for j, (end, eye) in enumerate(zip(ends, eyes), 1):
        plot.plot([0, end], [j, j], color="black", marker="o", linewidth=1.1)
        plot.scatter([eye], [j], marker="D", color="sectionblue", tex_markersize=5)
    plot.xlabel("$s$ (mm)")
    plot.ylabel("Draw")
    plot.xlim(-3, 92)
    plot.ylim(0.5, 3.5)
    plot.tex_xticks([0, 20, 40, 60, 80])
    plot.tex_yticks([1, 2, 3])
    plot.tex_axes_at_lower_bounds()
    plot.tex_width(10)
    plot.tex_height(2.4)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(HERE / "resolved-mesh.tex"))
    plot.show_tex()


if __name__ == "__main__":
    main()
