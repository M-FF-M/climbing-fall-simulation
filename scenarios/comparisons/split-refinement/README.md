# When should a split lead to a smaller time step?

After an automatic split directly beside a carabiner, the Rust solver estimates how quickly the new adjacent piece can respond to the load. If the time step is large compared with that response time, it uses smaller intervals for the next millisecond and rechecks. This resolved all ten discrepancies larger than 1 kN in the 32 UIAA trials at the standard 10 µs step. [Handbook, pp. 109–110](../../../docs/physics/physics.pdf#page=109) · [Verification in the Rust core](#verification-in-the-rust-core)

![Mean force on the original two releases, a finer mesh and a different rope fit. Shading indicates temporary refinement.](comparison.png)

The green line often coincides with the dashed 5 µs reference. Shading marks **all** the intervals refined by the proposed rule within the plotted time range. The lower right panel shows signed differences in newtons to make the much smaller discrepancy visible. It uses the IFT 4 rope coefficients in a simulated fall. The reference in all panels is a numerical calculation.

## Decision at the carabiner

The [earlier investigation](../uiaa-damping/README.md) traced the loss of tension to rapid oscillations in sliding speed after a split. Repeated local shortening increases the power-law rope's retarded extension and unloads the fast spring. A fixed increase in bend damping can move the problem to another release.

1. Keep the existing [mesh criteria](../../../crates/fall-core/src/world/adaptive.rs). Only after a successful split of a piece **touching a carabiner**, look at the child still touching that carabiner, on that side. Interior splits, merges and a rise in tension alone do not start refinement.
2. With the original nominal step $h$ in seconds, evaluate

   $$Q = h \sqrt{\frac{T}{m L}}.$$

   Use the [accepted segment sample](../../../crates/fall-core/src/world/rope.rs). $T$ is the positive part of the material force in N, excluding extra axial damping. $m$ is the mass of the child in kg, including both endpoint shares. $L$ is its stretched end-to-end distance in m. Slack or compression gives $Q=0$.
3. For $Q\geq 0.08$, start on the **next** nominal step. Advance the entire coupled world in $n=\max(2,\lceil h/(5\,\mu\mathrm{s})\rceil)$ equal intervals per step for $\lceil 0.001/h\rceil$ nominal steps. At 10 µs this means 100 pairs of 5 µs steps. The split itself is already accepted. A second qualifying split restarts that side's clock.
4. At the end of each block, recompute $Q$ with the **original** $h$ on the piece now touching that same side of the eye. Renew for another block if it still qualifies. Once below threshold, stop monitoring that side until another split. Overlapping blocks share one subdivision schedule. Return to the ordinary step as soon as the last block ends.

For a small sideways offset $y$, tension gives a restoring force of order $-Ty/L$. Taking $m$ as the moving mass gives a characteristic time $\sqrt{m L/T}$. Bisecting a uniformly stretched piece halves both its mass and length, roughly doubling $Q$ at equal tension. That explains why the same load can be benign on a long piece and troublesome on a short one. This dimensionless estimate omits the other leg, friction, axial stiffness and the actual moving masses. **0.08 is an empirical threshold** for deciding when to resolve fast changes more closely. It is neither an exact calculation of the slip frequency nor a guaranteed stability limit.

### Two examples at 10 µs

- Release 11 at 0.02 N·s has a slack split at 0.09488 s. A second split at 0.99043 s has 1.29 kN of tension and $Q=0.0496$. Both stay at 10 µs. At 1.02956 s the adjacent child has 4.27 kN and $Q=0.0831$, triggering **2 ms** of refinement. At 1.08815 s it has 7.99 kN and $Q=0.1113$, triggering **69 ms** until 1.15715 s. The earlier intervention moves this last split slightly from the original 1.08822 s. At 1.100 s, mean force changes from 5.900 to 8.061 kN, compared with 8.069 kN at uniform 5 µs.
- Release 12 at 0.04 N·s skips a split with $Q=0.0594$ and refines from 1.04765 to 1.06365 s ($Q=0.0940$ at the split). Those **16 ms** end before the first low point at 1.13273 s. This illustrates why refinement need not persist until the peak or the bottom of the fall.

## What was held constant

[Inputs](inputs.cjs) resolve each geometry once, then reuse it for every stepping strategy. This fixes initial jitter, velocities, mass distribution, slack, mesh, friction and material history within each comparison. The first two 0.02 N·s releases reproduce the full saved H1 inputs. The 38 setups include both Rust rope laws.

| Setups | Geometry and material | Duration from release |
|---:|---|---:|
| 22 | UIAA preset, 80 kg, one fixed eye, friction 0.125, no added slack. Default power-law fit (8.8 kN, 32% dynamic, 5.5% static). Seeds 1, 3, 4, 7, 11, 12, 18, 21, 22, 23 and 61793 at both 0.02 and 0.04 N·s bend damping, 70 nominal segments. | 1.22 s |
| 8 | Same preset with 45, 90, 110 and 140 nominal segments. Seed 11 at 0.02 and seed 12 at 0.04 N·s for each resolution. | 1.22 s |
| 2 | [IFT 4 power-law fit](../../ift-drop4.v4.json) and [signed SLS](../../uiaa-fall.v1.json) in the UIAA rig, 70 nominal segments, 0.02 N·s. | 1.22 s |
| 6 | [Default route with three fixed eyes](../../default-fall.v1.json), [five staggered eyes on 20 cm slings](../../staggered.v2.json) and [the same slings without friction](../../staggered-frictionless.v2.json). Each with signed SLS and the default power-law fit, 70 nominal segments, 0.02 N·s. | 1.40 s |

Counts are nominal because an eye can cut a piece in two. The power-law route controls also use the H1 flexural rigidity of 0.0004 N·m² and 0.02 m guide contact length. The extra seeds 21–23 and the 140-segment runs stress the proposed rule. These are selected examples, so the fraction with a drop does not estimate its frequency among visitors.

## Accuracy at the default step

Use a uniform 5 µs reference for **each** setup. At every millisecond from release, compare the instantaneous signed material force averaged over the rope by unloaded length. The 50 ms filter applies only to the separate body-force channel. For each run take the largest absolute difference at these sample times. The next table summarizes those maxima across the 32 UIAA cases.

| Strategy at 10 µs | Cases above 1 kN | Median maximum | Worst maximum | Median extra step calls |
|---|---:|---:|---:|---:|
| Original | 10 | 177.8 N | 3,581 N | 0% |
| One 1 ms block at every adjacent split | 2 | 12.1 N | 3,210 N | 0.25% |
| One 1 ms block at ≥ 1 kN | 2 | 13.5 N | 4,340 N | 0.25% |
| One 1 ms block at ≥ 3 kN | 3 | 14.9 N | 4,889 N | 0.16% |
| Recheck every ms at $Q\geq 0.04$ | 0 | 3.8 N | 219 N | 18.53% |
| **Recheck every ms at $Q\geq 0.08$** | **0** | **8.4 N** | **220 N** | **5.29%** |

The 1 kN rule works for the two H1 examples. It increases the largest difference from 3.42 to 4.34 kN on release 12 with 140 segments and from 68 to 365 N with the IFT 4 fit. Raising the threshold to 3 kN misses an earlier split on release 61793 at 0.04 N·s, increasing the difference from 183 N to 4.05 kN. Rechecking the local response keeps the step small when a single millisecond ends too soon.

The 0.08 rule activated on 56 of 206 observed UIAA splits across 30 setups. Both 45-segment runs stayed at 10 µs. The median absolute error in peak climber-end material force fell from 60.2 to 2.4 N. There are limits to the improvement.

- On release 11 with 140 segments the maximum difference was still 220 N, the climber-end peak was 118 N lower and the first low point 2.85 ms later than at 5 µs. On releases 7 and 23 with 70 segments at 0.04 N·s the maximum increased slightly (15 to 45 N and 121 to 125 N).
- The uniform 5 µs reference also has discretization error. In 12 checks against 2.5 µs the median maximum difference was 20 N and the largest was 184 N (release 12, 45 segments). These tests measure agreement between simulations. Physical accuracy would require separate evidence from measurements.
- None of the six route controls triggered refinement. The largest observed $Q$ there was 0.02744. Sampled histories and climber-end peaks were identical to the 10 µs runs, including their remaining differences from the finer reference. Refining every adjacent split would cost 8–13% extra calls on these routes. In this comparison, the two power-law routes with friction and both frictionless runs ended before the first low point. These controls check for unwanted activation during the recorded interval only.

## Other nominal steps and longer runs

The [step-size check](step-sizes.csv) repeats the two H1 cases, their 140-segment counterparts and the IFT 4 fit. All errors still use the same uniform 5 µs reference.

- At **5 µs**, only the two 140-segment runs triggered the rule. Their temporary 2.5 µs intervals changed the sampled mean by at most 4.1 N relative to uniform 5 µs.
- At **20 µs**, the original solver stopped with `ExcessiveRopeSubdivision` on both 140-segment runs. Using two 10 µs halves after a qualifying split allowed both to finish, but four of five cases still differed by more than 2 kN. Using four 5 µs intervals instead (`cap5`) brought the five maxima down to 24, 2, 36, 220 and 44 N in file order. The extra cost was 44–58% more calls than the nominal 61,000. The trigger and rechecks always used 20 µs.
- For other nominal settings, the proposed subdivision count interpolates or extrapolates from those three step sizes. Large steps can already introduce an error **before** the first qualifying split. This rule cannot repair that earlier motion.

The [four-second follow-up](four-seconds.csv) checks how long the rule stays active at 10 µs. It reproduces each shorter run exactly up to its original end time. The 70-segment H1 examples never activated again after their first catch. At 140 segments both runs reactivated around the second catch, last switching off at 2.31628 and 2.26267 s. The four route controls that had ended before their first low point reached it between 1.53 and 2.10 s. None triggered refinement in four seconds. Only the initial intervals have a uniform 5 µs comparison.

## Cost

[Native release timings](timings.csv) are medians of three serial runs in rotating order on the development machine. The clock covers the solver loop with no force recording, rendering or serialization. Only the adaptive variant pays for the external split detector. Small differences are sensitive to system load.

| Setup | 10 µs | Recheck at 0.08 | Uniform 5 µs | Extra step calls with rechecks |
|---|---:|---:|---:|---:|
| Release 11, 70 segments, 0.02 N·s | 3.59 s | 3.86 s | 7.24 s | 5.82% |
| Release 12, 70 segments, 0.04 N·s | 4.09 s | 4.34 s | 8.00 s | 1.31% |
| Default route, SLS | 4.01 s | 4.16 s | 7.94 s | 0% |

## Verification in the Rust core

The [H1a example](../../../crates/fall-cli/examples/split_refinement.rs) detected a split when a new node took the former nearest neighbour's place at a guide. It called `World::step` separately for each proposed subdivision. In H1b the [mesh controller](../../../crates/fall-core/src/world/adaptive.rs) reports the cut directly. The [clock](../../../crates/fall-core/src/world/refinement.rs) uses a span and its start or finish to identify the affected side, even if another guide disappears. It evaluates the final child after the nominal step succeeds. Only adaptive paths use this rule. The [interval loop](../../../crates/fall-core/src/world/step.rs) still resolves earlier end arrivals and stricter stability limits. A failed call discards the entire trial. [Regression tests](../../../crates/fall-core/tests/split_refinement.rs)

[Integrated results](integrated.csv) use **one public step per nominal tick**. For all 38 original 10 µs setups the recorded mean, climber-end material force and height matched the H1a prototype at every millisecond on the development machine. The two 140-segment runs showed the largest remaining sensitivity to the step among the five cases repeated at 20 µs. Their maximum absolute differences from the uniform 5 µs reference were 220 and 44 N. At the original 10 µs, none of the six ordinary route controls needed extra intervals.

| Case and damping | Original at 1.100 s | Integrated at 1.100 s | Uniform 5 µs at 1.100 s | Largest difference over 1.22 s, integrated vs uniform |
|---|---:|---:|---:|---:|
| Release 11 at 0.02 N·s | 5.900 kN | 8.061 kN | 8.069 kN | 17.93 N |
| Release 12 at 0.04 N·s | 4.826 kN | 8.232 kN | 8.233 kN | 6.56 N |

The [worker check](verify-worker.mjs) uses the rebuilt WebAssembly module, confirms its bytes are also in the direct-file bundle and checks the 40 FPS recording clock. The nine shared samples per release from 1.000 to 1.200 s agreed with the native [mean-force histories](catch.csv) to within 0.07 N.

[Paired native timings](integrated-timings.csv) compare release builds of the original and updated solvers in alternating order without recording. Median times over three runs were 3.56 versus 3.54 s on release 11, 3.66 versus 3.71 s on release 12 and 3.84 versus 3.87 s on the default SLS route. The differences fall within the observed timing scatter. The actual extra intervals are more informative. They numbered 7,100 and 1,600 for the two UIAA examples and zero for the default route.

## Reproduce the integrated comparison

Run from the root with Node.js, Rust, Python and NumPy. The first command builds the native example and runs 48 cases. The worker check uses the checked-in assets. After changing Rust, run `node crates/fall-cli/build-worker.mjs` to refresh them first.

```sh
python -B scenarios/comparisons/split-refinement/integrated.py
node scenarios/comparisons/split-refinement/verify-worker.mjs
python -B scenarios/comparisons/split-refinement/integrated.py --long
python -B docs/physics/plots/split_refinement.py
```

The [frozen force sample file](reference.csv.gz) contains the original solver's uniform 5 µs mean forces for all 38 setups and original 10 µs means for the two illustrated cases. Time is in milliseconds and forces in newtons. To refresh it, complete the historical study below and run `python -B scenarios/comparisons/split-refinement/integrated.py --freeze`. The optional `--long` check compares the internal intervals through two catches against the [four-second prototype runs](four-seconds.csv). Use `--timing` in a separate run to time both solvers. Plot generation also needs Matplotlib.

## Reproduce the original H1a study

The original experiment requires Git history containing revision `0247108`, Node.js, Rust, Python, NumPy and Matplotlib. The first command extracts the previous solver sources to `target/h1b-previous/` using `git archive` and builds the observer there. Your checkout stays on the current revision.

The study regenerates the 38 inputs and executes 289 runs with five workers. Allow several minutes. Intermediate inputs and force histories stay in `target/split-refinement/`. Run the timing command separately while the machine is otherwise idle.

```sh
python -B scenarios/comparisons/split-refinement/study.py
python -B scenarios/comparisons/split-refinement/step_sizes.py
python -B scenarios/comparisons/split-refinement/four_seconds.py
python -B scenarios/comparisons/split-refinement/plots.py
python -B scenarios/comparisons/split-refinement/study.py --timing
```

- [Results](results.csv) include step calls, actual internal intervals and force errors against the same 5 µs reference. RMS uses all 1 ms samples. The end peak uses every integration step up to the first upward velocity or the end of the run. A blank bottom time means the climber is still descending. `starts` counts qualifying splits, including overlapping ones. `renewals` counts extensions without a split.
- [Split observations](splits.csv) cover the 0.08 strategy. Guide numbering starts at one, `in` faces the belayer or anchor and `out` faces the climber. The listed unloaded length identifies the piece. The ratio uses its stretched length.
- In [study.py](study.py), `base`, `half` and `quarter` use uniform steps of 10, 5 and 2.5 µs. `local`, `loaded` and `high` use a single 1 ms block at thresholds of 0, 1 and 3 kN. `watch` and `watch8` recheck at 0.04 and 0.08. Selected 1 kN checks also use a 100 ms block (`retained`), 0.25 or 5 ms (`short`, `long`), or four subdivisions for 1 ms (`small`).
