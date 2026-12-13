# How a climbing rope catches a fall

[Read the ten-page companion](rope-physics.pdf) · [Full physics handbook](../physics.pdf) · [Rope-model comparison](../rope-models/rope-models.pdf)

The first six pages follow the power-law rope through a catch and compare predictions with the four IFT drops. The last four explain bending, carabiner friction, sling loads and a five-draw fall. The footer on each page gives the relevant handbook pages. The PDF links use relative paths, so keep the documents in their repository locations to follow them in a local PDF reader.

## Build the PDF

The repository includes all plot sources. With a standard TeX Live installation, run these commands from the repository root. The second pass resolves the bookmarks and page count.

```sh
cd docs/physics/companion
pdflatex -interaction=nonstopmode -halt-on-error rope-physics.tex
pdflatex -interaction=nonstopmode -halt-on-error rope-physics.tex
```

[The main file](rope-physics.tex) loads [the material model](material.tex), [the drop and the measurements](fall.tex) and [the route mechanics](route.tex). All diagrams and graphs are drawn directly in LaTeX with TikZ.

## Reproduce the examples

To regenerate the eight plots specific to this report, run the following command from the repository root. It needs Python 3.10 or later with NumPy 2, SciPy and Matplotlib, and Cargo with the workspace ready for an offline build. The shared [plot utility](../plots/latexplot.py) imports Matplotlib and writes TikZ paths.

```sh
python -B docs/physics/companion/make_plots.py
```

[The script](make_plots.py) reads the [ratings fit for IFT specimen 2](../plots/held-out-fits.csv) using the Rust row at 50 µs. Specimens 1, 3 and 4 supplied the calibration for that row. The first page's comparison table uses the four-rope averages from [Appendix D](../rope-models/catalogue.tex).

- Pages 1 and 5 use the [one-dimensional Rust drop](../../../crates/fall-core/examples/single_mass_drop.rs) with one massless 2.60 m span. The control sets only the shortening coefficient to zero. The script integrates raw tension against displacement at 50 µs intervals and checks both work integrals against the change in gravitational energy. The time plots sample at 1 ms without force averaging.
- Pages 2–4 evaluate the spring and equilibrium equations directly and integrate the slow strain under a prescribed stretch, shortening and hold. The script prints the two extensions at 80 cm of travel, the time the rope starts pulling again, the gauge lengths and the energy balance.
- Pages 6–10 include the handbook's existing TikZ files directly. Their generators cover [the four IFT comparisons](../plots/held_out_fits.py), [bending](../plots/guide_bending.py), [friction](../plots/guide_friction.py), [slings](../plots/sling_shape.py) and [the route comparison](../plots/material_comparison.py). The last example uses a separate pair of synthetic ropes.
