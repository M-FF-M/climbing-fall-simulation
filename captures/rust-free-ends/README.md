# Rust replay of the free rope end

Open [index.html](../../index.html), select **Load from file** and choose [free-ends-bending-100fps.json](free-ends-bending-100fps.json). The small body at the upper end represents the 2 g bare tip. Pause or step through the 12 s replay. Draws 4, 3, 2 and 1 first appear clear at **0.35, 1.34, 2.10 and 3.00 s**. The first 100 FPS frame after the tip touches the floor is **3.81 s**. The belayer stays at floor height.

This is the 56-segment **reference bending run** from E5. It uses a signed SLS rope, a 10 µs nominal integration step, flexural rigidity of 0.0004 N·m² along the rope and a 20 mm effective bearing length for the bend at each threaded eye. The elastic bending force resists curvature even when the rope is stationary. Axial and transverse damping (0.1 and 0.02 N·s before division by unloaded length) dissipate energy when segments move. Both damping terms carry over from the JS setup. The separate E5 free-hinge control retained the damping and set the flexural rigidity to zero. [E5 comparison](../../scenarios/comparisons/free-ends/README.md)

To reproduce the file from the repository root, run

```sh
python -B captures/rust-free-ends/export.py
```

The exporter reruns the native core at the E5 step and saves every thousandth step. It checks all 1,201 tip positions, belayer heights and draw memberships against the original E5 history, and checks the full rope at the nine stored E5 centrelines. The legacy configuration supplies the UI's labels and appearance. The saved coordinates, loads and sling shapes come from Rust. Starting a new simulation in the site uses its JavaScript engine.
