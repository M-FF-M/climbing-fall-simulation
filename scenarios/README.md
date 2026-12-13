# Resolved fall scenarios

[default-fall.v1.json](default-fall.v1.json) describes the instant of release in the archived default fall. A host can read this JSON directly, with no jitter, form defaults or ZIP extraction. The positions, material and run settings belong to the simulation. The site's existing file picker reads playback files. [JavaScript reference capture](../baselines/js-sls/README.md) · [Physics handbook, p. 90](../docs/physics/physics.pdf#page=90)

The [four-second default-fall comparison](comparisons/default-fall/README.md) pairs the Rust and JavaScript harness heights and forces every millisecond and measures the first catch and rebound from this release.

The [three-engine runtime comparison](comparisons/runtime/README.md) uses the first 1.4 seconds of that release. It times the solver, frame delivery and playback separately in the browser and the local application.

The [UIAA-style rating comparison](comparisons/uiaa/README.md) uses the resolved 80 kg fall and its independent hanging reference to compare raw impact, filtered impact and dynamic elongation.

The [UIAA force-drop investigation](comparisons/uiaa-damping/README.md) compares bend damping of 0.02 and 0.04 N·s with the default power-law fit. It traces a loss of tension to rapid rope passage oscillations after a mesh split and checks the same split with smaller steps.

The [split refinement study](comparisons/split-refinement/README.md) tests when to reduce the time step after a split and how long to keep it small. It covers 32 UIAA setups and six route controls, with [force curves](comparisons/split-refinement/comparison.png) and native timings.

The [static gauge comparison](comparisons/static-elongation/README.md) replays the force-controlled specimen directly from the archived load schedule and compares its two readings with the fitter's equilibrium relation.

The [five-draw comparison](comparisons/staggered/README.md) follows the same release through sling-mounted eyes with and without friction. It pairs passage, end forces, eye loads and bolt reactions for three seconds.

The [grounded-belayer traverse](comparisons/free-ends/README.md) follows a bare tip through four draws under the rope's own weight. It compares release times, tip landing and rope shapes across the original JS capture and four Rust integrations.

The [frictionless fall refinement study](comparisons/frictionless-convergence/README.md) compares five Rust runs with independent changes to the integration step and the initial rope spacing. It records catch and rebound, plane and sling constraint errors, and integration time.

The [rope-law comparison](comparisons/rope-laws/README.md) runs the signed SLS and its ratings-matched power law on the same five slung draws with friction and bending at the eyes. It records first catch, rebound, rope passage and loads on each moving eye and its bolt.

The [native and WebAssembly comparison](comparisons/native-wasm/README.md) runs the fitted five-draw fall on both targets with identical input, compares physical frames and solver-step events, and times integration separately from recording and copying results.

The IFT drop 4 specimen runs in two 3D setups. The archived norm rig gives measured and simulated force–elongation loops for two catches. The four-draw gym fall runs for four seconds with wall-mounted bolts and swinging eyes. [Norm-fall data and interpretation](comparisons/ift-drop4/README.md) · [100 FPS gym replay](../captures/rust-gym/README.md)

## Check the initial state

From the repository root, with Python and the installed Rust toolchain on the path, run

```sh
python -B scenarios/check_default.py
```

The checker reads the archived material bodies, first playback frame and first force sample. It loads the scenario into the native Rust world and samples it at time zero. It checks the reference clock, gravity, both planes, every vertex and velocity, nodal and piece masses, unloaded lengths, Maxwell strains, threading order, signed endpoint and strand forces, and the three Cartesian components of each eye load.

To print the native node, piece and guide rows for a scenario independently of the archive, run

```sh
python -B scenarios/scenario.py scenarios/default-fall.v1.json
```

To rebuild a scenario, run `python -B scenarios/check_default.py CASE --regenerate` with Node.js also on the path. Choose `default-fall`, `uiaa-fall`, `uiaa-hanging`, `staggered`, `staggered-frictionless` or `free-ends`. The importer reconstructs the JavaScript world from the saved coordinates, verifies the five physics-script hashes recorded with the source run, and extracts the initial spring lengths and mass shares. The checker verifies the candidate before writing the JSON. [JS importer](from-sls-archive.cjs) · [Host reader](scenario.py) · [Rust world construction](../crates/fall-core/examples/fixtures/resolved_scenario.rs)

## Resolved scenario fields

