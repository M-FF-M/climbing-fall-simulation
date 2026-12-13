# UIAA-style fall and hanging reference

The Rust and JavaScript simulations use the same signed SLS rope, fixed
anchor, fixed draw and 80 kg mass. Each engine runs the archived 4 s fall
and a separate 12 s hanging reference with the same 2.610733 m of unloaded
rope. Both use a 10 µs nominal step, 70 material segments divided into
71 elastic intervals at release, and 1 ms output. [Fall input](../../uiaa-fall.v1.json) · [Hanging input](../../uiaa-hanging.v1.json) · [Graphs in the handbook, p. 94](../../../docs/physics/physics.pdf#page=94)

| Observable | JavaScript | Rust | Rust minus JS |
|---|---:|---:|---:|
| Raw rope-force peak | 5.42631 kN at 1.18758 s | 5.42757 kN at 1.18135 s | +1.25 N |
| Filtered impact force | 5.41210 kN at 1.186 s | 5.40530 kN at 1.183 s | −6.80 N |
| Height at first low point | −3.566811 m | −3.565333 m | +1.478 mm |
| Hanging height at 12 s | −2.308108 m | −2.308106 m | +1.80 µm |
| Dynamic elongation | 43.73625% | 43.68498% | −0.05127 percentage points |

**Impact force.** At the end of each nominal step, subtract gravity from the
smooth force on the mass and take the magnitude. The raw maximum includes
all steps through the first rebound apex. For the filtered peak, apply a
centred Gaussian to the 1 kHz force samples (3 ms standard deviation, 12 ms
on each side). A centre belongs to the first catch up to and including the
last sample at or before that apex. The archive's 50 ms UI force average is
a separate observable. [JS recorder and filter](../../../baselines/js-sls/capture.cjs) · [Rust force sampler](../../../crates/fall-core/examples/scenario_fall.rs)

**Dynamic elongation.** Use upward-positive heights and each engine's own
12 s hanging height. Add the straight 0.309831 m fixed side to the distance
from the draw at 0.260 m down to the hanging mass. This gives a hanging
reference length of 2.877939 m in JavaScript and 2.877938 m in Rust.
Divide the extra descent from hanging to first low point by this length.
The low point is located from the climber's vertical velocity at physics
cadence. Both hanging heights vary by only 3.3 µm over their final second.
Almost all of the elongation difference comes from the fall low point.
These are synthetic ratings for the simulated point-draw fixture. [Archived rating definitions](../../../baselines/js-sls/README.md#how-the-ratings-were-obtained)

## Data and reproduction

- [ratings.json](ratings.json) includes the exact heights, peak times and forces, hanging range, denominator and percentage for each engine.
- [fall.csv.gz](fall.csv.gz) pairs all 4001 frames. Columns for each engine give the climber height in metres and the raw and filtered rope force in newtons. The filtered column is empty within 12 samples of either end, where a full centred window is unavailable.
- [hanging.csv.gz](hanging.csv.gz) pairs the climber heights at all 12001 frames. The last row supplies the datum. The final 1001 frames supply the reported settling range.

Run from the repository root with Python and the Rust toolchain on the path.

```sh
python -B scenarios/check_default.py uiaa-fall
python -B scenarios/check_default.py uiaa-hanging
python -B scenarios/compare_uiaa.py
python -B docs/physics/plots/uiaa_comparison.py
```

The first two commands verify the initial Rust worlds against the original
archive, including the individual unloaded lengths and guide loads. The
comparison checks its JavaScript calculation against the published
synthetic ratings and writes the paired data. Use `--output-dir PATH` for
a separate copy. The last command generates the handbook panels.
