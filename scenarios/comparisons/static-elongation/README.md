# Static elongation from the 5 kg and 80 kg gauge readings

The JavaScript and Rust SLS materials reproduce a static elongation of **9.622288%** after the archived loading, rest and gauge holds. The same 1 m gauge marked under 5 kg reads **1.096222884 m** under 80 kg. [Handbook graphs, p. 95](../../../docs/physics/physics.pdf#page=95) · [Original JS capture](../../../baselines/js-sls/static-elongation.zip)

| Model and reading method | Whole specimen at 5 kg (m) | Whole specimen at 80 kg (m) | Static elongation |
|---|---:|---:|---:|
| JavaScript SLS at the end of each hold | 1.5096844125 | 1.6549506000 | 9.62228836% |
| Rust SLS at the end of each hold | 1.5096844125 | 1.6549506000 | 9.62228836% |
| SLS equilibrium at each load | 1.5096844125 | 1.6549506000 | 9.62228836% |
| Phase C fitted power law at equilibrium | 1.5159531297 | 1.6618225112 | 9.62228836% |

The machine imposes force on one uniform 1.5 m specimen. It ramps to 80 kg over 10 s, holds for 180 s, unloads over 10 s, and rests for 600 s. It then ramps to 5 kg over 10 s, holds for 60 s, ramps to 80 kg over 10 s, and holds for another 60 s. Read the jaw positions at 870 s and 940 s. The gauge occupies the same fraction of the specimen at both loads, so its fractional increase is `jaw80_m / jaw5_m − 1`. All 940,001 frames use the unfiltered force at 1 ms cadence. [JS test machine](../../../baselines/js-sls/static.cjs) · [Rust test machine](../../../crates/fall-core/examples/static_gauge.rs)

**When equilibrium matters.** The Rust jaw is 0.9733 mm short of its 80 kg equilibrium position when the final ramp ends. After 1 s the shortfall is 2.44 µm. For this SLS the creep time at constant force is about 0.167 s, much shorter than either gauge hold. At the two readings, the Rust, JS and equilibrium lengths agree to floating-point precision. Across all ramps and holds, the largest Rust–JS jaw difference is 5.17 µm. Rust uses the exponential Maxwell relaxation update and JS uses forward Euler at the same previous strain. [Rust SLS](../../../crates/fall-core/src/sls.rs) · [JS material](../../../resources/physics-engine/physics-materials.js)

The last row evaluates the existing fit to the synthetic JS ratings. Its equilibrium strain is `(F/K)^(1/p) + F/Kr0`; the static rating constrains the length **ratio**, leaving room for different absolute jaw positions. This row uses the fitter's standard gravity of 9.80665 m/s². The archived machine uses 9.807 m/s² in both SLS replays and their equilibrium comparison. [Fitted parameters](../../../captures/rust-default/synthetic-sls-power-law-fit.json) · [Fitter's rating equation](../../../crates/fall-core/src/ratings/prediction.rs)

## Data and reproduction

- [summary.json](summary.json) contains the loading schedule, gauge readings, model parameters and largest signed differences by magnitude. The extrema and force-balance check cover every 1 ms frame.
- [gauge.csv.gz](gauge.csv.gz) pairs JS and Rust jaw positions with the SLS equilibrium position at the applied load. The compact trace keeps one frame every 100 ms and one every 10 ms from 879 s through 882 s to resolve the last ramp-to-hold transition.

Run from the repository root with Python and the Rust toolchain on the path.

```sh
python -B scenarios/compare_static.py
python -B docs/physics/plots/static_comparison.py
```

The first command reads the archived schedule, runs the native material, checks the applied load against every JS frame and recovers the published JS gauge ratio. Pass `--output-dir PATH` for a separate copy. The second command generates the handbook panels.
