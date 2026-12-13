# Letting the rope settle before release

The straight route uses the default signed SLS setup. The traverse moves the middle draw sideways by 0.60 m and uses 0.15, 0.36 and 0.22 m slings. The same seed (61793) fixes the random offsets within each route. Both runs use 0.10 m slack, 70 nominal segments, a 10 µs solver step, 200 FPS capture and a 50 ms force window.

The [summary](summary.csv) compares four durations. With 0.25 s of preparation the rope moves about 9 cm off the original path. Relative to immediate release the climber-end peak changes by about 25 N on either route. Both first low points and first rebound heights move by less than 4 mm. The rope still moves at release. The longer hold reduces residual speed further but doubles the preparation cost.

After building the [native runner](../../../crates/fall-cli/README.md), run these from the repository root.

```sh
node crates/fall-cli/compare-settling.cjs
node crates/fall-cli/compare-settling.cjs --history
node crates/fall-cli/compare-settling.cjs --javascript
python docs/physics/plots/settling.py
```

The [driver](../../../crates/fall-cli/compare-settling.cjs) writes the [history](history.csv) by prescribing the same fixed positions for the full half second. It omits the unloaded sling constraints between stationary points. The resulting displacements and speeds at 125, 250 and 500 ms agree with the corresponding release frames of the full runs to the displayed precision.

Deflection is the greatest distance from any rope node to the nearest point of the original path. The root mean square speed is weighted by rope mass, including the stationary shares. The catch force is the maximum climber-end axial tension through the first height minimum, accumulated every solver step. The two height extrema use the 5 ms samples.

The [JavaScript comparison](javascript.csv) uses the same randomized points and inputs at 0 and 0.25 s. Its historical sampler records after the requested interval has elapsed, so adjacent sample times can differ from 5 ms by one physics step. The two engines use different laws for compression, sliding, guide contact and sling dynamics.
