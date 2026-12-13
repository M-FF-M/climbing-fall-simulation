# Proposed fall capture format

**Approved in F3 on 2026-12-11.** Save each new replay in one file with a readable JSON manifest, an index and independently gzipped groups of frames. Keep numeric histories in lossless binary columns. Use the same format for a three-frame stopped run and a full fall. Keep accepting existing JSON replays. The examples below explain the design decision. [Version 1.0 specification and reference fixture](capture-format-v1.md)

## What this buys us

| Complete replay | Frames | Original JSON, gzipped | Indexed binary prototype |
|---|---:|---:|---:|
| JS default fall | 4,001 | 8.64 MiB | 6.04 MiB |
| JS free end clearing four draws | 12,001 | 22.45 MiB | 16.34 MiB |
| Rust gym fall | 401 | 1.73 MiB | 1.27 MiB |
| Stopped run | 3 | 8,332 bytes | 11,886 bytes |

These are whole-file measurements of the F2 prototype on the same recorded data. On the free-end fall an indexed JSON alternative took 21.25 MiB. It offered easy inspection of the decompressed numbers and fast seeking. Binary saved another 4.91 MiB on that fall. A local Node reader opened the binary replay at its midpoint in 18.3 ms. Reading the entire binary replay into frame objects took 1.58 s. The current UI builds all graph histories up front, so the midpoint timing applies to a viewer that can defer that work. [Reproduction, timings and limitations](../captures/format-study/README.md)

**Short captures.** Use one partially filled group, with no padding to 128 frames. The stopped fixture paid 3,554 bytes over gzipping the original JSON. I would accept that cost to give converters, native tools and the browser one set of reading and writing rules at every recording length. Ordinary JSON remains an import path. The final encoding may differ slightly in size once the full manifest and index are specified.

## What goes in the file

| Part | What a writer records | How a reader uses it |
|---|---|---|
| Manifest | Container version, producer, coordinate system and units, object IDs, roles, display order, static scene geometry, channel definitions, optional presentation and features required for each operation. | Inspect the recording without inflating the trajectory. Each channel identifies its owner, unit, shape, clock and physical meaning. A rope tension in N and a carabiner reaction impulse in N·s remain distinct. |
| Index | For each group, its frame range, time range and the location and length of its compressed bytes. Start with up to 128 frames per group. | Locate a frame by time or by index and decompress one group. Writers may use shorter groups. |
| Frame groups | Explicit sample times, point positions, ordered rope and sling vertices, and recorded observations. Store constants once and give sparse channels an explicit presence map or list of sample indices. Use length-delimited fields. | Reconstruct the recorded frame and its graphs, including a missing observation, an observed zero, trailing means with their windows, and recorded solver-step maxima. A reader can skip an unfamiliar field. |
| Events and scene changes | Stable object and attachment IDs, lifetimes and ordered, timestamped changes. Each group can recover its starting scene from the manifest and a group-local starting state or reference. | Seek past a topology change without scanning every preceding frame. Keep the event's solver time even when it falls between display frames. |
| Optional rerun inputs | Actual engine and law versions, fitted coefficients, resolved release after randomization, constraints, solver and capture settings, and provenance when available. | Replay uses the recorded shapes and loads. Rerunning additionally requires the corresponding inputs and supported physics. Preserve known legacy metadata such as `rustCapture.axial_fit` even if an older UI setting names another law. |

