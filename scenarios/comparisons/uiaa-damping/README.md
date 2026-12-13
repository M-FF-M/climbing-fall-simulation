# Why rope force can drop during the first UIAA catch

**The 10 µs integration step can miss fast changes in rope passage after a segment splits beside the carabiner.** On release 11, the calculated sliding speed oscillates rapidly. The power-law material converts repeated local shortening into extra extension of its slowly recovering element. That unloads the fast spring even while the climber is still falling. Refining the integration immediately after the same split removes the large drop.

The UI adds small random position offsets. These two reproducible examples illustrate sensitivity to those offsets. They were selected for diagnosis from a scan of 18 seeds. The original visitor's exact release is unknown.

![Native force histories with browser samples, both rope ends and a time-step check](catch.png)

## What the UI shows

I used version 2.0.0, **Use UIAA norm fall setup** and **Power law with recovery**. The browser fitter matched **8.8 kN impact force, 32% dynamic elongation and 5.5% static elongation**. The preset uses an 80 kg climber, fixed anchor, one fixed eye, friction coefficient 0.125 and no added slack. The 70 nominal segments give 71 initial pieces because one crosses the eye. Each pair uses identical coordinates, masses, velocities, mesh and fitted coefficients. Only transverse damping changes, in N·s.

The [recorder](../../../crates/fall-cli/src/channels.rs) reports the instantaneous, unloaded-length-weighted mean of the signed material forces as `rope.forces.current`. The [force–elongation plot](../../../resources/user-interface/graphs.js) instead uses the material force in the last piece at the climber. Both decrease. The separate dashed body-force curve averages 5,000 solver steps over 50 ms and is displayed at the window centre. Neither rope quantity uses that filter.

| Release 11 at 40 FPS | At 1.075 s | At 1.100 s | Change |
|---|---:|---:|---:|
| Mean, 0.02 | 7.117 kN | 5.900 kN | −1.217 kN |
| Climber end, 0.02 | 7.272 kN | 5.738 kN | −1.535 kN |
| Mean, 0.04 | 7.246 kN | 8.155 kN | +0.910 kN |
| Climber end, 0.04 | 7.508 kN | 8.324 kN | +0.816 kN |

At solver resolution the mean at 0.02 falls from **7.719 kN at 1.08876 s to 5.655 kN at 1.10630 s**. At the trough the climber is still descending at 3.23 m/s. The first low point follows at 1.15715 s. Both end forces fall during this interval, by about 1.00 kN at the anchor and 2.10 kN at the climber. The 25 ms frame spacing hides part of the drop.

## What happens at the carabiner

1. **The geometry triggers a split.** At 1.08822 s the first piece on the climber side just exceeds twice the nominal 37.276 mm spacing in stretched length. The [mesh controller](../../../crates/fall-core/src/world/adaptive.rs) bisects it. The unloaded length next to the eye changes from 54.03 to 27.02 mm. The [sliding mass](../../../crates/fall-core/src/world/passage.rs), half the sum of the two adjacent piece masses, falls from 2.44 to 1.58 g. The mean force changes by only +0.39 N across that step. The [split](../../../crates/fall-core/src/world/rope/split.rs) partitions the existing histories. The softened length stays constant through the burst. There is no forced merge or automatic subdivision during it.
2. **The slip calculation becomes sensitive to step size.** A shorter piece undergoes a larger strain change per millimetre of passage. The [guide update](../../../crates/fall-core/src/world/guide_friction.rs) uses the current pulls and wrap angle for a step. The same imbalance now accelerates less mass. The 10 µs trace has 80 speed maxima in about 6.6 ms, roughly eight steps per cycle. The peaks grow to 7.93 m/s. With 5 µs steps from the split the maximum in that window is 0.85 m/s. The observed 12 kHz is a property of the coarse calculation. These tests do not establish a physical vibration frequency or isolate a single faulty update.
3. **The material retains the effect.** For a taut piece after softening, with total strain $\epsilon$ and retarded strain $z$, the [power spring](../../../crates/fall-core/src/power_law.rs) and [recovery law](../../../crates/fall-core/src/power_law/retardation.rs) give

$$
T = K (\epsilon-z)^p,\qquad
\dot z = \frac{1+b\max(0,-\dot\epsilon)}{\tau}
          \left(\frac{T}{K_{r1}}-z\right).
$$

Here $T/K_{r1}>z$, so local shortening greatly accelerates growth of $z$. The next lengthening interval returns the multiplier to one. It does not undo that growth. For example, in the incoming piece from 1.09279 to 1.09280 s the strain rate is about −387 s⁻¹. With $b=13.06$ s, the multiplier reaches 5,058 and the backward Euler step adds 0.00812 to $z$ in just 10 µs.

![Passage speed at two step sizes and changes in the three extensions](passage.png)

