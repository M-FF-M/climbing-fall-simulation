# Default SLS fall in JavaScript and Rust

The climber reaches the first low point at almost the same time in the two
engines. The Rust low point is 15 mm lower, and the climber rises 110 mm
from there on the first rebound, compared with 114 mm in JavaScript.
The clearest difference is how the climber starts loading the rope.
The force first reaches 1 kN at 0.718 s in JavaScript and at 0.728 s in
Rust. The graphs show both complete trajectories and the first catch on
an expanded scale. [Physics handbook, pp. 91–92](../../../docs/physics/physics.pdf#page=91)

| Observable | JavaScript | Rust | Rust minus JS |
|---|---:|---:|---:|
| First low point, time | 1.08306 s | 1.08399 s | +0.93 ms |
| First low point, height | 2.20947 m | 2.19416 m | −15.31 mm |
| First rebound apex, time | 1.32648 s | 1.32334 s | −3.14 ms |
| First rebound apex, height | 2.32344 m | 2.30442 m | −19.01 mm |
| First catch, climber rope-force peak | 2.475 kN at 0.943 s | 2.420 kN at 0.919 s | −54.5 N |
| First catch, belayer strand-force peak | 1.674 kN at 0.957 s | 1.643 kN at 0.933 s | −30.6 N |

Both use the same archived release, 73 spring intervals, three fixed eyes,
version 1 signed SLS coefficients, 10 µs nominal integration step and 1 ms capture
interval. Positive y points up. The height events use each nominal physics
step's change in sign of the climber's vertical velocity. The force peaks
above use the common sample grid between release and that engine's first
rebound apex. The archive also contains physics-step peaks, for example
2475.69 N at 0.94287 s for the climber. [Resolved scenario](../../default-fall.v1.json) · [JS reference archive](../../../baselines/js-sls/default-fall.zip)

## Reading the data

- [channels.csv.gz](channels.csv.gz) contains 4001 paired rows from 0 to 4 s. Decompress with any gzip reader and open as a CSV. After `time_s`, the `js_` and `rust_` columns give the same five observables for each engine. Heights are harness centres in metres. The two `span_N` columns are signed SLS material forces at the harness ends, with compression negative. The `climber_rope_force_N` column is the magnitude of the rope's force on the climber, including axial and transverse damping. All force columns use raw newtons. The UI's 50 ms force average is a separate statistic.
- [summary.json](summary.json) gives first-catch peaks on the common grid, physics-step turn times and heights, first rebound rise and first sampled crossing of 1 kN. For each column in the nominal comparison it also gives the RMS difference and the largest absolute difference with its sign and timestamp. These differences have the units of the column and use Rust minus JS.
- The refinement entries change only the Rust step to 5, 2.5 and 0.625 µs. All four Rust runs reach 1 kN at 0.728 s, while the largest of the nearby force crests switches between 0.919 s and 0.946 s. Peak time on its own therefore gives a different impression of catch timing than the onset of load or the first low point.

## Passage through the three draws

The first differences appear as the initially compressed rope starts moving.
At 5 ms, JavaScript has fed about 0.11 mm towards the belayer at every eye.
The first 1 mm differences occur at 8 ms at draws 1 and 3, then at 11 ms at
draw 2. JavaScript uses the signed spring-force difference to drive sliding,
while Rust takes the tensile part of each axial load before subtracting.
Later Rust feeds more rope back through the eyes. The passage
difference briefly reaches 0.589 m at the lowest eye, then falls below
14 mm at every eye by 0.750 s. [Handbook, p. 93](../../../docs/physics/physics.pdf#page=93) · [JS sliding force](../../../resources/physics-engine/physics.js) · [Rust strand loads](../../../crates/fall-core/src/world/guide.rs) · [Rust sliding force](../../../crates/fall-core/src/world/guide_friction.rs)

In the 630–646 ms window around the largest climber-force difference, the
first strand-force gap of at least 100 N appears at the middle draw at
634 ms. It reaches that threshold at the lower draw at 638 ms, the upper
draw at 639 ms and the climber at 640 ms. This order persists when the
Rust step is halved. It establishes timing only. The harness trajectories
and first rebound are close enough to proceed to the next comparison.

- [draws.csv.gz](draws.csv.gz) pairs 751 samples through 0.750 s. For each draw, positive `passage_m` is net unloaded rope length fed towards the climber since release. It equals the release value of the archive's `material_m` coordinate minus its current value. `incoming_N` and `outgoing_N` are signed material forces in the pieces on the belayer and climber sides of the eye. The last three channels for each engine repeat the E1b harness forces on the same clock.
- [draws-summary.json](draws-summary.json) records the release coordinates, sampled threshold times and signed differences for 10 and 5 µs Rust steps against the same JS reference. Each threshold uses the absolute difference in the units of its channel. A missing crossing is `null`.

From the repository root, with Python and the Rust toolchain on the path, run

```sh
python -B scenarios/check_default.py
python -B scenarios/compare_default.py
python -B docs/physics/plots/default_comparison.py
```

The first command verifies the resolved release against the archive.
The second runs the native example at all four integration intervals and
writes the paired nominal channels and summary. Pass `--output-dir PATH`
to write a separate copy. The third command uses the handbook's Python
plotting dependencies and writes the five TeX panels and refinement table.
Compile `physics.tex` from `docs/physics` to view them. [Native sampler](../../../crates/fall-core/examples/scenario_fall.rs) · [Comparison driver](../../compare_default.py) · [Plot generator](../../../docs/physics/plots/default_comparison.py)

For the guide comparison run `python -B scenarios/compare_draws.py` and
`python -B docs/physics/plots/default_draws.py`. The first command checks
the nominal harness channels against E1b at every output time and sums the
unloaded piece lengths independently of the Rust passage counters. [Guide comparison driver](../../compare_draws.py)
