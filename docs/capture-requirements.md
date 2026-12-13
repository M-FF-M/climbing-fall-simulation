# What a fall capture needs to preserve

Phase F1 examined the files the project already ships and the browser paths that create and read them. A replay should let someone watch the recorded fall, inspect its graphs and step to the same catch. Repeating the calculation also requires the resolved release and the equations that produced it. A useful file can provide either or both capabilities. The requirements below guided the F2 comparison and the approved F3 design. [Version 1.0 specification](capture-format-v1.md) [Development plan](../DEVELOPMENT_PLAN.md#phase-f-discuss-the-capture-format-then-implement-conversion)

## Legacy saves examined in Phase F1

This section describes the original JSON writer. The current site [saves compact recordings](capture-format-v1.md#save-a-recording) and still opens the entries below.

| Source | Contents and behavior |
|---|---|
| Download from the site | A JSON object with ISO `date`, `configuration` and `result`, an ordered array of frames. A frame has `time` in seconds and a `bodies` array. The file picker reads a single JSON file. The configuration's `version` and `versionDate` describe the application. |
| Browser auto-save | The origin's `localStorage["auto-saved-results"]` contains a JSON array, newest first. An entry has the same fields as a download. The application admits entries up to 1,572,864 JavaScript string code units in serialized form, normally retains the latest three, and can still fail at the browser quota. This limit measures the whole entry before insertion into the list. |
| Named browser save | `localStorage["saved-results"]` contains a separate newest-first array. Each entry also has a user-supplied `name`. The browser quota applies. Preserve the name, date, order and list membership if migrating a browser library. A single downloaded replay has no such library membership. |
| JS baseline ZIP | The extracted `*-replay.json` has `configuration` and `result`. The adjoining `*-run.json` holds provenance, resolved setup or fixture schedule, and diagnostics. The `*-channels.csv` holds numerical series. In the free-end ZIP, for example, the run record gives clip-exit times at solver cadence and an empty draw CSV field means the rope has cleared the eye. Exporting just the replay cannot recover those event times. |
| Rust replays | The same frame structure supports the existing viewer. Some files add `rustCapture`, with producer-specific material, timing or event metadata. The gym configuration names the legacy JS SLS model while `rustCapture.axial_fit` gives the power law actually simulated. The old JSON writer dropped this top-level metadata on re-save. The compact writer preserves it. |

The browser restores a body given as a JSON string or as an already parsed object. It recursively restores color values for drawing. Two bodies in one frame can have different encodings. The file and browser readers share this restoration step. At the outermost level each local-storage value is itself a string containing the whole list. [Storage manager](../resources/user-interface/storage-manager.js) · [File and browser loaders](../resources/user-interface/setup-workflow.js) · [Baseline member descriptions](../baselines/js-sls/README.md#read-the-comparison-data)

## What the actual frames contain

The inventory covered all nine JS baseline replays and six Rust JSON replays, **61,007 frames** in total. The counts below are vertices of the main rope, including its ends. Slings have their own polylines. Byte counts cover the replay alone. The compressed figures are the ZIP member's actual compressed bytes.

| Representative replay | Frames | Bodies per frame | Main rope vertices | Replay bytes | Compressed bytes in ZIP |
|---|---:|---:|---:|---:|---:|
| JS default | 4,001 | 6 | 71–74 | 27,759,301 | 9,059,481 |
| JS free end clearing four draws | 12,001 | 15 | 57–61 | 95,851,178 | 23,534,975 |
| Rust gym fall | 401 | 15 | 71–98 | 5,616,138 | — |
| Rust slung-draw preview | 193 | 12 | 71–94 | 2,389,122 | — |
| JS static gauge window | 14,001 | 3 | 2 | 11,366,794 | 770,315 |

The gym's four slings each have 13 vertices in every frame. Its bolts have positions and drawing styles. Its eyes also have vector rope loads in N, and the slings have a mean load in N and a vector impulse on the bolt in N·s. The JS default saves just geometry for its lowest two draws. In the free-end baseline even a cleared carabiner remains visible. In the static gauge replay, bodies named `belayer` and `climber` are fixtures. Preserve identity, display name, physical role when known, and drawing order separately. [Gym replay](../captures/rust-gym/README.md) · [Free-end and static fixtures](../baselines/js-sls/README.md)

All 15 files use object-valued bodies, retain the same body order from frame to frame and have constant styles per body. The separate browser compatibility fixture below exercises a string-valued body, alpha color, changing radius and line width, and a missing speed. To inspect representative files from the repository root, run the following command. Add `--details` to see per-body field counts, styles, order changes and the envelope keys. [Read-only inventory script](../captures/inspect_legacy.py)

```sh
python captures/inspect_legacy.py baselines/js-sls/default-fall.zip baselines/js-sls/free-ends.zip captures/rust-gym/gym-ift4-100fps.json captures/legacy-fixtures/stopped-mixed-bodies.json
```

## Playback requirements

| A viewer must reproduce | Information to retain |
|---|---|
| Animation, pause and single-frame stepping | Actual ordered frame times, nominal capture rate, scene axes and units, body identity and display order. Store each point's XYZ position and each rope or sling's ordered XYZ vertices for that frame. Remeshing changes the vertex count. A vertex index alone cannot identify the same piece of material across frames. |
| Wall, floor and setup summary | The existing viewer reconstructs barriers and setup values from form settings. This can introduce fresh release jitter into the displayed fall factor. Preserve the original settings on import. Newly recorded runs should supply the actual barriers, gravity and resolved summary values so opening a replay never needs a new simulated release. |
| Five graph types | Height uses the vertical position. Force uses current and trailing-average force with its window (the graph places the mean at the window midpoint). Energy uses kinetic, potential, elastic and overall energy in J. Speed is stored in m/s. Hysteresis pairs the captured rope elongation in m with `forces.climberStretching` in N at the same time. The UI groups series by body index and uses names and colors for legends. Preserve recorded values, order and field presence. An absent observation and a measured zero give different graphs. |
| Running and final statistics | Keep recorded maxima for speed, window-averaged body force, rope force and end tensions, and relative elongation when present. The live runner updates statistics at physics cadence. A peak between frames cannot be reconstructed by taking the maximum over replay samples. The energy total plotted across bodies can be recomputed from the individual saved values. |
| Appearance | The legacy fields are `visibleState.color`, `radius` and, on polylines, `thickness`. The color loader accepts RGB/RGBA strings, hex strings and component arrays. A common per-body style plus occasional frame overrides can preserve legacy appearance efficiently. New captures can use role defaults and optional presentation overrides. Keep physical dimensions such as rope diameter or guide bearing length in the simulation data. |

Preserve the producer's measurement definition alongside units. Net body-force magnitude, rope tension, a vector load on an eye and a reaction impulse are different quantities. Keep accepted-step event times and averaging intervals when supplied, even if they fall between frames. Object IDs are scoped to a recording. The same display name can appear on several objects. [Frame construction](../resources/user-interface/simulation-view.js) · [Canvas drawing](../resources/user-interface/graphics.js) · [Graph definitions](../resources/user-interface/graphs.js) · [Statistics](../resources/simulation-runner.js)

### A stopped run has more than one end time

In an isolated browser profile, a one-second JS fall used 10 µs integration steps and 100 FPS. For repeatability the check yielded every 1,201 solver steps and clicked the site's **Stop** button after the first batch. The solver returned at **0.02402 s** after the second batch. The saved frame times were **0, 0.010 and 0.020 s**. Auto-save, named save and the file export contained identical frames. The UI replaced the requested duration with the integrated duration and discarded the completion flag. On reload it displayed the capture as completed.

The named entry reopened from the browser list. For the compatibility fixture, we changed the middle frame of the exported file. The climber snapshot is a JSON string with color `#4080c080`, radius 0.123 m and no speed field. The rope has drawing radius 0.019 m and line width 0.045 m. **Load from file** opened it, and re-export retained the styles, alpha 128/255 and the missing speed. A separate load and re-export of the actual Rust gym file retained all 401 frames and dropped its top-level `rustCapture`. [Three-frame file for testing conversion](../captures/legacy-fixtures/stopped-mixed-bodies.json)

New captures should record requested duration, last accepted solver time, actual sample times and outcome (such as completed, stopped or failed) when known. A windowed capture also needs the time origin in its source run. The static gauge maps playback 0–14 s to test time 868–882 s. The Rust preview carries a four-second plan and 1.92 s of frames. In a legacy import, keep an unavailable outcome or requested duration unknown. A last frame before the requested end can also arise from the normal capture cadence. Preserve a lone release frame if the user stopped before the second sample. [Stop and capture clocks](../resources/javascript-fall-simulation.js) · [Save and reload behavior](../resources/user-interface/layout.js) · [Static window exporter](../baselines/js-sls/static_view.py) · [Rust preview](../captures/rust-default/README.md)

## What a reproducible rerun adds

- **Resolved release.** Record positions after jitter, velocities, masses and constraints, geometry of wall and floor, rope ends and ordered attachments, slack, unloaded piece lengths and mass shares, guide motion and friction, sling lengths and the initial material state or its deterministic initialization rule. Fixed fixtures, moving guides and bare tips with their own mass must remain distinguishable.
- **Equations and controls.** Identify the engine, solver and material versions with their actual coefficients and units. Include gravity, damping, bending, mesh and integration policies, capture schedule, averaging windows, prescribed loads and motion. For a fitted rope, keep the resulting coefficients even when ratings and fitter provenance are available. For provenance, record the implementation revision or hash and relevant build/target details. Numerical tolerances may still be needed across targets.
- **Provenance on import.** Retain supplied run records or identify an exact accompanying scenario and material by content. A seed is useful only with the matching generator and input. Form settings and displayed coordinates alone leave out velocities, reference lengths and internal strain. A converter can truthfully produce a replay from such a file. Restarting from an arbitrary later frame would additionally require a solver checkpoint and material histories at that time.

[Resolved scenario fields](../scenarios/README.md) · [JS recorder and replay checks](../baselines/js-sls/check-archives.cjs) · [Native/Wasm differences](../scenarios/comparisons/native-wasm/README.md)

## Extending a capture without replacing the format

The proposal is to keep a small, stable description of time, units, identities and how to locate data. Object kinds, measured channels, events and rerun models can then evolve independently. These are compatibility rules for evaluating the candidates, independent of JSON keys, byte layout or compression.

1. **Give quantities stable meanings.** An added channel has a distinct identifier, owner (run, body, attachment or piece), unit, shape, clock and physical definition. Include coordinate frame and averaging interval when applicable. A breaking change of meaning gets a new identifier or incompatible version. Keep application release, container version and model version separate.
2. **Make additions discoverable and skippable.** A reader can locate the end of an unfamiliar field or block and find the next known one. It can open known trajectories when an optional measurement or rerun model is unfamiliar. Declare which capabilities are required for each operation. If an unknown feature is essential to faithful playback, identify it before showing that view. In the reverse direction, a newer reader opens an older capture with the older definitions. A subsequently introduced measurement is unavailable unless the old recording already supplies enough information to derive it.
3. **Allow the scene to change.** Relate objects and attachments through stable IDs. Support time-bounded existence, ordered connectivity changes and timestamped events, with an explicit order when events coincide. Keep generic point/line geometry available where it faithfully represents the result. For example, a broken sling can end at its break event and the two free ends can have distinct IDs. An older viewer can replay their recorded geometry if it understands those lifetimes. An unfamiliar damage channel can be skipped. A rerun needs the applicable failure law and threshold.
4. **Preserve data through an older tool.** An ordinary open-and-save or lossless conversion should carry unfamiliar optional metadata and payloads through with their references intact. If an edit such as trimming time or removing a body would invalidate an opaque extension, preserve the original and report the limitation. Changing an existing file's meaning merely by viewing or resaving it would repeat today's loss of `rustCapture`.

F2 exercised both candidate readers with an extra optional torque quantity, an unfamiliar **required** playback feature and an unfamiliar rerun-only model. Both preserved the known series and the optional data through a rename and re-save, and named the unsupported operations. Articulated figures could later add joints and orientations while retaining a point-and-line fallback. A faceted wall could add surface geometry and a contact model, with the latter required only to rerun the fall. These compatibility results and size measurements informed the F3 decision. [F2 benchmark and compatibility checks](../captures/format-study/README.md)