From the split to 1.095 s, the whole rope gains **28.3 mm** of extension. The sum of retarded extensions $\sum_i L_{0i} z_i$ grows by **155.3 mm**, leaving **127.0 mm less** extension in the fast springs. At 5 µs after the split the retarded increase is only 9.3 mm. The sum accounts for all material sections moving through the eye.

## Why changing bend damping seems to cure it

The [transverse damper](../../../crates/fall-core/src/world/damping.rs) acts between moving nodes. It changes how the rope straightens on approach. Its direct contribution is zero on the two pieces touching the fixed eye. The axial damping coefficient remains 0.1 N·s.

On release 11 at 0.04 the outgoing piece measures only 56.08 mm along its chord at 1.08822 s. It avoids this third split and the force rises smoothly. On **release 12**, 0.04 itself produces a large drop. Refining the interval after the earlier split at 1.04765 s changes the 1.100 s mean from 4.826 to 8.232 kN. Increasing the damping is unreliable as a numerical remedy.

## Which checks separate cause and effect?

All rows below use release 11 and 0.02 N·s. The [observer](../../../crates/fall-cli/examples/uiaa_trace.rs) uses the unmodified solver. The [comparison](compare.py) verifies the recorded state columns through each shared step before varying the integration. The fixed-mesh probe keeps sliding and friction active and stops at 1.100 s.

| Diagnostic run | Mean at 1.100 s | First mean peak | First low point |
|---|---:|---:|---:|
| 10 µs throughout | 5.900 kN | 7.719 kN | 1.15715 s |
| Suppress mesh changes from the step just before the split | 8.060 kN | — | — |
| Keep the split, then use 5 µs | 8.055 kN | 8.275 kN | 1.13635 s |
| Keep the split, then use 2.5 µs | 8.057 kN | 8.278 kN | 1.13633 s |
| Use 5 µs for just the next 10 µs | 5.805 kN | 7.721 kN | 1.15723 s |
| Use 5 µs for the next 1 ms | 8.054 kN | 8.274 kN | 1.13637 s |
| 5 µs from release | 8.069 kN | 8.295 kN | 1.13614 s |
| 2.5 µs from release | 8.051 kN | 8.283 kN | 1.13622 s |

**Follow-up.** The [split refinement study](../split-refinement/README.md) found that a single millisecond was insufficient on finer meshes. The current [Rust solver](../../../crates/fall-core/src/world/refinement.rs) checks the affected side at the end of each millisecond and continues while needed. [Updated force curves and explanation](../../../docs/physics/physics.pdf#page=109)

## Reproduce the comparison

These commands describe the **original** investigation. To regenerate the original dips, use the core and worker assets from revision `0247108` with the H1 observer and scripts in a separate checkout. The current worker already includes refinement. For the comparison with today's solver, use the [integrated reproduction commands](../split-refinement/README.md#reproduce-the-integrated-comparison).

Run from the repository root with Node.js, Cargo and Python with NumPy and Matplotlib. The first command uses the checked-in WebAssembly fitter and worker, the [preset](../../../resources/user-interface/setup-mask.js) and the [seeded preview](../../../baselines/js-sls/engine.cjs). It writes [release 11](release.json), [release 12](control.json) and the [40 FPS traces](frames.csv). Skip it to keep these frozen inputs.

```sh
node scenarios/comparisons/uiaa-damping/release.mjs
python scenarios/comparisons/uiaa-damping/compare.py
python scenarios/comparisons/uiaa-damping/plots.py
```

The [summary](summary.csv) lists all 14 cases. The native observer stores full traces under `target/uiaa-damping/` for the 0.920–1.200 s interval, ending at 1.100 s for the fixed-mesh probe. Across the four default-step comparisons at shared frames from 0.975 through 1.200 s, native and WebAssembly values differed by less than 3 N for the spatial mean, climber end, climber body force and its 50 ms mean.

The [burst excerpt](burst.csv) retains every 10 µs sample around the split. Times are seconds, forces N, lengths m, speeds m/s, angles radians and masses kg. `in` and `out` refer to the anchor and climber sides at the eye. `in_t` and `out_t` include axial damping for the friction calculation. `z_m` sums retarded extensions, `soft_m` is the softened unloaded length, `paid` is signed net passage, and `n0` and `n1` count pieces on the two sides. Strain and local `z` are dimensionless.

### Replay release 11 in the UI

After running the comparison, use the [native runner](../../../crates/fall-cli/README.md) to record the full four seconds in PowerShell. Use fresh output filenames if recordings already exist.

```powershell
./target/release/fall.exe run target/uiaa-damping/primary.json --output target/uiaa-damping/primary.fallcap
./target/release/fall.exe run target/uiaa-damping/secondary.json --output target/uiaa-damping/secondary.fallcap
```

In the simulator, choose **Load from file** and open `primary.fallcap` for 0.02 or `secondary.fallcap` for 0.04. Each contains 161 frames including release. Loading a recording preserves the precise offsets shown in the plots.
