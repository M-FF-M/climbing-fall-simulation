# IFT drop 4 in the archived 3D norm-fall rig

The first force peak is within 0.04 kN of the IFT measurement. The 3D mass then travels 9.5 cm farther from engagement, rebounds 10.0 cm less and reaches the second low point 78 ms sooner. The two force–elongation loops and interpretation are on **pages 104–105** of the handbook. The same specimen also appears in the gym replay. [Handbook](../../../docs/physics/physics.pdf#page=104) · [Gym replay](../../../captures/rust-gym/README.md)

| Observable | IFT measurement | Rust 3D | Original 1D fit |
|---|---:|---:|---:|
| Height at first force rise, relative to the eye (m) | −2.293 | −2.249 | −2.293 |
| Downward speed at engagement (m/s) | 9.449 | 9.439 | 9.449 |
| First peak force on mass (kN) | 8.274 | 8.239 | 8.443 |
| First maximum travel from engagement (m) | 0.888 | 0.983 | 0.912 |
| First rebound rise from the low point (m) | 1.031 | 0.931 | 1.059 |
| Second peak force on mass (kN) | 2.918 | 2.679 | 3.135 |
| Second maximum travel from first engagement (m) | 0.643 | 0.654 | 0.658 |
| Time from engagement to second low point (s) | 1.139 | 1.060 | 1.127 |

## Rig, material and alignment

The resolved [norm-fall input](../../uiaa-fall.v1.json) defines the complete release, including a fixed anchor, fixed eye, 2.610733 m of rope, 71 initial pieces, zero slack, 0.125 guide friction and an 80 kg mass 2.30 m above the eye. Both spatial runs use 10 µs nominal steps for four seconds with 1 ms capture. The archived mass distribution (0.062 kg/m) and damping (0.10 and 0.02 N·s) are retained. The assumed bending rigidity is 0.0004 N·m² and the effective guide bearing length is 0.020 m. The fitted axial law uses 48.079 kN for the fast spring with exponent 1.25, 52.111 and 5.836 kN for the initial and softened retarded stiffnesses, and 1.168 and 1.878 s for the recovery and mobility coefficients. The threshold is two 80 kg test weights. Both catches in the figure contributed to the original 1D calibration. The coefficients were transferred to 3D without refitting. [Exact inputs and conversion](../../ift_specimen.py) · [Fit table](../../../docs/physics/rope-models/two-catches.csv)

The measurement uses the report's reconstructed camera clock, fixed by the first two catches using the curvature of measured height and the recorded force. Heights are relative to the orifice. In Rust, subtract the eye's world height of 0.260 m. On both records the same detector first requires 10 ms above a noise-adjusted threshold of at least 0.15 kN on a 10 ms moving average. It backtracks to the lower threshold of at least 0.04 kN above baseline. Interpolate height at that instant to obtain the engagement height. Apply a centred 3 ms standard-deviation Gaussian to the tared IFT force and to the magnitude of the Rust rope force on the mass. IFT supplies force every 0.5 ms. The 1D curve uses the original fit's effective length and engagement speed and shows its continuous constitutive tension sampled at 1 ms. [Measurement and clock fit](../../../measurements/drop_fit/measurement.py) · [Original IFT recording](../../../measurements/4_Report_EN892_Einfachseil_d8,9mm.csv)

Plotted elongation is downward mass travel from the first detectable force rise on each trace. Each panel starts or ends at that trace's rebound apex. Negative travel shows the mass above engagement. The IFT report's 27.09% dynamic elongation uses a hanging datum and a reference length. The 8.274 kN measured peak here uses the shared plotting filter. The report lists 8.33 kN with its own filter.

The simulated engagement point is 4.4 cm higher relative to the eye and the first bottom is 5.1 cm lower, accounting for the 9.5 cm travel difference. After rebound, the second descent covers 0.602 m in 3D versus 0.786 m in the recording. A sensitivity run changes only the eye friction to zero. First peak force falls to 7.952 kN, first travel increases to 1.031 m, rebound rise grows to 0.972 m, and the second peak falls to 2.578 kN. This recovers some rebound rise while worsening the first extension and both peak-force errors. The 1D fit lumps together the two legs and fixture response. The spatial rig allows unequal tensions, local strain histories and rope passage. The recording cannot partition the remaining differences among these effects, knot tightening, the bollard or guiding of the test mass. [Full precision results](summary.json) · [Rig drawing](../../../measurements/UIAANormFall_Setup.png)

## Native runner and browser worker

The two production hosts read the same version 4 specimen and advance the 70-segment release at 10 µs per step for four seconds. The capture interval is 1 ms and the body-force averaging window is 50 ms. The tension below is the instantaneous signed axial force in the last piece. The E9 harness provides this channel alongside the archived rope-load magnitude used in the handbook figure. [Resolved release](../../ift-drop4.v4.json) · [Channel comparison and reproduction](../../../crates/fall-cli/README.md#run-the-fitted-ift-specimen)

| Observable, across 4,001 samples | Native x64 | Wasm in Edge |
|---|---:|---:|
| Largest absolute climber-height difference from E9 | 0 mm | 1.502 mm |
| Largest absolute same-time tension difference | 0 N | 60.387 N |
| RMS tension difference | 0 N | 5.248 N |
| First-catch peak signed tension | 8,302.761 N | 8,302.744 N |
| Time of sampled tension peak | 1.089 s | 1.089 s |

The browser’s largest same-time tension difference occurred at 1.915 s and amounted to 0.73% of the reference peak. Both hosts placed the first peak on the same saved frame, where their tensions differed by 0.017 N. For this integration check the limits are 5 mm in height, 1% of the reference peak for any individual tension sample, and 0.1% for the RMS tension difference and the peak amplitude. Peak time must agree to within one saved frame.

## Reproduce the figure and data

From the repository root, use Rust and Python with NumPy, SciPy and Matplotlib installed.

```sh
python scenarios/capture_ift_norm.py
python scenarios/capture_ift_norm.py --friction-control
python docs/physics/plots/ift_spatial.py
```

The first command writes [the 3D trace](rust.csv.gz) and the second writes [the sensitivity trace](zero-friction.csv.gz). Both contain time in seconds, climber height in world coordinates in metres and the instantaneous rope force in newtons, with gravity excluded. The third command reads the raw IFT recording, the two Rust captures and the specimen fit. It writes [the plotted samples](loops.csv.gz), the summary table in JSON and both handbook panels. The loop CSV records the trace, catch number, seconds since first engagement, signed travel in metres and force in kN. Run `latexmk -pdf physics.tex` in `docs/physics` to rebuild the handbook. [Capture driver](../../capture_ift_norm.py) · [Alignment, observables and plot driver](../../../docs/physics/plots/ift_spatial.py)
