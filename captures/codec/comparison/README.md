# Legacy JSON and version 1 replay comparison

All **61,010 frames** matched after conversion across the nine JavaScript baseline archives, six Rust replays and the three-frame stopped browser export. The site's five graph builders produced **1,761,249 identical plot points**, including one force–elongation point per frame. The complete files occupied **63.28 MiB** as `.fallcap`, **89.90 MiB** as gzipped JSON and **335.36 MiB** as plain JSON. [Exact results and source hashes](results.csv)

## What matched

- **Playback.** Read the saved JSON through the legacy parser, convert it using the public command, then open the new file with the version 1 reader. Compare the full envelope and every frame using strict deep equality. This checks timestamps, body IDs and order, all XYZ vertices, recorded force samples, averaging windows, running maxima and optional fields. It covers 472,062 body snapshots and 1,446 changes in the main rope's sampled vertex count. Those changes count adjacent frames with different counts. Several solver mesh operations can occur between frames.
- **Graphs.** Feed both trajectories through the site's color restoration and construct all five `GraphCanvas` types. Compare the ordered coordinates of every line, body names and colors, axis extrema, force averaging window and legend contents. The counts were 351,238 force points, 324,848 heights, 883,135 energy points, 141,018 speeds and 61,010 force–elongation points. The comparison includes the time shift of trailing-average forces, the total across bodies in the energy graph, and the time used to color each hysteresis point. For example, the default JS fall's largest sampled climber-end force was 2,474.946 N at 1.305247 m elongation and 0.943 s in both versions, rounded here for display.
- **Drawing.** At release, midpoint, last frame, maximum sampled climber-end force when present, and both sides of the first vertex-count change, compare the canvas commands issued by `WorldGraphics`. This gave 85 distinct frames and 170 paired side and frontal views. Projected paths, radii, line widths, colors, barriers, time labels and drawing order matched. The stopped export's middle frame retained the custom translucent climber color, the rope's 0.019 m joint radius and 0.045 m line width, and the missing climber speed sample.

The F3 policy preserves recorded styles on import. **No presentation differences were found** in the graph data or drawing commands checked. These are headless tests using the production graph and scene code, a fixed 800 × 600 canvas and fixed font metrics. The legacy reference rebuilds the background with fixed setup jitter. The compact recording goes through the site's replay preparation, which reads the saved scene directly. The moving bodies always use their recorded positions. The [browser checks](../../../crates/fall-cli/README.md#verify-replay-loading) also compare rendered pixels after loading files through the picker. [Comparison code](check.cjs) · [Approved appearance policy](../../../docs/capture-format-proposal.md)

## File sizes

Every size below is in bytes and covers the complete replay. The gzip column compresses the same source JSON at level 6 for each row. For archived JavaScript cases the input is the extracted replay member. The separate solver log and CSV are outside all three columns. The results CSV also gives the original ZIP member's actual compressed size, the point count per graph type and the zero-based frame indices used for drawing.

| Replay | Frames | Legacy JSON | Legacy JSON, gzip | Version 1 |
|---|---:|---:|---:|---:|
| JS default | 4,001 | 27,759,301 | 9,060,343 | 6,335,441 |
| JS free end, four draws | 12,001 | 95,851,178 | 23,536,388 | 17,145,811 |
| JS staggered, frictionless | 3,001 | 31,076,620 | 8,638,600 | 6,283,202 |
| JS staggered, with friction | 3,001 | 31,118,228 | 8,574,105 | 6,173,762 |
| JS static elongation | 14,001 | 11,366,794 | 770,337 | 624,444 |
| JS tabletop, random offsets | 3,001 | 8,475,775 | 2,160,678 | 1,689,056 |
| JS tabletop, initial bow | 3,001 | 8,458,996 | 2,150,716 | 1,671,943 |
| JS UIAA fall | 4,001 | 25,924,135 | 8,761,535 | 6,067,332 |
| JS UIAA hanging reference | 12,001 | 78,355,097 | 20,297,238 | 12,737,377 |
| Rust default, original mesh policy | 401 | 2,721,309 | 890,604 | 644,720 |
| Rust default, remeshed | 401 | 3,153,727 | 1,087,000 | 782,342 |
| Rust default, slings and fitted rope | 401 | 5,026,060 | 1,659,250 | 1,249,410 |
| Rust slung-draw preview | 193 | 2,389,122 | 790,092 | 604,445 |
| Rust free end with guide bending | 1,201 | 14,337,854 | 4,071,865 | 2,982,589 |
| Rust gym fall, IFT rope 4 | 401 | 5,616,138 | 1,809,101 | 1,342,303 |
| Stopped browser export | 3 | 21,344 | 8,332 | 17,181 |
| **Total** | **61,010** | **351,651,678** | **94,266,184** | **66,351,358** |

Across the set, version 1 saved **29.6% relative to gzipped JSON** and **81.1% relative to plain JSON**, using the total byte counts. All 15 archived replays were smaller than gzip. The three-frame export cost an extra 8,849 bytes relative to gzip. Its readable manifest accounts for 11,386 of the 17,181 bytes. A short capture still uses a single group with no padding. [Format specification](../../../docs/capture-format-v1.md)

## Reproduce

From the repository root, convert any single legacy replay with Node 18.18 or later. Give the command a new output path.

```sh
node captures/convert.cjs "input.json" "output.fallcap"
```

To reproduce the entire table and the graph and drawing checks, run the following command. The driver extracts and converts one file at a time in a temporary directory, prints progress, and writes the CSV after every comparison has passed. Omit `--output` to print the CSV. These results used Python 3.12.0, Node 18.18.2 and its bundled zlib 1.2.13.1-motley. Source hashes in the CSV refer to the uncompressed input bytes. [Driver](compare.py) · [Extracting a baseline for individual conversion](../../../docs/capture-format-v1.md#convert-a-legacy-replay)

```sh
python captures/codec/comparison/compare.py --output comparison-local.csv
```
