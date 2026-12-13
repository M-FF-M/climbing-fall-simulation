# F2 capture-format comparison

The indexed binary prototype stored the default fall in **6.04 MiB** and the free-end fall in **16.34 MiB**, respectively **30.1%** and **27.2%** smaller than gzipping the original replays. All timestamps, loads, rope vertices and recorded maxima survived exactly. An index also made it possible to open either fall at its midpoint after reading a single group of frames. A JSON control with the same index tests how much of that benefit comes from the index itself.

## What was compared

All four encodings take the same UTF-8 replay as input. They include every original top-level field and every frame. The timing cases are the JS default fall (4,001 frames) and free end clearing four draws (12,001 frames), both at 1,000 FPS. The numerical sidecars and run metadata in the outer baseline ZIPs are separate files and are excluded from all four size figures. The Rust gym and stopped-run fixtures provide additional correctness and size checks. [Capture inventory](../../docs/capture-requirements.md) · [Raw byte counts, individual timing trials and source hashes](results.json)

| Encoding | Contents and access |
|---|---|
| Legacy JSON + gzip | The original replay member, including its whitespace, in one gzip stream. Opening it inflates and parses all frames. Once loaded, seeking is an array lookup. |
| Column JSON + gzip | One JSON document containing the manifest and columns in 128-frame groups, compressed as one stream. Opening parses the whole document. Frame objects can then be assembled individually. |
| Indexed JSON | Control using the same JSON columns, an uncompressed manifest and byte-length directory, and an independent gzip stream for each group. A seek reads and parses the selected group. |
| Indexed binary | The same manifest, directory, group boundaries and compression level as indexed JSON. Numeric columns store little-endian 64-bit floats. Before compression, the eight byte positions of a column are grouped separately, a reversible transform. Vertex offsets and indices of present samples use unsigned 32-bit integers. Other varying values can be represented with JSON. |

The three column layouts identify bodies once, preserve their display order and record changes in that order. A quantity that stays constant throughout a capture is stored once. The default fall has 39 constant and 35 varying fields. In the free-end fall the counts are 75 and 52. The formats keep explicit frame times. Sparse sample indices distinguish missing observations from zero. Per-frame offsets reconstruct the ordered XYZ vertices even when remeshing changes their number. A legacy body supplied as a JSON string can be read as an object for playback or restored with the original string contents for conversion. [Shared column collection and frame reconstruction](../codec/columns.cjs) · [Experimental encoders and readers](formats.cjs)

## Size

All sizes below are MiB (1,048,576 bytes). Raw size includes the manifest and any directory. For the indexed layouts it counts the payload before block compression plus the header. Each compressed size counts the **entire** resulting file. All streams use gzip level 6 from the same zlib build.

| Encoding | Default raw | Default compressed | Free end raw | Free end compressed |
|---|---:|---:|---:|---:|
| Legacy JSON + gzip | 26.47 | 8.64 | 91.41 | 22.45 |
| Column JSON + gzip | 19.53 | 8.33 | 56.17 | 21.22 |
| Indexed JSON | 19.53 | 8.34 | 56.17 | 21.25 |
| Indexed binary | 7.94 | **6.04** | 26.14 | **16.34** |

Removing repeated field names cuts raw JSON considerably. Once compressed, column JSON saves only 3.6% and 5.5% because gzip already exploits much of that repetition. Dividing the JSON into indexed groups costs about 0.02 and 0.04 MiB respectively compared with whole-stream column JSON. The choice of numeric representation accounts for the larger gap between the two indexed files.

The Rust gym replay fell from 1.73 MiB for gzipped legacy JSON to 1.27 MiB for indexed binary. For the three-frame stopped fixture, legacy gzip needed **8,332 bytes** and indexed binary needed **11,886 bytes**. With few samples, the uncompressed manifest and the exact copy of the one string-encoded body are relatively expensive.

## Decode, memory and seeking

Each timing worker opens a local file in a fresh Node process. **Full decode** reads, decompresses and builds an array of all playable frames. **Open at midpoint** measures from before opening the file until the midpoint frame's timestamp, main-rope vertex count and final vertex height are accessible. The OS may already have the file in its cache. Each worker then makes 64 deterministic seeks into other groups. The indexed reader keeps just the most recently decoded group. The whole-document readers retain the entire parsed document. Peak memory is the process high-water resident set, including runtime, input buffers and live JS objects. Full decode and seek use separate processes.

