# How a climbing rope catches and releases a falling mass

[Read the report](rope-models.pdf). The main text studies the first fall in IFT Stuttgart's fourth specimen file, an 8.9 mm single rope carrying an 80 kg mass. Appendices A–C repeat the comparison on the other three specimens. The plotted Duffing coefficients are in [duffing-history.csv](duffing-history.csv). The waveform fits share the reconstructed engagement and early measurements. The first-catch graphs show the Duffing trajectory fit, with static elongation free. Appendix E.1 also shows the fit to the measured loading branch. SLS and plain series fit the measured loading and unloading branches as well as the free trajectory, with a soft static constraint. The recovery laws retain the exact static rating.

| IFT specimen | Four-panel comparison | Fitted coefficients | Error measures |
| --- | --- | --- | --- |
| Drop 4 · 8.9 mm | [Graphs](figures/drop-4.png) | [Fits](fits.csv) | [Scores](scores.csv) |
| Drop 1 · 9.2 mm | [Graphs](figures/drop-1.png) | [Fits](drop-1/fits.csv) | [Scores](drop-1/scores.csv) |
| Drop 2 · 8.7 mm | [Graphs](figures/drop-2.png) | [Fits](drop-2/fits.csv) | [Scores](drop-2/scores.csv) |
| Drop 3 · 9.8 mm | [Graphs](figures/drop-3.png) | [Fits](drop-3/fits.csv) | [Scores](drop-3/scores.csv) |

The report includes both linear simplifications. **Plain series** has a tensile linear spring in series with a constant-coefficient Kelvin–Voigt element. **Linear + recovery** sets the Rust model's fast spring exponent to one and retains its shortening-dependent mobility and one-time impact softening. **Signed SLS**, **Rust power law** and **Duffing** complete the comparison. The Duffing law follows Leuthäusser's shortening-damped oscillator with a tensile force limit for slack flight.

Appendix D gives priority to impact force and dynamic elongation, then uses static elongation to choose between feasible fits. Figure 10 compares five laws including shortening-only Duffing. Both catalogue figures use defaults from the two-catch fits of the other three ropes. It reconstructs the IFT elongation from all four pairs of header depths and compares those depths with the Rust law's predictions. It also examines why the earlier Python fit and the report fit predict different subsequent catches. [Catalogue force and height histories](figures/catalogue-histories.png) · [Catalogue force–elongation loops](figures/catalogue-first-loops.png) · [Header and engagement depths](catalogue-gauges.csv) · [Second-catch comparison](figures/second-catch-shift.pdf) · [Centred late motion](figures/tail-motion.pdf)

Appendix E rechecks the Duffing spring against the measured loading curves and derives the least dynamic elongation attainable at each rated peak. [First-catch loops](figures/duffing-history.png)

Appendix F fits all five laws through the second rebound, using the trajectory fit for Duffing. The four-panel plots show the first loop, second loop, force and height. [Drop 1](figures/two-catches-1.png) · [Drop 2](figures/two-catches-2.png) · [Drop 3](figures/two-catches-3.png) · [Drop 4](figures/two-catches-4.png) · [All coefficients and scores](two-catches.csv)

Appendix G describes the force and height objectives and the time windows used in the one-catch, two-catch and earlier whole-record fits. [History fitting methods](history-methods.tex)

## Reproduce the analysis

Run these commands from the repository root. The offline analysis used Python 3.12 with NumPy 2.5.4, SciPy 1.18.1 and Matplotlib 3.11.2. The native cross-check also needs the repository's Rust toolchain on the command path.

```sh
python docs/physics/rope-models/code/fit_drop.py
python docs/physics/rope-models/code/duffing_history.py
python docs/physics/rope-models/code/figures.py
python docs/physics/rope-models/code/check_rust.py
python docs/physics/rope-models/code/recovery_comparison.py
python docs/physics/rope-models/code/two_catches.py
python docs/physics/rope-models/code/catalogue_study.py
python docs/physics/rope-models/code/duffing_ratings.py
```

1. The fit reads all four [IFT specimen files](../../../measurements/) through the existing [clock reconstruction](../../../measurements/drop_fit/measurement.py). The first-catch fit ends at the measured rebound apex. SLS and plain series use a measured-loading regression and four additional starts. Both add two branch force residuals and a two-percentage-point static error scale to the force and height replay loss. The other reference fits use three starts. Search settings are in [fit_drop.py](code/fit_drop.py). The archived [clock diagnostics](../../../measurements/drop_fit/clock.csv) and [measured work](../../../measurements/drop_fit/observed.csv) give experimental values quoted in the report.
2. The figure script overlays the first-catch fits on each specimen's synchronized measurements and writes its score table. On drop 4 the same five fits supply the energy histories, with checks of nonnegative dissipative power and energy balance. The prescribed stretch–hold–shorten–hold experiment uses the updated SLS and plain-series coefficients and the Duffing trajectory fit. This step can run on its own with the supplied coefficients. [Material equations and integrator](code/materials.py) · [Plots and energy accounting](code/figures.py)
3. The native check runs the existing Rust example at 100 and 50 µs steps using the drop-4 linear and power-law fits. Its standard 2.60 m geometry and incident speed are supplied to the offline solver for this comparison. Each experimental fit uses its own reconstructed span and speed (2.59276 m and 9.44908 m/s on drop 4). [Native cross-check](code/check_rust.py)
4. The recovery comparison replays the rebound-sensitive coefficients from the original individual Python overlays and the newer report fits on the same clocks. A third run changes only the post-impact stiffness to impose the observed rest height. It measures the second rising crossing of 1.5 kN, equilibrium bias and centred tail motion over 2.0–3.5 s. [Diagnostic code](code/recovery_comparison.py) · [Earlier coefficients](../../../measurements/drop_fit/parameters.csv) · [Diagnostic results](recovery-comparison.csv)
5. The catalogue study uses the nominal single-rope rig and the existing Phase C reference fitter. Each target rope supplies only its rated peak, dynamic elongation and static elongation. The other three ropes supply each recovery law's normalized equilibrium strain increase, shortening relation and time seed from their Appendix F coefficients. The Duffing viscosity is their median two-catch trajectory value. Fits that miss a dynamic target with static fixed release the static rating. The script compares a 5 s cap with a 15 s cap on retardation time and trains a shortening-factor multiplier on each group of three, then evaluates it on the fourth. [Catalogue study](code/catalogue_study.py) · [Reference fitter](../../../measurements/drop_fit/ratings.py)