The format `fall-scenario` describes an initial-value problem. Version 1 supports one signed SLS rope with two tied ends, stationary planes, optionally threaded eyes and equilibrated initial material memory. Version 2 adds an optional `sling` field on a guide. Its `bolt_position_m` gives the fixed support coordinates after the archived release's wall projection, and `length_m` gives the nominal reach. The corresponding body gives the moving eye's centre and bare mass. Arrays of coordinates and velocities use world axes in the order `[x,y,z]`. Positive x points horizontally away from a vertical wall, positive y is up, and positive z is sideways along the route. Positions are in metres, velocities in m/s and masses in kg.

Both ends of every sling, including the belayer tether, must start on the allowed side of every supplied plane. A gap of zero is permitted. Rust rejects an invalid attachment before recording the release. The UI places a low eye on the floor before it computes the rope path and exports the resulting coordinates. [Sling geometry](../docs/physics/physics.pdf#page=108)

| Field | Physical meaning and reader convention |
|---|---|
| `id`, `source` | Scenario name and provenance. The default names the repository archive, its run member and the SHA-256 of that member's uncompressed bytes. Reading a scenario into Rust uses the physical fields alone. |
| `run` | `step_s` is the nominal integration interval. `duration_s`, `capture_interval_s` and `force_average_s` give the run length, time between saved samples and trailing force window. Keep raw signed spring forces separate from averaged body-force magnitudes. |
| `gravity_m_s2`, `planes` | Gravity in m/s². Each stationary frictionless plane has an ID, a unit normal **n** pointing into the allowed region, and a signed `offset_m`. A point **x** may occupy **n** · **x** ≥ offset. For the default 10° overhang the wall meets floor level at x = −0.5 m. |
| `bodies` | Named attachments with `motion`, `position_m`, `velocity_m_s` and `bare_mass_kg`. A moving body's inertial mass is its bare mass plus its nodal rope share. Fixed bodies use zero bare mass and zero velocity. A draw identifies the carabiner eye. |
| `rope.ends`, `rope.guides` | Body IDs follow the material from belayer to the other end. A tied harness uses `kind: "tied"`. Version 3 also supports `kind: "bare"` for a tip that can clear an eye. Its moving body's `bare_mass_kg` counts toward the rope's total mass and is omitted from the adjacent piece's shares. Each eye has dimensionless static and kinetic capstan coefficients and an initial sliding speed in unloaded m/s. Eyes start at rest with zero accumulated travel and loss. `guide_contact_length_m: null` selects the archived freely turning eye. |
| `rope.material` | All scenario versions accept `signed-sls` with `model_version: 1`. Its coefficients are instantaneous compliance in N⁻¹, equilibrium stiffness fraction, and Maxwell relaxation time in seconds. `"equilibrated"` sets each dashpot to the piece’s actual initial strain. Version 4 also accepts the fitted law below. Both laws take axial and transverse damping in N·s before division by unloaded length and flexural rigidity in N·m². |
| `density_kg_m`, `rest_length_m`, `slack_m` | Nominal line density, total unloaded length and difference between unloaded length and the initial routed contour. They cross-check the explicit mesh. Slack has already been included in the piece lengths. |
| `mesh.nodes` | Ordered geometric vertices. A `body` reference uses that attachment's position and velocity. An interior rope node supplies both vectors directly. Each guide occurs once, at the common end of two spans. |
| `mesh.pieces` | Entry i connects nodes i and i+1. `rest_length_m` is its individual unloaded length. `end_mass_kg` gives its two contributions to the preceding and following nodes. `source_segment` is the zero-based JS material segment for tracing this capture. |
| `mesh.nominal_piece_m`, `mesh.policy` | Nominal unloaded spacing for later mesh changes. Actual strains use the individual piece lengths. `adaptive` enables the Rust split/merge policy and `fixed` holds the spatial mesh fixed. The archived JS engine has its own split/merge rules. |

### Fitted power-law material in version 4

Set `rope.material.model` to `"fitted-power-law"`, `model_version` to `1` and `initial_memory` to `"recovered"`. Every piece starts on the initial branch with zero retarded strain, including pieces already stretched by the release geometry. Supply the six coefficients at full precision. The names in the middle column belong to the Phase C fitter’s `material` result. [Fitter output](../crates/fall-wasm/ratings.mjs) · [Resolved specimen](ift-drop4.v4.json)

| Scenario field | Fitter field | Physical meaning and unit |
|---|---|---|
| `K_N` | `forceScaleN` | Force scale of the fast spring in N. Its tensile force is K times elastic strain raised to p. |
| `p` | `exponent` | Dimensionless exponent of the fast spring. |
| `Kr0_N` | `initialStiffnessN` | Retarded spring stiffness before the first impact, in N per unit strain. |
| `Kr1_N` | `softenedStiffnessN` | Retarded stiffness after softening, in N per unit strain. It lies strictly between zero and `Kr0_N`. |
| `tau_s` | `recoveryTimeS` | Retardation time in seconds at unit mobility. |
| `b_s` | `shorteningFactorS` | Shortening coefficient in seconds. On a taut rope the mobility increases by this coefficient times the shortening strain rate in s⁻¹. Zero turns off the increase. |

`K_N`, `p` and `tau_s` must be positive, and `b_s` must be nonnegative. Each piece switches to the softened branch on its first rising crossing of twice the standard 80 kg test weight (1,569.064 N). This threshold is part of model version 1 and applies at any scene gravity. The spatial law also uses the core’s reference compressive stiffness below zero total strain. The scenario supplies bending rigidity, guide bearing length and spatial damping separately. [Material reader](../crates/fall-cli/src/scenario/material.rs) · [Spatial axial response](../crates/fall-core/src/world/axial.rs)

To regenerate the resolved IFT drop 4 specimen from the archived norm-fall release and the two-catch fit, run `python -B scenarios/ift_specimen.py` from the repository root. [Fit table](../docs/physics/rope-models/two-catches.csv) · [E9 spatial comparison](comparisons/ift-drop4/README.md)

### Belayer tether in version 5

The optional top-level `belayer_sling` has the same `bolt_position_m` (three world coordinates in m) and `length_m` as a guide mount. The start of the rope must be tied to a moving body, and the bolt must be within reach of its initial position. The bolt is a separate fixed support. The rope path and its unloaded length exclude the tether.

The recorder links `bolt:belayer` to the start of `sling:belayer` and the harness to its finish. The bolt receives the positive reported impulse vector. The harness receives its opposite. [Load definitions](../docs/capture-format-v1.md#fixed-bolt-loads)

### Preparation before release in version 6

The optional `run.settle_s` is the duration of a hold in seconds. Missing or zero retains an immediate release. For a positive duration, both ends must be tied. The solver rounds the interval to the nearest whole number of steps (at least one). Initialization is synchronous, with a ceiling of ten million preparation steps. Both harnesses and every draw are held fixed. The rest of the rope evolves under the ordinary material law and gravity. The original mesh in the input describes the start of the hold.

The recorded time origin follows the hold. `run.settledBeforeRelease_s` in the capture gives its actual duration, while `lastSolverTime_s`, frames, force windows and events refer to the fall alone. Stopping at zero still returns the prepared release. [Comparison and reproduction](comparisons/settling/README.md)

## Values to review in the default fall

The 70 original material segments run between 71 material nodes. Each of the three eyes divides one segment into two elastic intervals. Rust therefore has **74 distinct vertices and 73 pieces** in four spans. The route has a length of **6.122429630 m**, an unloaded length of **6.222429630 m**, and **0.385790637 kg** of rope. The first and last interior nodes carry one and a half nominal segment masses (8.2669 g). Other material nodes carry 5.5113 g. The harnesses retain exactly 70 kg each and the eyes carry no rope mass.

| Draw in traversal order | JS segment (zero-based) | Unloaded length before / after eye within segment | Material distance from belayer |
|---|---:|---:|---:|
| 1 | 19 | 12.720 / 76.172 mm | 1.701665492 m |
| 2 | 38 | 37.227 / 51.665 mm | 3.415117145 m |
| 3 | 57 | 72.192 / 16.700 mm | 5.139027148 m |

At release, each JS segment sends half its mass to each outer material node, except at the harness ends. Where an eye divides a segment, each adjoining piece therefore carries half the source segment's mass on its outer node. This reproduces the archived nodal inertia even for an off-centre division. Spring lengths still follow the material coordinate. For each piece, strain is (current length − unloaded length) / unloaded length. With the Maxwell arm relaxed, the equilibrium spring gives **−122.057414 N** at the climber. Negative denotes compression.

The recorded reference uses **10 µs** nominal steps, **1 ms** samples, a **50 ms** force window and **4 s** duration. The earlier Phase D replays placed 70 roughly equally spaced Rust pieces on the four spans and used their own integration and capture settings. E1 preserves the individual material nodes and the short pieces beside each eye for the Phase E comparison. Initial agreement also leaves a specific difference to examine during motion. JavaScript uses the mass of the whole crossing segment in its guide acceleration, while Rust uses half the combined mass of the two adjoining pieces as its sliding mass. [JavaScript guide calculation](../resources/physics-engine/physics.js) · [Rust guide passage](../crates/fall-core/src/world/passage.rs)
