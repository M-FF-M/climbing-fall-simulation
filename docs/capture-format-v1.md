# Fall capture format 1.0

A `.fallcap` file contains a UTF-8 JSON manifest, a frame directory and independent gzip streams of numeric columns. Opening a local file requires only its header and directory. Displaying one frame requires at most one group. Every recording uses this layout, including a single release frame. The reference codec runs in Node with built-in modules. [Format decision and measurements](capture-format-proposal.md) · [Reader and writer](../captures/codec/capture.cjs)

The native `fall run` command produces this format directly from a resolved Rust simulation. A stopped run carries the same rerun input as a completed run and records the last accepted solver time. [Native runner](../crates/fall-cli/README.md)

## Open a recording in the simulator

Choose **Load from file** on the first setup screen. You can open either a JSON replay or a `.fallcap` file. The browser reads the selected file locally, including when you open `index.html` directly. Compact recordings require the browser's gzip `DecompressionStream`. The viewer checks the header, directory and playback requirements, inflates one group at a time and retains all decoded frames for the graphs. Large recordings therefore still need memory for the full trajectory. [Browser reader](../resources/capture-reader.js) · [Replay preparation](../resources/user-interface/replay.js)

Playback uses the sampled positions and clock, the recorded scene planes or legacy wall and floor settings, and any appearance overrides. A solver stop between samples leaves the last frame visible until the stop time. A legacy duration alone leaves the outcome unknown. Playback works independently of whether the current host can run the recorded material model.

## Fixed bolt loads

In a new slung run, each bolt carries its own force channels in N. Rust uses the sling tension averaged over the last solver step. The sling also retains its impulse vector in N·s. The JavaScript sling has mass and elastic joints. Its bolt load is the magnitude of the applied force plus the velocity correction impulse divided by the step duration. A loose JavaScript sling can therefore exert a small force.

The bolt graph shows the trailing mean of these step loads, centred in time. The table gives its largest value measured at solver cadence through each saved frame. Before release the bolt load is taken as zero. A short catch can raise the table maximum between plotted points. Dividing a catch impulse by a shorter interval gives a larger mean, so compare values at the same averaging duration. For older files with only sling forces the graph keeps the recorded sling trace.

## Save a recording

Use the save icon beside the playback controls or **Download .fallcap recording** in **Settings & Menu**. The menu also accepts a name for a browser copy. These controls work for a completed run and for the frames available after **Stop**. If the browser runs out of storage, playback and download remain available.

The browser's existing `saved-results` and `auto-saved-results` lists accept a mix of original JSON entries and compact entries. A compact entry has a `date`, a `fallcap` string containing the complete file encoded as base64 and, in the named list, a `name`. A browser name labels the library entry and leaves the original file unchanged. Opening a recording leaves both lists untouched.

Automatic saves retain the three most recent successful entries. The existing limit is 1,572,864 UTF-16 code units per serialized entry. The current timestamp and JSON wrapper cost 48 characters. Base64 uses four characters per three bytes rounded up to a full group, so a file of **1,179,612 bytes** just fits. Named saves are subject to the browser's storage quota. A failed insertion leaves the previous list in place. [Storage code](../resources/user-interface/storage-manager.js)

The viewer reuses a single file across the save controls. The source determines how it obtains the bytes.

| Source | Recording contents |
|---|---|
| Loaded `.fallcap` or native service | Copies the original bytes, preserving unknown optional fields, compression and the recorded rerun input. |
| Imported JSON | Converts the original envelope and raw frames before any viewer defaults or color conversions. Keeps legacy body strings, style overrides and extra metadata such as `rustCapture.axial_fit`. |
| Browser Rust | Stores the run clock, scene, event and attachment tables from the worker. The rerun input is the resolved `fall-scenario` supplied to the worker. Version 4 adds fitted coefficients, version 5 permits a belayer tether and version 6 permits a pre-release hold. |
| JavaScript | Stores the run clock, roles, wall and floor planes and randomized geometry. `javascript-fall-v1` stores `release`, `run` and the force averaging window for the [JavaScript simulation constructor](../resources/javascript-fall-simulation.js). `javascript-fall-v2` also supports individual sling lengths, the belayer tether and `release.settleSeconds`. |

With preparation enabled, the rerun geometry describes the beginning of the hold. `run.settledBeforeRelease_s` reports the elapsed hold in seconds. Frame zero shows the release after the hold. Both formats retain their original playback requirements.

