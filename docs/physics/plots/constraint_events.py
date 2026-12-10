"""Reproduce the landing-time figure for the 0.8125 m, 8 m/s² drop."""
from math import sqrt
from pathlib import Path

from latexplot import LatexPlot


def main():
    height, gravity = 0.8125, 8.0
    steps = [1/64, 1/32, 1/16, 1/8]
    arrivals, endpoints = [], []
    for h in steps:
        # Velocity-first Euler holds the new downward speed g k h over drift k.
        gap, k = height, 1
        while gap > gravity*k*h*h:
            gap -= gravity*k*h*h
            k += 1
        arrivals.append(1000*((k-1)*h + gap/(gravity*k*h)))
        endpoints.append(1000*k*h)
    ms = [1000*h for h in steps]
    exact = 1000*sqrt(2*height/gravity)
    plot = LatexPlot()
    plot.plot([0, 125], [exact, exact], color="black", linewidth=.7, linestyle="--")
    for data, color in [(arrivals, "sectionblue"), (endpoints, "tumOrange")]:
        plot.plot(ms, data, color=color, linewidth=1)
        plot.scatter(ms, data, color=color, marker="o")
    plot.xlabel("Step (ms)")
    plot.ylabel("Arrival time (ms)")
    plot.xlim(0, 125)
    plot.ylim(375, 510)
    plot.tex_axes_at_lower_bounds()
    plot.tex_xticks([0, 25, 50, 75, 100, 125])
    plot.tex_yticks([380, 410, 440, 470, 500])
    plot.tex_width(10)
    plot.tex_height(3.3)
    plot.tex_code_length(1)
    plot.tex_save_to_file(str(Path(__file__).with_name("constraint-events.tex")))
    plot.show_tex()


if __name__ == "__main__":
    main()