On an Intel Core i7-1260P running 64-bit Windows 11 and Node 18.18.2, these are the medians of three trials. The two random-seek columns summarize the median and 95th percentile of the 64 seeks within each trial. The two memory columns are in MiB.

| Fall | Encoding | Full decode (ms) | Full peak (MiB) | Open at midpoint (ms) | Random seek median (ms) | Random seek 95th (ms) | Seek peak (MiB) |
|---|---|---:|---:|---:|---:|---:|---:|
| Default | Legacy JSON + gzip | 394 | 151 | 408 | 0.002 | 0.006 | 151 |
| Default | Column JSON + gzip | 431 | 106 | 266 | 0.055 | 0.248 | 102 |
| Default | Indexed JSON | 450 | 112 | 13.9 | 8.51 | 10.1 | 55 |
| Default | Indexed binary | 283 | 105 | 16.7 | 2.58 | 10.9 | 57 |
| Free end | Legacy JSON + gzip | 1,669 | 394 | 1,605 | 0.002 | 0.008 | 394 |
| Free end | Column JSON + gzip | 1,332 | 365 | 769 | 0.090 | 0.210 | 228 |
| Free end | Indexed JSON | 1,659 | 218 | 16.2 | 9.43 | 13.3 | 76 |
| Free end | Indexed binary | 1,579 | 207 | 18.3 | 11.02 | 12.8 | 54 |

For the 12-second free-end replay, the binary reader could display a midpoint frame in 18.3 ms and peaked at 54 MiB over the seek run. Expanding its whole trajectory took 1.58 s and 207 MiB. Indexed JSON also opened at the midpoint quickly (16.2 ms). This isolates the benefit of independent blocks. After opening, the legacy reader already holds frame objects in memory and has the cheapest random lookup. One-group caches trade some of that lookup speed for lower memory use.

A viewer that first displays one frame can benefit from the small indexed reads. A viewer that immediately builds every graph still has to read the entire history. Today's UI builds graph series across the frames up front. The full-decode and random-access measurements describe these two different workloads. These local Node timings exclude rendering, network transfer and browser storage. [Current graph builder](../../resources/user-interface/graphs.js)

For F3 I would carry forward the indexed binary candidate on the strength of its size on all three fall replays and its bounded reads. Indexed JSON remains a simpler alternative if text inspection is a higher priority. The 128-frame group size is a benchmark choice. The three-frame result makes short-run overhead worth an explicit decision at review.

## Fidelity and future capabilities

For each layout the checker expands and compares **every field in every frame**, in order, and checks all top-level metadata. It tests the two JS falls, the 401-frame Rust gym replay with its actual `rustCapture.axial_fit`, and the three-frame stopped file. It checks both the decoded and original string form of the old body, the changing style, the integrated duration and the missing frame-level speed. Numerical comparisons use strict equality, including the sign of zero. Object property order, whitespace and equivalent decimal spellings can change when structured records are serialized again. [Verification code](study.cjs) · [Stopped-run fixture](../legacy-fixtures/stopped-mixed-bodies.json)

The extension check adds a future rope-torque channel in N·m to the stopped fixture. It supplies one nonzero sample, a signed zero and one absent sample. An older reader opens the known trajectory, changes the capture name and re-saves it. A reader that understands torque then recovers the samples, their presence, the unit, the axis metadata and the new capture name. For both indexed layouts, the directory and compressed payloads after the manifest are byte-identical across this edit. Whole-stream JSON preserves the tested values by parsing and reserializing the JSON document.

An unfamiliar axial law declared as required for rerunning allows playback and blocks the rerun capability check by name. An unfamiliar sling-failure feature declared as required for playback blocks the frame request until the reader declares support. These are compatibility tests on a small fixture. They exercise metadata editing and lossless re-saving. Cutting a time window or removing a referenced object would require a separate policy for opaque data.

## Reproduce

From the repository root with Python 3.11+ and Node 18.18 or later on a little-endian host, run

```sh
python captures/format-study/benchmark.py
```

The driver extracts the two replay members under `target/f2/benchmark`, writes scratch files for each encoding, runs the field-by-field verifier, then times three trials of each access pattern in separate processes. Format order rotates across trials. Results, including checksums and input SHA-256 hashes, go to `target/f2/benchmark/results.json`. Use `--out` for a different scratch folder and `--repeats` to change the trial count. The current site's file loader continues to use legacy JSON. The candidates are offline experiments for the F3 discussion. [Benchmark driver](benchmark.py)