New browser runs use the `fall-ui-1` drawing defaults. Their configuration keeps the requested duration, while `run.lastSolverTime_s` and the last frame retain their separate times. The recorded inputs document the release. Opening a recording plays the recorded history. To edit the inputs of a new run, [save a separate setup file](../README.md#save-and-edit-a-setup).

The [browser writer](../resources/capture-writer.js) uses gzip `CompressionStream`. It shares [column collection](../resources/capture-columns.js), the binary layout and validation with the Node converter. To support direct HTML launch, the browser loads a generated classic script containing the [quantity dictionary](../captures/codec/quantities.json). After editing that dictionary, run `node captures/codec/verify.cjs --write-quantities`. The usual codec check detects a stale copy. [Browser download and quota checks](../crates/fall-cli/README.md#verify-replay-loading)

## Convert a legacy replay

From the repository root, run the converter with Node 18.18 or later. Give it one UTF-8 JSON replay and a new output filename in an existing directory. Quote paths containing spaces. For example, convert the three-frame browser export with this command.

```sh
node captures/convert.cjs captures/legacy-fixtures/stopped-mixed-bodies.json stopped.fallcap
```

For a baseline ZIP, extract it into a fresh directory, then pass the `*-replay.json` member. The Python command here performs the extraction. The converter itself needs only Node.

```sh
python -m zipfile -e baselines/js-sls/default-fall.zip target/default-fall-import
node captures/convert.cjs target/default-fall-import/default-fall-replay.json target/default-fall-import/default-fall.fallcap
```

The command reports the frame count and byte sizes. It opens the source for reading and creates the destination exclusively. If that path already exists, choose another name. Conversion preserves the original metadata, body order, missing measurements, drawing styles and string-valued snapshots. Absent setup details, stop status and rerun inputs stay unknown. Keep the baseline ZIP for its separate run record and diagnostic CSV. [Converter](../captures/convert.cjs) · [Baseline archive contents](../baselines/js-sls/README.md#read-the-comparison-data)

To check the command on the stopped export and the extracted baseline, run the following. The check compares every frame and top-level field, checks source-file hashes, and exercises existing destinations and malformed input in a temporary directory.

```sh
node captures/codec/verify-converter.cjs target/default-fall-import/default-fall-replay.json
```

The archive comparison covers all 15 JavaScript and Rust reference replays and the stopped browser fixture. It reports exact file sizes and checks each graph series plus the drawing commands from both site perspectives. [Archive comparison and reproduction](../captures/codec/comparison/README.md)

## Byte layout

All integers are unsigned and little-endian. All binary real numbers are finite IEEE 754 binary64, little-endian before byte shuffling. Preserve signed zero. Offsets in this section are zero-based byte offsets.

| File offset | Bytes | Meaning |
|---:|---:|---|
| 0 | 8 | Signature `46 41 4c 4c 43 41 50 00` (ASCII `FALLCAP` and a zero byte) |
| 8 | 2 | Container major version, currently 1 |
| 10 | 2 | Container minor version, currently 0 |
| 12 | 4 | Manifest length in bytes, M |
| 16 | 4 | Number of groups, G |
| 20 | M | One uncompressed JSON object, UTF-8 |
| 20 + M | 32 × G | Directory in increasing frame order |
| 20 + M + 32 × G | variable | G consecutive gzip streams, one per entry, without padding |

| Offset in directory entry | Type | Meaning |
|---:|---|---|
| 0, 4 | two u32 | First frame index and number of frames in this group |
| 8, 16 | two f64 | First and last sample times in seconds, unshuffled |
| 24, 28 | two u32 | Compressed length and exact inflated length in bytes |

Entries cover `[0, count)` exactly once. Each group holds 1–128 frames and can be shorter anywhere in the file. The start of group *g* is the end of the directory plus the sum of compressed lengths before *g*. Directory times must match the sampled clock exactly. Times increase strictly across the recording, and a one-frame group's two limits are identical. The end of the last stream must equal the file size. Each gzip member carries its normal CRC. Compression level 6 is the reference writer's choice. Readers may enforce local resource limits. The reference reader checks ranges before reading and limits any one manifest, directory, compressed group or inflated group to 256 MiB.

## Manifest and recording profile

The required profile identifier is `fall-replay-1`. JSON numbers have binary64 semantics. Emit enough decimal digits to recover the value, including the sign of zero. Use strings for opaque identifiers or integers needing precision beyond binary64. Additional JSON keys are allowed.

| Required key | Contents |
|---|---|
| `profile`, `producer`, `coordinates` | Profile string, producer object, and an object with `axes: ["away from wall","up","sideways along route"]` and `unit: "m"`. Positive X is horizontally away from a vertical wall, positive Y is up, and Z is sideways. The producer may identify the encoder alone when the simulation engine is unknown. |
| `count`, `envelope` | Total frame count (1 through 2³²−1) and user or producer metadata. For an imported file the envelope includes every original top-level member except `result`, including `configuration`, `name`, `date` or `rustCapture` when present. |
| `ids`, `orders` | Unique string object IDs and changes of drawing order. Each change is `[firstFrame, [ownerIndex, …]]`. The first starts at 0. A list is the complete sampled scene in drawing order until the next change, with no duplicate owner. A seek uses the last change at or before the requested frame. |
| `columns`, `quantities` | Ordered field descriptors and a dictionary of quantity definitions, described below. An object's type, display name and static geometry can all be constant columns. Its physical role, when known, may be supplied in `scene.roles`, keyed by object ID. |
| `presentation` | An object naming the default style set, initially `{"defaults":"fall-ui-1"}`. Point and line samples can carry individual style overrides. |
| `scene` | An object containing `events`, `lifetimes` and `attachments` arrays. Empty arrays are valid. Additional static geometry can be supplied here, such as `planes` with an ID, a point in metres and a world-space unit normal. |
| `requires` | An object with two string arrays, `playback` and `rerun`, naming features required for the respective operation. Either array may be empty. |

**Clocks and reruns.** Optional `run` fields are `nominalFps`, `requestedDuration_s`, `lastSolverTime_s`, `sourceTimeOrigin_s` and `outcome` (for example `"stopped"`). Source time equals sample time plus the recorded source origin. Omit unknowns. Keep the final sampled time even when the solver finished later. A legacy configuration duration alone cannot establish the outcome. An optional `rerun` has the form `{"feature":"…","input":{…}}`. The named feature also appears in `requires.rerun` and defines the schema for the resolved scenario, coefficients, solver and settings. The component that understands this feature validates its input before running it. Legacy envelopes and fitted coefficients are valuable for playback and provenance even when the complete initial state is unavailable. [Requirements and stopped-run clocks](capture-requirements.md)

**Appearance.** `fall-ui-1` uses opaque RGB colors for climber (151,95,96), belayer (77,136,78), eye or quickdraw (52,90,93), bolt (153,153,153), rope (241,160,45) and sling (102,102,102). Default drawing radii are 0.07 m for points, 0.04 m for bolts, 0.03 m for rope joints and 0.015 m for sling joints. The default polyline width is 0.03 m. For an unknown role use neutral gray (128,128,128) and the corresponding point or polyline dimensions. A renderer uses the physical role when supplied, then the legacy name or type. Recorded `visibleState.color`, `radius` and `thickness` override defaults per field at that sample. Preserve explicit alpha, older string/array color representations and drawing order. These are display dimensions. Mechanical diameters belong with the physical inputs. [Legacy styles](../resources/user-interface/simulation-view.js)

## Fields and group payloads

A normal descriptor has an integer `owner` (−1 for a frame field, otherwise an index in `ids`) and a `path` array of one or more property names. For example, `["forces","climberStretching"]` addresses the climber-end force on its rope owner. Keys are literal strings. A dot inside a key is an ordinary character. Paths are unique within each owner. Body identity and the frame's `bodies` list come from the scene dictionary.

A descriptor's optional `quantity` names a definition containing `unit`, `shape`, `clock` and `meaning`. For example, `ui.v1.forces.climberStretching` has unit N, scalar shape, frame clock and the meaning “signed axial force at the climber end.” Preserve the producer's definition of a peak or average, including its recorded window. A running maximum sampled at frame time can include an intervening solver-step peak. Opaque legacy properties without a known physical definition may still be stored and restored. Extensions can add definitions and metadata, such as a torque axis. [Quantity definitions shared by both writers](../captures/codec/quantities.json)

- A descriptor containing `constant` stores its JSON value in the manifest and has no bytes in any group. It supplies that value whenever its owner appears.
- Other descriptors declare `kind` and a zero-based `slot`. Number slots consecutively in manifest order, skipping constants. Optional `sparse: true` means the column stores only present samples. The frame field `["time"]` is always a dense, untagged scalar column, even in a one-frame file.
- A compatibility descriptor uses `legacyString: true` in place of `path`. It belongs to one body and uses `kind: "json"` to carry original string-encoded snapshots in the compressed group. Playback reconstructs ordinary body fields. Exact legacy export substitutes the saved string only where present.

Inflate one group and walk its nonconstant descriptors in slot order. For each, read **u32 field byte length**, then exactly that many bytes. There is no alignment padding. Read each part of the field in the following order.

1. If sparse, read a u32 **byte length**, then that many bytes of unshuffled u32 local sample indices. They are strictly increasing in `[0, groupFrameCount)`. For dense fields, every group frame supplies a sample. Let *n* denote the number of present samples.
2. For `polyline`, read a u32 **byte length**, then *n* + 1 unshuffled u32 vertex offsets. The first is zero. Successive differences give vertex counts, including a possible zero. Each offset counts XYZ triples. The same rope ID can have 71 vertices in one frame and 72 in the next.
3. The remaining bytes encode values in sample order. A `scalar` has *n* binary64s. An `xyz` has 3*n* binary64s in component order. A `polyline` has three binary64s per vertex through the final offset. A `json` has one UTF-8 JSON array of length *n*. This last form also carries strings, nulls and mixed producer data.

For a numeric payload with *N* binary64 values, byte *k* of little-endian value *i* is at payload index *kN + i*, where 0 ≤ *k* < 8. This reversible byte shuffle groups similar exponent bytes before gzip. The length words, indices, directory and UTF-8 data are unshuffled. An absent sample has no entry. A measured zero, an empty polyline and JSON null each have a present entry. All decoded lengths must agree with the field boundary and the group's inflated length.

## Scene changes and compatibility

- Each event includes a finite `time` in seconds and a string `type`. Events are in nondecreasing time order. Their array order resolves ties. Event-specific keys retain the producer's data. A frame at the exact event time shows the state after all events at that time.
- A known object lifetime is `{id,start?,end?}`. A lifetime may introduce an object that exists entirely between frames. A connection is `{id,from:[objectId,port],to:[objectId,port],start?,end?}`, where ports are named strings. Intervals include their start and exclude their end. Omitting either bound extends the interval in that direction. Rewiring an attachment uses a new interval. Intervals with the same attachment ID are chronological and disjoint. Sampled objects and attachment intervals must respect known lifetimes. A new fragment gets a fresh object ID. The complete sampled object list and absolute attachment intervals are in the manifest, so seeking past a break needs no preceding frame group. A break between frames retains its event time. Interpolation across a change in mesh or connectivity requires explicit correspondence. [Worked sling and remesh examples](capture-format-proposal.md)
- A minor addition preserves the prefix, directory, existing definitions and field boundaries. An incompatible major version or replay profile requires a compatible reader. Columns introducing a new representation associate it with a named `feature`. Readers skip an unsupported feature using the field length. Optional top-level additions may use an `extensions` object keyed by feature ID.
- Missing required features block the named operation before it returns a frame or offers a rerun. Playback can succeed when a rerun law is unknown. A metadata-only rename preserves unfamiliar metadata, column descriptors, the minor version and the compressed group bytes. A tool cannot trim frames or delete referenced IDs while promising lossless preservation of extensions whose references it cannot interpret.

## Verify or use the reference codec

Run the check from the repository root with Node 18.18 or later.

```sh
node captures/codec/verify.cjs
```

The check decodes the small published v1 file, encodes the original three-frame replay afresh and compares every envelope and frame field in both. It separately tests a remeshed line, two simultaneous events, reattachment at a solver time between frames, direct seeking, signed zero, unknown optional data and malformed byte ranges. To regenerate the published fixture, pass `--write-fixture`. [Version 1 fixture](../captures/codec/fixtures/stopped-mixed-bodies.fallcap) · [Original JSON](../captures/legacy-fixtures/stopped-mixed-bodies.json) · [Verification](../captures/codec/verify.cjs)

```js
const {openCapture} = require('./captures/codec/capture.cjs');
const replay = openCapture('captures/codec/fixtures/stopped-mixed-bodies.fallcap');
try {
  const frame = replay.frameAtTime(0.015); // most recent sample, at 0.010 s
  console.log(frame.time, frame.bodies.length);
} finally {
  replay.close();
}
```

`encodeCapture({result, ...envelope}, options)` returns a Buffer. Options include `scene`, `run`, `rerun`, `producer`, `presentation`, `requires`, `extensions`, `channels` and `groupFrames` (default 128). Each channel override names the owner by string ID (or null for the frame), path, quantity ID, definition and optional feature. `openCapture(pathOrBuffer, supportedFeatures)` exposes a copy of the manifest, `frame(index)`, `frameAtTime(seconds)`, `attachmentsAt(seconds)`, `require(operation)`, and `renamed(name)` returning new bytes. Time seeks before the first or after the last sample select the nearest endpoint. Use `frame(index, true)` to recover an original string-valued body. The writer currently assembles the capture in memory. The file-backed reader reads ranges and retains only its most recently decoded group.