6. The Duffing history script compares the original static-constrained fit, a nonnegative spring regression on the measured descent and an independent trajectory-only fit. The ratings script verifies the exact-peak lower bound, solves for each dynamic target with the static rating imposed, and checks the catalogue compromise against that bound. [History analysis](code/duffing_history.py) · [Ratings analysis](code/duffing_ratings.py)

7. The two-catch fitter extends the same residual through the first height maximum after the second bottom, with at least 5 cm prominence. The shorter force records enter only through their last recorded samples. One-catch and two-catch coefficients are scored on the same intervals. [Two-catch fitter](code/two_catches.py)

To compile the [LaTeX source](rope-models.tex) from the repository root with PowerShell and TeX Live, run the commands below. The vector figures are included in the repository. The schematics are [drawn in TikZ](code/schematics.tex) during compilation.

```powershell
$reportBuild = (New-Item -ItemType Directory -Force target/rope-models-report).FullName
Push-Location docs/physics/rope-models
latexmk -pdf -interaction=nonstopmode -halt-on-error "-outdir=$reportBuild" rope-models.tex
if ($LASTEXITCODE -eq 0) { Copy-Item (Join-Path $reportBuild 'rope-models.pdf') . }
Pop-Location
```

## Numerical results

| File | Quantities |
| --- | --- |
| [fits.csv](fits.csv) | Reference coefficients (including the static-constrained Duffing starting fit), free-replay objective, actual fitting loss, positive search coordinates and the final fitting loss from each start. |
| [linear-fit-check.csv](linear-fit-check.csv) | Old and replacement SLS and plain-series fits compared at measured strain and on freely simulated loops. Errors on the free loops use 100 equally spaced positive extensions in the common travel range of each branch. The CSV also records the static predictions and a half-step check on the imposed-path calculation. |
| [scores.csv](scores.csv) | Magnitude and timing of the first two force peaks, lowest point and rebound apex of the first excursion, first-pulse force RMS and early and later height RMS errors. |
| [energy.csv](energy.csv) | Input and returned work, stored and dissipated energy at each model's first rebound apex, the softening event, and maximum energy-balance discrepancies over the entire history. |
| [rust-check.csv](rust-check.csv) | Maximum force and height differences between the continuous offline solution and the native example at coincident 1 ms samples. |
| [catalogue-fits.csv](catalogue-fits.csv) | The three target ratings, all fitted coefficients, reconstructed ratings, residuals, catch errors and separate rest-height and oscillation scores for the 20 catalogue-only predictions. Height errors are positive upwards. A missing rebound event is recorded as `nan`. |
| [catalogue-defaults.csv](catalogue-defaults.csv) | Per-law Appendix F defaults and the three training specimen IDs for each held-out rating prediction. |
| [catalogue-gauges.csv](catalogue-gauges.csv) | Header percentage, hanging and maximum depths, observed and nominal engagement, travel from engagement and peak times for Figure 10. Depths are positive downwards. |
| [catalogue-sensitivity.csv](catalogue-sensitivity.csv) | The same prediction scores under the shorter 5 s time bound for fits that benefited from extending it, and under alternate shortening rules for the power law. |
| [duffing-history.csv](duffing-history.csv) | Loading and trajectory Duffing coefficients, predicted static ratings and errors on the imposed loading path and in free fall. |
| [duffing-ratings.csv](duffing-ratings.csv) | Exact-peak bounds, static-constrained alternatives and the dynamic-priority compromise from Appendix D. |
| [two-catches.csv](two-catches.csv) | The coefficients, fit interval and four error measures for five calibrations on each specimen, each fitted first on one catch and then on two. The later height score begins after the second rebound apex. |

In `fits.csv`, `k` and `k2` are force coefficients in kN with dimensionless strain as input. For SLS they are the equilibrium and Maxwell spring coefficients. For the series models they are the fast spring coefficient and the initial retarded stiffness. For Duffing they are the linear and cubic coefficients. `tau` and `b` are seconds, `p` and the softened-to-initial stiffness `ratio` are dimensionless, and the Duffing viscosity `c` is in kN s. Unused coefficients carry the neutral values supplied by the material class. The trial coordinates in file order are (equilibrium stiffness, Maxwell stiffness, relaxation time) for both SLS and plain series, with the latter mapped to its series coefficients, (fast share, recovery time, stiffness ratio, shortening factor) for the two conditioned series laws, and (cubic share at 80 kg, viscosity) for Duffing.

The history fits in Section 6 and Appendices A–C end at the first observed rebound apex. Appendix F extends the fitted interval by one excursion. The clock reconstruction uses both catch pulses, and the power exponent was chosen in an earlier four-specimen analysis. The later curves test how each fit predicts the remainder of its own fall.
