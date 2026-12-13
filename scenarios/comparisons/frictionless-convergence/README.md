# Step and mesh sensitivity of the five-draw frictionless fall

The five runs start from the resolved E4 fall. A 70 kg climber falls on a signed SLS rope through five frictionless eyes on 0.2 m slings. The belayer also weighs 70 kg. The rope has 0.1 m of added slack, the archived axial and transverse damping, and zero flexural rigidity. The original 70 material segments occupy the archived positions. The 140-segment version bisects their unloaded intervals and preserves the original material nodes and attachments. Cutting pieces at the five eyes gives 75 and 145 initial elastic pieces. Adaptive splits and merges operate in every run. [Release geometry and material](../../staggered-frictionless.v2.json) · [Paired E4 JavaScript and Rust histories](../staggered/README.md)

## Results

| Initial segments | Nominal step (µs) | First catch peak (kN) | Peak time (s) | Low point (m) | Rebound apex (m) | Integration (s) |
|---:|---:|---:|---:|---:|---:|---:|
| 70 | 10 | 2.1535 | 1.52295 | 1.3898 | 5.4447 | 32.1 |
| 70 | 5 | 2.1532 | 1.52296 | 1.3911 | 5.4437 | 57.7 |
| 70 | 2.5 | 2.1453 | 1.52299 | 1.3917 | 5.4435 | 92.1 |
| 140 | 5 | 2.1715 | 1.56463 | 1.3902 | 5.4443 | 110.0 |
| 140 | 2.5 | 2.1534 | 1.56435 | 1.3857 | 5.4494 | 217.8 |

At 70 segments, reducing the step from 10 to 2.5 µs raises the low point by 1.8 mm. At 140 segments, halving the step from 5 to 2.5 µs lowers it by 4.5 mm. Across all five runs the range is 6.0 mm for the low point and 5.9 mm for the rebound apex. No monotonic convergence of the raw peak magnitude is established across meshes.

At the common 2.5 µs step, doubling the mesh raises the peak by only 8.1 N (0.38%) but shifts its time by 41.4 ms. Both force histories have nearly equal crests before and after the first low point. The earlier one wins on the coarse mesh, the later one on the finer mesh. The low point itself occurs only 0.87 ms earlier with finer spacing. The handbook shows both force traces at the same scale. The maximum measured plane penetration was 1.11 × 10⁻¹⁶ m and sling excess was 4.72 × 10⁻¹⁶ m at 1 ms outputs.

Use the archived 70 segments and 10 µs for routine comparisons of gross motion on this fall. The finest run cost 6.8 times as much. For comparisons sensitive to an individual force peak, report the local crests and repeat at finer spacing and step. The small spread in fall heights here is an observed sensitivity for this release. The free-end traverse has appreciably larger timing changes under refinement. [Free-end sensitivity](../free-ends/README.md)

## What is measured

- **Peak force and time.** Take the magnitude of the rope force on the climber, including velocity damping and excluding gravity. Sample every nominal physics step from release through the first rebound apex. All peaks here use raw forces. The archive's 50 ms force window is a separate quantity.
- **Low point and rebound.** Record the first physics steps at which vertical climber velocity crosses zero downward-to-upward and upward-to-downward, respectively. Both heights use the floor as their origin. Subtract the low point from the apex to obtain the rebound rise.
- **Constraint error.** Every millisecond over the full 3 s, measure the largest positive penetration of any rope vertex (including endpoints and threaded eyes) into either plane. At the same instants, measure how far any eye-to-bolt chord exceeds its sling's unloaded length. These are sampled position errors in metres.
- **Runtime.** Sum elapsed wall time around the accepted native release-build integration calls, excluding diagnostic force probes, output and file conversion. Each timing is one run on the machine recorded in the timing file and will vary with machine load.

## Reproduce the comparison

From the repository root, with Rust, Node and Python available, run

```sh
python -B scenarios/compare_convergence.py
python -B docs/physics/plots/convergence_comparison.py
```

The first command checks the source archive, verifies the refined release, integrates all five configurations, and matches all five nominal history channels against the stored E4 run at every 1 ms frame. The second uses the report's Python plotting environment to regenerate the four refinement panels and the force-history close-up. [Event values and constraint errors](summary.json) · [Integration timings](timing.json) · [Five channels per run at 1 kHz](channels.csv.gz) · [Handbook](../../../docs/physics/physics.pdf#page=99)
