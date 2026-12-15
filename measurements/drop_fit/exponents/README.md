# Choosing a spring exponent from three single-rope ratings

The [handbook, pp. 111–113](../../../docs/physics/physics.pdf#page=111) compares two materials matching the same label. The default fitter uses the same three inputs as before. It keeps a complete fit at $p=1.25$ and explores other powers only when needed. **A match is a numerical result for this rig.** A label alone cannot determine a rope's unloading curve, service condition or safety margin.

## Reference lengths

The [EDELRID Boa 9.8 mm with LINER](https://edelrid.com/eu-de/sport/seile/boa-9-8mm-mit-seilsack-liner) lists 8.8 kN impact force, 32% dynamic and 9.3% static elongation. Its [EU declaration, field 6.1](https://avs.edelrid.com/images/attribut/71079_71245-06_Boa___9-8_mm_from_2012_EU-Conf.pdf#page=1) cites EN 892:2012+A1:2016. The declaration identifies the product's standard. We have no test record for these printed numbers. A generic EN 892 or UIAA 101 label leaves the edition unknown. Fit residuals cannot date a test.

[UIAA 101 §2.1.1](https://www.theuiaa.org/documents/safety-standards/UIAA_101-DynamicRopes-2025.pdf) references [EN 892:2012+A3:2023](https://www.dinmedia.de/de/norm/din-en-892/388654109). [DIN's amendment record](https://www.dinmedia.de/de/norm/din-en-892/257945492) identifies the changed sections. For the formula we used the [public amendment draft, pp. 4–5](https://cdn.standards.iteh.ai/samples/58441/ac0bf9cfd25a40039b06ed46834704cb/SIST-EN-892-2012-oprA1-2015.pdf#page=6) and checked it against all four IFT headers. The [2012 text](../../UIAANormFall_BS_EN_892_2012.pdf#page=25) used a fixed 2.80 m denominator. No automatic edition conversion is attempted.

Use positive depths below the orifice and metres. For dynamic elongation, $d=(H_{\max}-H_0)/(H_0+0.300)$, with the hanging 80 kg mass before release defining $H_0$. The fixed side contributes 300 mm. [Reconstruction](gauges.csv) reproduces 34.74%, 33.24%, 32.03% and 27.09% to the recorded precision. The [Rust prediction](../../../crates/fall-core/src/ratings/prediction.rs) estimates $H_0=2.60(1+\epsilon_{80})-0.300$ from equilibrium on the initial branch. In the **separate** static test, $s=(L_{80}-L_5)/L_5$. Even a correct $s$ leaves some uncertainty in $L_5$, $H_0$ and hence the absolute depth of the first bottom. Both $d$ and $s$ are fractions in these equations.

## What changes in the fitter

For each candidate, refit both initial spring coefficients and the recovery time. Retain the trained softening fraction and shortening rule. The original 0.005–0.995 gauge share, 0.01–5 s recovery interval, optional widening to 15 s, and 270 evaluations per inner solve still apply. The selected share partitions the **static gauge equation** between the two springs. The [fixed controls](fixed.csv) supply all Phase C constants explicitly.

| Input in kN, % dynamic, % static | Fixed 1.25 | Current result | Selected power |
|---|---|---|---:|
| 8.8, 32, 5.5 | Full match | Same material | 1.25 |
| 8.8, 32, 9.3 | Static 7.626% | Full match | 1.40 |
| 8.85, 32.5, 9.35 | Static below target | Full match | 1.50 |
| 8.35, 32, 2 | Static 3.860% | Static 3.066%, both fall ratings matched | 1.10 |
| 9, 40, 6 | 8.797, 34.963, 5.391 | 8.840, 35.926, 7.884, approximate | 1.50 |

[Production results](policy.csv) include the synthetic JavaScript reference, invalid input and all eight rounding corners. Positive residuals mean model minus label. The last case sacrifices static accuracy for a smaller error in the fall ratings. The range warning compares **inputs** with the four IFT ranges independently of status. It remains meaningful even on an exact numerical match.

1. First fit 1.25. A verified full match ends the search. Full means errors below 0.001 N and 0.00001 percentage points in the fall ratings and at most 0.0001 percentage points in the static rating.
2. If the fall ratings match but static elongation is too low, try 1.40 then 1.50. If too high, try 1.10. This direction follows the [high-static](boa.csv) and [low-static](dynamic.csv) sweeps. It is an empirical shortcut. Keep the first full match, otherwise the smallest absolute static discrepancy among dynamic matches.
3. Without a dynamic match consider all three alternatives. Compare finite approximations by $E=\sqrt{(\Delta P/100\,\mathrm{N})^2+(\Delta d/0.01)^2}$. After a finite approximation, the standard search screens additional powers at 500 µs. Failed screens and estimates within 0.10 of zero go first in order 1.40, 1.10, 1.50. The remaining estimates run in ascending order. Skip only an estimate more than 0.10 above the best verified dynamic error. A full-resolution match always outranks an approximation.
4. Only the requested grid supplies accepted materials. [The catalogue solver](../../../crates/fall-core/src/ratings/catalogue.rs) rebuilds and independently replays each finalist before [comparing powers](../../../crates/fall-core/src/ratings/exponents.rs). A failed trial cannot erase a prior usable fit. Invalid fields and a search with no finite bracketed result are separate errors.

The rating integrator uses a 50 µs mechanical step, 1 ms peak samples and parabolic interpolation. The rating calculation turns off enhanced shortening for the sample bracketing the first bottom. Trajectory comparisons enable it throughout. The returned exponent applies to the whole 3D rope. No input was added to the form or to the saved setup.

## What the measurements support

[Each held-out comparison](held-out.csv) derives its defaults from the **other three** two-catch IFT fits at 1.25. The published ratings alone determine the test material. The [scoring functions](../../../docs/physics/plots/held_out_scores.py) compare the trajectory with the withheld force and height histories using the existing time alignment. The step is 50 µs, output is every 1 ms and engagement is time zero. We keep the original absolute heights. The tail measure is RMS about each trace's own mean on common camera frames from 2 to 3.5 s.

| Forced power | Full matches | First force RMS (kN) | First apex MAE (cm) | Second peak MAE (kN) | Tail amplitude MAE (cm) |
|---:|---:|---:|---:|---:|---:|
| 1.10 | 4 | 0.398 | 8.53 | 0.536 | 4.07 |
| 1.25 | 4 | 0.436 | 4.64 | 0.309 | 2.89 |
| 1.40 | 4 | 0.487 | 8.36 | 0.238 | 2.12 |
| 1.50 | 4 | 0.526 | 12.61 | 0.238 | 1.83 |

Each specimen carries equal weight. MAE means mean absolute error. The lower power improves the first force pulse but degrades rebound and settling. Higher powers improve the second peak and residual motion at the expense of the first pulse and apex. The wider probes 1.00 and 1.60 respectively miss two full fits or raise the mean apex error to 16.19 cm. In [32 sensitivity runs](transfer.csv), halving the softening fraction or disabling enhanced shortening while refitting the ratings made the mean apex error exceed 68 cm at every tabulated power. Keep both training rules. The four specimens offer little evidence for finer distinctions or for estimating a new rule at each power.

The [production held-out checks](held-out-policy.csv) retain all four original fits at both 50 and 25 µs. They verify preservation. Evidence on other powers comes from forcing those powers separately. In the [Boa replays](boa-replays.csv), both 1.40 and 1.50 match the label. Recovery times differ by nearly a factor of two, 10.25 versus 5.19 s. The former stays closer to 1.25 and performs better on the held-out first catch and rebound, so we allow its longer recovery time inside the 15 s bound. The predicted next peak is 3.408 versus 3.311 kN. Neither is a measurement of this product.

The [corner study](corners.csv) uses ±0.05 kN, ±0.5 dynamic and ±0.05 static percentage points. These intervals illustrate rounding to the last printed digit. The actual rounding convention and specimen variation are unknown. At both steps 1.25 matched none of eight corners, 1.40 matched six, 1.50 all eight. Across 72 paired fits in the [Boa](boa.csv), [UI](ui.csv), [low-static](dynamic.csv), [approximation](approx.csv) and corner sweeps there was no status change and the maximum static change was below 0.00075 percentage points. The active column reports proximity to a bound within 0.1 ms or 0.00001 in share.

The [48 screening pairs](screen.csv) changed $E$ by at most 0.0152 between 50 and 500 µs. [All 12 production selections](screen-policy.csv) agreed with evaluating all four powers on the 50 µs grid. The 0.10 margin is empirical and could miss a better solution on other inputs. A Node WebAssembly timing for 9/40/6 dropped from 14.20 s without screening to 8.79 s with it. An Edge run took 8.61 s including the 300 ms input delay. Timings are machine and load dependent.

## Spatial replay

Run `node crates/fall-cli/verify-preview.cjs --controls --fitted` after the [browser and native build](../../../crates/fall-cli/README.md#rope-models-and-manufacturer-ratings). The 8/32/2 regression case passes with $p=1.10$ and the original thresholds. The browser fitter supplies the six full-precision values to both hosts. It also checks the cached material on a model switch and all six coefficients in each replay. `--setups` checks that an editable setup stores ratings, then refits them on import. `--replays` checks existing recordings without refitting.

The additional `--boa` diagnostic measures a different rope, with $p=1.40$. Each host receives identical resolved input including the initial offsets (seed 61793), the normal UI geometry, 62 g/m, 70 nominal segments, a one-second fall and 200 FPS. A positive hold keeps the harnesses and draws fixed first. The last columns give the maximum absolute difference between native Rust and browser Wasm for height, the individual climber-end force samples and the climber's 50 ms averaged net load, then the absolute difference of the two running rope-end peaks at 1 s.

| Flags for `verify-preview.cjs` | Step | Hold | Height | Sample | Average | Peak |
|---|---:|---:|---:|---:|---:|---:|
| `--controls --fitted` | 10 µs | 0.25 s | 0.00029 mm | 0.0097 N | 0.0026 N | 0.00071 N |
| `--boa` | 10 µs | 0.25 s | 0.948 mm | 38.80 N | 14.43 N | 6.15 N |
| `--boa --immediate` | 10 µs | 0 s | 1.442 mm | 41.58 N | 16.83 N | 7.48 N |
| `--boa-5us` | 5 µs | 0.25 s | 0.722 mm | 87.67 N | 13.36 N | 7.25 N |

The Boa exceeds the original fixture's 10 N instantaneous and 5 N averaged-load tolerances. The `--boa` diagnostic reports these differences separately. The original fixture still enforces all its limits.

### How rounding affects the Boa replay

On 2026-12-15 we replayed the same resolved `--boa` input outside the UI, sampling every millisecond. Taking every fifth frame reproduced the 38.80 N difference at 0.970 s. At release, after the 0.25 s hold, corresponding rope vertices differed by less than a nanometre. The force difference grew past 0.1 N at 0.259 s. The first sampled difference in the number of rope vertices came later, at 0.280 s.

The first difference we traced during settling was in the [fast spring](../../../crates/fall-core/src/power_law.rs). Both targets raised the same strain, $3.486969635212795 \times 10^{-5}$, to the power 1.40. Their results differed by one floating-point increment. We also observed last-bit differences in the [turn angle](../../../crates/fall-core/src/world/guide.rs) and [friction calculation](../../../crates/fall-core/src/world/guide_friction.rs).

Two controls tested whether rounding at that scale could explain the later differences.

- On native Rust alone, increasing the force scale from 27565.433605854923 N to the next representable value, 27565.433605854927 N, changed one 200 FPS force sample by 78.73 N. The running peak at one second changed by only 4.53 N.
- Temporary builds used identical arithmetic for `powf`, `atan2`, `exp_m1`, `exp` and `ln_1p` in the spring, recovery and guide calculations. All 1,001 frames then agreed field for field. Sharing only the power calculation was insufficient.

This points to amplification of small rounding differences in the moving rope. The comparison cannot tell which trajectory is closer to reality. The release keeps the original math routines, time step and regression limits.

## Reproduce

From the repository root, use the pinned Rust toolchain, Python 3.10+ and the same NumPy, SciPy and Matplotlib environment as the [model report](../../../docs/physics/rope-models/README.md). These Python packages are offline analysis tools. The Rust core needs only the standard library. The scripts build the two release examples, overwrite the listed CSVs and print timings separately. They assume the usual Cargo target directory.

```sh
python -B measurements/drop_fit/exponents/reference.py
python -B measurements/drop_fit/exponents/sweep.py
python -B measurements/drop_fit/exponents/histories.py
python -B measurements/drop_fit/exponents/validate.py
python -B measurements/drop_fit/exponents/screen.py
python -B docs/physics/plots/exponent_choice.py
```

[reference.py](reference.py) reconstructs the gauges and fixed controls. [sweep.py](sweep.py) compares 12 powers per main case and three per rounding corner. [histories.py](histories.py) evaluates the native drop on the report's 4.5 s clock. [validate.py](validate.py) checks selected materials against the fixed fits and independently compares withheld scores. [screen.py](screen.py) checks screening against all four powers on the full grid. [exponent_choice.py](../../../docs/physics/plots/exponent_choice.py) generates the two tables and four TikZ panels. To rebuild the PDF, run `pdflatex -halt-on-error physics.tex` twice in `docs/physics`.

For a single comparison the examples take impact force in kN, **dynamic** elongation in percent and **static** elongation in percent, in that order. Each example replays its coefficients before writing CSV. For a virtual rating above 40% use the research-only `--synthetic` or `--synthetic-v1` path. The catalogue validator continues to reject that input.

```sh
cargo run --release --locked --offline -p fall-core --example catalogue_fit -- 8.8 32 9.3
cargo run --release --locked --offline -p fall-core --example catalogue_fit -- 8.8 32 9.3 --v1
node crates/fall-wasm/check-fit.mjs
```

The example also accepts `--defaults p rho tau_seed_s b_slope b_intercept_s substeps_per_ms` for one specified power. With `--policy` and the same arguments it tests the search using supplied training values. In these CSVs `supplied` distinguishes validation inputs from the deployed policy. The 25 µs runs use 40 mechanical substeps per millisecond. Status, material, predictions and signed errors are available at full precision. Timing is excluded from the generated data.