**Precision and clocks.** Use little-endian 64-bit floats for sampled physical values and times. The reversible byte shuffle from F2 improves compression while preserving the original bits, including signed zero. Integer counts and offsets delimit variable-length arrays. Store the requested duration, last accepted solver time, sample times and outcome independently when known. For the stopped fixture the solver reached 0.02402 s and the last picture is at 0.020 s. A converter reading only that file leaves the original request and outcome unspecified. [Stopped-run evidence](capture-requirements.md#a-stopped-run-has-more-than-one-end-time)

**Appearance.** For a new capture, store a versioned default style by role and optional overrides for color, drawing radius, line width and order. A converted capture preserves the original appearance, including per-frame changes and alpha, with common values stored once. Rope diameter used for contact belongs with the physical parameters. A change to the viewer's preferred stroke width should have no effect on a rerun.

## Worked example using the gym rope

The first change in vertex count in the 100 FPS gym recording occurs between frames 5 and 6, counting the release as frame 0. Both carry the same rope ID, `rope [42]`. Consider just these two frames, with offsets measured from the first vertex of the pair. [Original replay](../captures/rust-gym/gym-ift4-100fps.json)

| Frame | Recorded time (s) | Vertices | Vertex range, end excluded |
|---:|---:|---:|---|
| 5 | 0.05 | 71 | [0, 71) |
| 6 | 0.060000000000000005 | 72 | [71, 143) |

The writer stores the three vertex offsets `[0, 71, 143]` alongside 143 ordered XYZ triples in metres. To draw frame 6, the reader takes triples 71 through 142 and joins consecutive points. Its last triple is approximately `(0.910955, 6.282559, 0.100000)` m. Only the printed example is rounded. This reconstructs the bend without inferring which segment split or when the solver split it. A vertex index belongs to its own frame. For playback across a mesh change, show the recorded polyline at each sample and avoid interpolating vertices by index. A future study needing piece identity or material history could add channels for those quantities.

## Worked example of a future sling breaking

Suppose samples are recorded at 1.230 s and 1.240 s and the solver records a sling break at 1.234 s. The following is an illustrative recording rule for a future capability.

| Time | Recorded change or sample |
|---|---|
| 1.230 s | The intact sling connects the bolt and the carabiner. Its recorded polyline supplies its shape. |
| 1.234 s | End the intact sling's lifetime. Introduce two polylines with fresh IDs. One fragment remains attached to the bolt and one to the eye. Both have a free tip. Keep the carabiner ID and the existing rope threading until a separate event changes them. |
| 1.240 s | Save the two fragment shapes and the eye position. Seeking directly to this frame shows both fragments. |

An event takes effect at its recorded time. Events sharing a timestamp have an explicit order, and a frame at that time shows the state after those events. If exact geometry at rupture matters, the writer can emit an additional frame at 1.234 s. Otherwise the file gives the event time and the next sampled geometry. The reader should avoid interpolating across the break. A viewer that understands the basic polyline lifetimes can display both fragments even if it has never heard of this failure law. Predicting the break on a rerun requires the law, threshold and applicable load definition.

## How readers handle future additions

- Give the container, each physical model and each channel definition independent versions or stable identifiers. Keep an existing channel's units and meaning fixed. Add a new identifier when its meaning changes.
- A newer reader opens an older capture with the older definitions. A newly introduced quantity can be marked unavailable. An older reader can skip an optional torque or damage channel and carry its original metadata, bytes and references through a rename and re-save.
- Declare required features separately for playback and rerunning. If a reader lacks a required feature, identify the feature and affected operation before offering that operation. For example, an unknown contact law can prevent a rerun while leaving recorded playback available. An unknown geometry essential to playback with no faithful fallback must be reported before a frame is shown. An incompatible container major version requires a compatible reader.
- If an edit would invalidate references in an opaque extension, such as trimming its time range, report that limitation and preserve the source file. Legacy conversion writes a new file, retains unfamiliar producer metadata and preserves the presence of original fields.

F2 tested an optional torque series and separate feature checks for playback and reruns. The sling example shows how a later producer could use these rules. The owner approved the indexed binary layout, lossless precision, appearance and extension rules, including the single-group policy for short captures. [Compatibility checks](../captures/format-study/README.md#fidelity-and-future-capabilities) · [Phase F plan](../DEVELOPMENT_PLAN.md#phase-f-discuss-the-capture-format-then-implement-conversion)
