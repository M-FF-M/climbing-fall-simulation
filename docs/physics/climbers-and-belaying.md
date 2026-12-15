# Climbers, belayers and soft catches

*Design study for the Rust simulator, 15 December 2026. The body and device models below are proposals. The linked observations come from published tests unless marked as calculations.*

**Start with the motion of the harnesses.** The current simulator can already lift a passive belayer. Test that against measured falls before adding muscles or a brake. Next, prescribe a measured belay-device trajectory as a diagnostic input. This separates the effect of moving the belay point from the harder question of how a person produces that motion. Then add an active push and a sliding device independently. Articulated figures become particularly valuable when a foot reaches the wall, a tether goes taut, or a hand moves relative to the device.

**Scope.** These are experiments in modelling. The outputs cannot establish safe ground clearance, injury risk, equipment suitability or how a particular person should catch a fall. The proposed personal experiments use video of ordinary unloaded motion and low-energy bench observations. Leave human falls and dynamic equipment tests to existing data and equipped laboratories. Follow each device's instructions, including continuous control of the brake strand.

- [What we can validate now](#1-what-we-can-validate-now)
- [A practical measurement plan](#2-a-practical-measurement-plan)
- [Articulated people and impacts](#3-articulated-people-and-impacts)
- [A soft catch from body motion](#4-a-soft-catch-from-body-motion)
- [Rope passage through the belay device](#5-rope-passage-through-the-belay-device)
- [Hands and arms](#6-hands-and-arms)
- [Implementation and checks](#7-implementation-and-checks)

## 1. What we can validate now

The [IFT drops](../../measurements/drop_fit/README.md) are especially useful for comparing longitudinal rope laws. They contributed to calibration. The [JavaScript captures](../../baselines/js-sls/README.md) are software comparisons. The following independent observations test assumptions that neither source can resolve alone.

### A field experiment with a moving belayer

My first choice is [Schad et al., *Experimental Analysis of the Mechanics of Sport Climbing Falls* (2023)](https://journaljerr.com/index.php/JERR/article/view/800). The [authors' accessible manuscript](https://pages.physics.ua.edu/faculty/schad/research/Manuscript%20B.pdf#page=4) provides the geometry and graphs. Use its figure numbers below.

- The upper carabiner was 6.40 m above ground. A lower redirect kept the two people apart. Motion was nearly vertical. They removed initial slack and observed no appreciable slip at the GRIGRI using a rope marker. This makes the existing tied-end approximation a useful first test.
- In figures 2–3, nominal fall height varies from 1.3 to 3.2 m with similar masses. In figures 5–6, the climber is 73.7 kg and the nominal fall is 2.54 m while belayer mass varies. **Start with figure 5.** Compare both harness displacements together. A model can reproduce the climber's descent by stretching too much rope while lifting the belayer too little.
- Read the measured points separately from theoretical lines and calculated extra-slack cases. The displacements describe the final hanging position. Compare against a settled interval and record any residual drift. Keep the first minimum height as a separate output. Their force estimates use body accelerations, and the bolt estimate combines forces. A simulated instantaneous vector resultant or a 50 ms mean has a different definition.
- The used 10.3 mm rope is only partially specified. Vary plausible rope properties and redirect friction across the **same** mass sweep. Reserve one series for prediction. Do not select a different coefficient for each fall. I found graphs and a protocol, but no linked raw sensor records for these trials.

### Three force comparisons with different constraints

[Petzl's real-fall tests](https://www.petzl.com/int/en/sport/tech-tips/product-information-and-specifications/forces-at-work-in-a-real-fall/CORDES-chute-efforts_SPO_a77w0000000KywPAAS.html) used two 80 kg participants, a VOLTA 9.2 and GRIGRI 2. The table transcribes approximate **published** loads. Each condition had at least three repeats. Petzl estimates uncertainty around ±0.3 kN and reports averages rounded to 0.5 kN.

| Nominal fall / rope length | Belayer mobility | Climber | Belayer | Redirect |
|---|---|---:|---:|---:|
| 2.0 / 6.9 m | Free to rise | 2.5 kN | 1.5 kN | 4 kN |
| 2.0 / 3.0 m | 0.80 m tether | 3 kN | 2 kN | 5 kN |
| 3.6 / 3.6 m | 0.80 m tether | 4 kN | 2 kN | 6 kN |

Reconstruct the geometry from each diagram, including the moving redirect in the second test. A tether length alone does not determine the available travel. Check the order and approximate magnitude of the loads. Where attachment geometry or filtering is missing, bracket it. The [rigid-mass comparison](https://www.petzl.com/US/en/Sport/Fall-comparison-with-rigid-human-mass) also changes belayer mobility. Its entire difference cannot be attributed to soft tissue or harness compliance.

### A downloadable high-rate force trace

[Ken Cline's analysis of Hal Murray's 1989 drop](https://www.cs.cmu.edu/~cline/Climbing/fall.html) links the [5,000 raw force samples](https://www.cs.cmu.edu/~cline/Climbing/f.forces). The notes specify 2,500 Hz, 10 ft, fall factor 1 and an older rope. I read all 5,000 values. Treating the reported pounds as pounds-force gives the following checks, with time measured from the first file sample.

| Quantity | Calculated from the file |
|---|---:|
| First maximum | 6.450 kN at 0.2468 s |
| Next two maxima | 2.513 kN at 1.0944 s and 1.299 kN at 1.6320 s |
| Second / first maximum | 0.390 |
| Highest trailing 50 ms mean | 6.337 kN |
| Apparent peak at 10 Hz, varying only sample phase | 5.276–6.450 kN |

This is a useful independent check on force decay, catch spacing and sampling error. The drop mass and exact timing are uncertain. Cline reconstructed position from the force signal. That position cannot serve as an independent elongation measurement. A sensible comparison would condition on the first catch and withhold the next two. The sampling example assumes instantaneous readings without filtering. A real instrument can behave differently.

<details>
<summary>Reproduce the force summary with Python's standard library</summary>

```python
from urllib.request import urlopen

with urlopen("https://www.cs.cmu.edu/~cline/Climbing/f.forces", timeout=20) as src:
    f = [float(x) * 4.4482216152605 / 1000 for x in src.read().split()]
assert len(f) == 5000
hz = 2500
# Windows in this particular recording, with a valley between adjacent catches.
peaks = [max(range(a, b), key=f.__getitem__) for a, b in
         [(0, 1800), (1800, 3400), (3400, 4500)]]
print([(i / hz, f[i]) for i in peaks], f[peaks[1]] / f[peaks[0]])
n = hz // 20
print(max(sum(f[i:i+n]) / n for i in range(len(f) - n + 1)))
stride = hz // 10
observed = [max(f[i::stride]) for i in range(stride)]
print(min(observed), max(observed))
```

</details>

An additional historical source is the [DAV study, printed pp. 69–73 and following tables](https://bibliothek.alpenverein.de/webOPAC/06_Buecher/Hochschulschriften/DiemenschlicheBelastungbeimSturzinsSeil-web.pdf#page=40). It records quantities including fall distance, loading duration and rope passage for older equipment. Use rows with a documented brake and geometry to study how those quantities covary. Check whether each distance refers to the final hanging position. These data cannot calibrate a contemporary cam device directly.

## 2. A practical measurement plan

**With one force sensor**, I would first measure slow passage over one fixed, smooth redirect on a low-energy bench. **With video alone**, I would first film a loose rope sliding out of several guides under its own weight. The first isolates a friction law. The second tests a demanding combination of friction, bending, inertia, contact release and remeshing without fitting the result to force peaks.

Keep this work on a small, isolated bench with a spare rope sample, negligible drop distance, light contained loads and no person supported by the system. Keep bodies and cameras clear of moving parts. Do not put an unfamiliar instrument into a life-support chain, alter climbing equipment for tracking, or stage human falls, deliberate slip or collisions. For human motion use existing footage with permission, ordinary unloaded postures and unroped motion on level ground. Dynamic device calibration belongs on a controlled professional test rig.

### Recommended experiments in priority order

| Experiment | Measurements | What would distinguish competing models? |
|---|---|---|
| One redirect, very slow motion | One inline reading on the pulling side, a known light opposing load, tangents, onset of motion and steady motion in both directions. Repeat at several turns and loads. | A capstan model predicts a straight line through the origin for log tension ratio versus turn. Reproducible curvature or a load dependence points to bending, surface effects or measurement bias. |
| Gravity-driven free end | Measure the complete initial centreline, overhang, tail lengths, guide locations and line density. Track moving rope texture, eye motion and the instant the tip clears each guide. | Use friction from the first experiment. Predict the order and times of release, tip trajectory and shape of each remaining loop. Compare first with one guide, then a staggered route like the [baseline](../../baselines/js-sls/README.md). |
| Hanging loop and tabletop bend | Photograph a hanging U at several support spacings. Then repeat the [80 cm tabletop test](../../baselines/js-sls/tabletop/README.md) with 20 cm of end motion. Record both endpoint paths, the initial bow and the surface. | Fit bending rigidity to the suspended shapes under gravity. Check decay after a small disturbance separately. Test the fitted law on the table. Dependence on surface or persistent sideways folds suggests missing table friction. The present frictionless planes make this a particularly useful negative result. |
| Low-load stretch, hold and return | In a gentle quasi-static bench pull, record force and distance between two visible material features. Track creep under a steady load and residual length after unloading. | Separates immediate stretch, delayed recovery and support compliance. Repeat after a fixed recovery interval. This tests the low-force branch only. Knot movement must be measured independently. |
| Unloaded body motion | Record a normal standing stance, a knee bend and an ordinary small hop without the climbing system. Track hip, shoulder, knee, ankle, toe and wrist. | Estimate reachable poses, crouch depth, push duration and takeoff velocity. Test how well the controller predicts a different repetition. Loaded strength and reaction delay remain unknown. |
| Existing footage of actual catches | With consent, digitize both harnesses, the top eye, the device and first wall contact where visible. Use it only where scale, starting geometry and timing can be recovered. | Replay the measured device motion once. If the climber path improves substantially, the belayer model is a likely source of error. If it does not, examine rope properties, route friction, geometry and slip. |

For the first experiment let $\theta$ be the **change of rope direction** in radians, zero for straight passage. For a known hanging mass $m$ moving slowly at constant speed, the adjacent tension is approximately $mg$. Account for significant hanging rope weight, other supports and acceleration. During a transient the simple $mg$ reference is insufficient. Use measured tangents near the contact and compute

$$
\mu_{\rm eff}=\frac{\ln(T_{\rm high}/T_{\rm low})}{\theta}.
$$

Use the onset of sliding for an estimate of static friction and a constant-speed interval for sliding friction. Very small angles and small tensions make the estimate sensitive to zero offsets. A slow sensor may miss the onset peak entirely. The capstan assumption must be tested separately for each guide. The inferred coefficient includes effects of rope construction and bearing geometry. It cannot be transferred directly to a belay device.

### Making two cameras and a single force channel useful

1. **Characterize the force meter first.** Record type, units, rated range, resolution, zero drift, export format, clock, display rate, internal sample rate, averaging and peak-hold mode. Under small safe static loads within its intended range, compare zero and several known loads on loading and unloading. Record repeatability. If the light bench loads barely register, use video only. A successful static check does not establish dynamic response. See [NIST on dynamic force calibration](https://www.nist.gov/publications/dynamic-force-calibration).
2. **Choose the observable before measuring.** An inline meter measures a strand tension. A sensor at a redirect sees a resultant, or its projection onto the sensor axis. For negligible eye mass, outward unit tangents $\mathbf t_1,\mathbf t_2$ give $\mathbf R=T_1\mathbf t_1+T_2\mathbf t_2$. A moving eye also has inertia, weight and possibly a sling load. One scalar reading cannot recover both unknown tensions. Do not compare it with the sum of peak tensions reached at different times.
3. **Use fixed viewpoints and actual timestamps.** A perpendicular side view and a scale in the plane suffice for planar motion. For 3D, use overlapping oblique views, calibrate lens distortion and relative camera poses with a known target at several depths, and check a known length withheld from calibration. Use a short exposure, ample light and the highest usable frame rate. At 120 FPS the spacing is 8.33 ms, at 240 FPS it is 4.17 ms. Check for duplicate frames, rolling shutter, variable rate and slow-motion export. [Validation of a calibrated multi-camera setup](https://www.nature.com/articles/s41598-023-46937-9) illustrates why the camera arrangement matters.
4. **Align clocks independently of the fall prediction.** Put a visible light change in both views near the beginning and end. For the bench sensor, film the displayed record or use a gentle identifiable load change visible in both video and data, repeated at the end. Fit offset and clock drift using those events. A display may lag, so keep that uncertainty. Do not shift each channel to make the simulated peak coincide with the measurement.
5. **Track the correct points.** Use the rope pattern or natural features and the device casing to distinguish material passage from a translating device. For a tilted rope, track along the local strand. Compare projected simulated landmarks in each camera when 3D triangulation is poor. Track distances and velocities over short fitted windows. Twice differentiating noisy pixel positions is a poor way to estimate peak force.
6. **Compare like with like.** Sample predictions at video timestamps. Apply the sensor's averaging and sample clock to the matching simulated channel. If undocumented, show the range over plausible delays and filters. With a slow display, compare steady loads only. With a verified, unsaturated time series, also compare impulse over the catch. A peak-hold number alone provides neither timing nor impulse.
7. **Separate fitting from validation.** Save at least three repeats where practical. Record the spread and an estimate of pixel, timing and force uncertainty. Reserve an angle, path or repetition before adjusting parameters. Use the same measured initial pose, slack and material state in the replay. A smaller difference than the repeat-to-repeat scatter is weak evidence for adding a parameter.

A compact record per trial would include original videos, the untouched force file, a photo of the instrument settings, calibration images and a sketch with coordinates. Store one CSV with time, camera ID, landmark, pixel coordinates and visibility, another with the original sensor clock, value and unit. Record rope identity, mass per metre, prior loading and rest time. Save the resolved simulation input alongside its solver step, initial segment count, capture rate and force window. Keep raw signals separate from the synchronized analysis.

## 3. Articulated people and impacts

### Which bodies need independent motion?

One skeleton can serve both people. Give each a **floating pelvis**, with no fixed world orientation or position. A useful first full figure has 13 rigid links. The head can have its own collision sphere on the torso, and the hands can initially move with the forearms. Render sticks between joints and draw the hands and feet with their orientation. Use rounded collision shapes with real thickness independently of drawing style.

| Links | Joint model | Why they matter |
|---|---|---|
| Pelvis, torso with head | Limited lumbar rotation in three axes | The harness can lift the pelvis while the upper body lags or rotates. |
| Two thighs, two shanks, two feet | Three-axis hips, hinge knees, limited ankle pitch and roll | A toe, heel or shin can contact the wall first. The knees can flex and the feet can slip or lift. |
| Two upper arms, two forearms with hands | Three-axis shoulders, hinge elbows, adjustable grip offsets | Arm motion changes balance and rope geometry. Add wrist rotation when its effect is measurable. |
| Small connector between the pelvis and device, if needed | Limited swing, independently of torso angle | Changes the line of action and the displacement of the rope entry point. |

Use [de Leva's segment parameters](https://pubmed.ncbi.nlm.nih.gov/8872282/) as population priors for mass fractions, centres of mass and inertia. Scale lengths from height or the recorded pose. Merge head and hand contributions with the parallel-axis theorem. Keep the sum of segment masses equal to the entered body mass and count harness and rope masses once. A photograph constrains segment lengths more reliably than segment inertia.

For a link with centre $\mathbf x$, orientation matrix $R$, body-fixed attachment offset $\mathbf a$, linear velocity $\mathbf v$ and angular velocity $\boldsymbol\omega$, use

$$
\mathbf r=R\mathbf a,\qquad
\mathbf x_A=\mathbf x+\mathbf r,\qquad
\mathbf v_A=\mathbf v+\boldsymbol\omega\times\mathbf r,\qquad
\boldsymbol\tau_A=\mathbf r\times\mathbf F_A.
$$

Tie the climber in at the harness. Attach the device and optional tether to separate points on the belayer's pelvis. This produces the appropriate moments about the body. A rigid harness mount is the first approximation. Add short webbing compliance only if relative motion of the body and harness has been measured independently of rope stretch.

There is a specific migration issue. [Today's setup](../../resources/user-interface/simulation-view.js) puts the belayer point at $y=0$, usually also the floor. A standing pelvis there would bury the legs. For new human scenarios, resolve foot contact and posture first, derive the device height, then resolve route heights, free rope length and slack with an explicit reference datum. Store both the physical floor and the initial harness coordinates. Keep old point scenarios and the fixed-anchor UIAA mass unchanged.

### How joints should respond

Separate three effects.

1. **Anatomical constraints** keep the two copies of a joint at the same point. Hinges constrain unwanted axes. Use a cone and twist limits for shoulders and hips. A hard end stop only blocks motion beyond the range. It must allow immediate return.
2. **Passive tissue resistance** opposes angular speed and rises smoothly near an end stop. For a first approximation, let $q$ be flexion in radians and $q_l,q_h$ the onset of resistance. With $[x]_+=\max(0,x)$, use $\tau_p=k_l[q_l-q]_+^2-k_h[q-q_h]_+^2-c_p\dot q$. The stiffnesses have units N m/rad² and damping N m s/rad. [Riener and Edrich](https://pubmed.ncbi.nlm.nih.gov/10327008/) measured coupling between neighbouring leg joints. The separate curves above deliberately omit that coupling.
3. **Active muscle effort** tracks a pose with limited strength. A useful first law is

$$
\tau_a=\operatorname{clamp}\big(K_p(q^*-q)+K_d(\dot q^*-\dot q),-\tau_{\max},\tau_{\max}\big).
$$

Here the starred quantities are desired angle and angular speed. Gains have units N m/rad and N m s/rad. Limit torque in N m and optionally positive power in W. Apply equal and opposite torques to adjacent links. Record $\tau_a\dot q$ as muscle power. Delayed changes of target represent a response to an observed event. Pre-existing muscle resistance acts immediately. [Tan, Liu and Turk](https://faculty.cc.gatech.edu/~turk/my_papers/stable_pd.pdf) describe a more stable implicit treatment if high gains become necessary.

**Climber.** Start from a measured pose at release, with any initial rotation. In flight, bring the limbs towards a configurable flexed pose. Let rope torque rotate the body at the catch. A second target can orient the feet for an approaching wall if reachable within the reaction time. At contact, allow the legs to yield under load. A straight leg with a nearly axial load has little bending moment and can transmit a sharp impulse. A bent leg usually has a greater lever arm, but its actual response also depends on the contact normal, joint limits and activation. A foot can miss the wall entirely. Include passive and braced variants to expose this uncertainty.

**Belayer.** Use separated feet with toes and heels, a small initial knee bend and an attainable hand position. A balance controller can vary ankle and hip targets using centre-of-mass motion and the supporting feet. [Stephens' balance study](https://www.cs.cmu.edu/~bstephe1/papers/iros07.pdf) is a starting point for the sagittal plane. Reduce that feedback as contact disappears. If the required reaction lies outside the available support or friction, allow a slide, step or loss of balance. In flight, moving the limbs can reorient the body but cannot impart momentum to the whole person. Start with passive loss of balance and leave active steps for a later version.

### Wall and floor contact

Use capsules along limbs, a torso shape, head sphere, and separate heel and forefoot contacts. For a sphere centre $\mathbf x_c$, radius $r$ and a plane through $\mathbf p$ with outward unit normal $\mathbf n$, the gap in metres is $g_n=\mathbf n\cdot(\mathbf x_c-\mathbf p)-r$. Evaluate contact velocity at the surface. Prevent fast limbs crossing the plane by resolving the first contact time or subdividing near impact. Check both wall and floor at corners.

The [current coupled solver](../../crates/fall-core/src/world/constraints.rs) projects positions and velocities for frictionless point contacts and slings. Extend it to angular motion and solve normal impulses, joint reactions, contact friction and taut slings **together**. For a single closing contact with pre-impact normal velocity $v_n^-<0$,

$$
J_n=-(1+e)m_{\rm eff} v_n^-,\qquad
m_{\rm eff}^{-1}=J M_c^{-1}J^T,\qquad
\lVert\mathbf J_t\rVert\leq\mu J_n.
$$

Here $J$ maps generalized velocity to normal speed, $M_c^{-1}$ is the inverse mass response consistent with the bilateral joints, $e$ is restitution, $\mu$ is the shoe or clothing friction coefficient, and impulses have units N s. Start inelastically with $e=0$. Multiple contacts require a coupled solve. Friction should stick if possible and otherwise oppose sliding. The existing rope-on-metal friction coefficients describe a different interface. See [MIT's multibody dynamics notes](https://underactuated.mit.edu/multibody.html).

A foot impulse changes pelvis motion through the joints. Later knee flexion and muscular work occur over time. **Report incoming normal speed, location, impulse and flexion**, keeping the first foot contact distinct from later hip or head contacts. Dividing a hard impulse by a 10 µs solver step gives an arbitrary peak. A physical contact-force curve requires measured sole, surface and tissue compliance. A separately specified reporting window can give a reproducible mean. It cannot establish injury risk.

## 4. A soft catch from body motion

The important coordinate is the device's motion **towards the first redirect**. With device point $D$, redirect $G$ and $\mathbf t=(\mathbf x_G-\mathbf x_D)/\|\mathbf x_G-\mathbf x_D\|$, the straight span changes at

$$
\dot\ell_{DG}=\mathbf t\cdot(\mathbf v_G-\mathbf v_D).
$$

For a fixed guide, a 0.30 m rise along a nearly vertical taut strand shortens the required path by about 0.30 m. The same rise with the strand 60° from vertical contributes about 0.15 m to first order. Slack, guide motion and friction determine when the climber feels this change. A jump changes geometry. Device slip changes the unloaded material available to the route. Record both.

**Three levels of simulation**

1. **Replay a trajectory.** Prescribe a measured device path for a diagnostic run, keep the same initial conditions, and record the work of the external actuator. This is a useful check on the rest of the system, with no claim to predict the belayer.
2. **Add an active leg to the point model.** Define a stance foot at floor height and a harness above it with a finite extension stroke. A compressive leg can push only while the foot is supported and the leg can extend. Use a passive support plus a smooth, bounded thrust. For a test waveform $F_a(t)=F_0\sin(\pi(t-t_0)/D)$ over $t_0<t<t_0+D$, the available extra impulse is $2F_0D/\pi$ N s. Integrate the actual force after clipping by contact, stroke, friction and work limits. Estimate parameters first from an unloaded hop. Distinguish the extra impulse from the total ground reaction, gravity and rope pull. A point constrained directly to the floor loses contact as soon as it rises, so it cannot produce a finite push without this leg or an explicitly modelled takeoff impulse.
3. **Transfer the action to the skeleton.** Change hip, knee and ankle targets from crouch to extension. Floor reaction produces the push. Remove the point-model thrust in this mode. Let heel and toe lift, tether tension and the wall determine how far the person moves. With the floor absent or after liftoff there can be no floor thrust. A fixed anchor never jumps.

Use a release-relative clock for scripted comparisons. For a reactive policy start a delayed response to an observable signal, such as a sustained rise in device-side tension. A preplanned movement may begin before rope engagement. A reactive trigger cannot anticipate a future peak. Sweep timing in simulation, keeping rope and slack fixed. An early movement can create slack or leave the belayer descending when the rope loads. A late movement can miss the first force peak. Report first stretch, lowest foot and harness heights, wall-normal speed at contact, peak tensions, top support load, tether impulse, belayer lift and muscle work. The setting with the lowest force may also have the least clearance.

**Experimental comparison.** [Edelrid's four test conditions](https://edelrid.com/int-en/knowledge/knowledge-base/belaying-passive-vs-active-vs-friction) used a 65 kg weight and a 65 kg belayer. The redirect was 7.5 m high and the weight started 1 m above it. The measured quantity was force at the redirect.

| Configuration | Passive | Active |
|---|---:|---:|
| Ordinary redirect | 4.0 kN | 2.9 kN |
| With additional OHM braking | 4.6 kN | 2.6 kN |

The first pair is an excellent check on the sign and possible scale of the effect. The reduction in this particular comparison was 27.5%. The second pair illustrates why one universal force reduction factor is inadequate. The OHM is an additional element on the route and needs its own law. Neither pair supplies a measured jump trajectory or a universal trigger time.

For a separate mathematical check, [Leuthäusser's liftable-belayer solution](https://journals.sagepub.com/doi/10.1177/1754337121992616) gives a simplified linear-rope limit. Use a controlled reduced case to check lift onset and stopping distance before adding active motion. Track changes in gravitational potential and kinetic energy separately from irrecoverable friction, joint damping and rope losses. A raised belayer can return energy later.

## 5. Rope passage through the belay device

### Make the brake an interior contact on a continuous rope

Today the belayer is the first tied rope endpoint. Extend the material path beyond that endpoint. The following order makes positive passage correspond to paying rope towards the climber.

```text
reserve tail → brake hand → device → guide hand → quickdraws → climber tie-in
                  |           |           |
                forearm    harness      forearm
```

The arrows indicate material order. Sliding can stop or reverse. The hands may open or let the rope move relative to them. They are temporary contacts, while the device remains threaded during the modelled catch. Give the tail a finite length and mass. For initial tests constrain its remote end or explicitly stop at the modelled limit of available rope. A depleted reserve must never silently supply extra rope or clear the device as if it were a bare tip at a draw.

The current [rope path](../../crates/fall-core/src/world/guide.rs) and [stick/slip solver](../../crates/fall-core/src/world/guide_friction.rs) already track relative passage, inertia, stops, reversals and frictional work. Reuse [material transport](../../crates/fall-core/src/world/passage.rs), including mass, strain and softening history crossing a contact. Give each contact its own resistance law. Preserve the existing carabiner law for the draws.

Let $T_L,T_B$ be local tensile pulls in N on the leader and brake sides **at the device**. Let $s$ be unloaded metres transferred from brake to leader side. Then $\Delta r_L=+\Delta s$ and $\Delta r_B=-\Delta s$. Let $u=\dot s$ in m/s, $\bar\lambda$ the mean local stretch ratio and $m_g$ the local sliding mass in kg. A useful extension of the current approximation is

$$
\Delta T=T_L-T_B,\qquad
u=0\ \text{can persist if}\ -R_s^-\le\Delta T\le R_s^+,
$$

$$
m_g\bar\lambda\dot u=\Delta T-\operatorname{sgn}(u)R_k^{\pm},
\qquad \dot E_{\rm loss}\simeq R_k^{\pm}\bar\lambda |u|.
$$

The nonnegative resistance bounds $R_s^\pm,R_k^\pm$ (N) may differ with direction and device state. Select the incipient direction at breakaway. Split a step at zero speed and retest sticking. If engagement arrests moving material, account for the stopping impulse and lost relative kinetic energy. Zero slip does no frictional work even at high tension. The energy formula uses the same local stretch approximation as the current guide. Audit the full energy balance as material crosses between unequal strains.

For a negligible-mass device in quasi-static balance, the rope pulls on the mounting point approximately as $T_L\mathbf t_L+T_B\mathbf t_B$, with both tangents pointing outwards. Include the moment about the pelvis and any resolved inertia. If both strands already load the shared attachment, this expression is a diagnostic. Adding it again doubles the load.

### Different mechanisms need different laws

| Device family | Physical observation | Proposed first law and remaining data |
|---|---|---|
| Tube, e.g. [Petzl REVERSO in harness mode](https://www.petzl.com/int/en/sport/products/belay-rappel-devices/reverso/D017AA00_SPO_a2rw0000000DcJvAAK.html) | Rope curvature, connector, friction grooves and brake-side tension determine resistance. | Begin with static and sliding gains $A_s,A_k$. For payout set $R^+=(A-1)T_B$. Fit the gains against brake angle and tension, then test sensitivity to rope diameter, condition and speed. No independent lock state. |
| [Petzl GRIGRI](https://media.petzl.com/sfc/servlet.shepherd/version/download/068Tx000009YCjEIAW#page=4) | A pivoting cam pinches the rope. The instructions describe the role of brake-side tension and free rotation of the device and cam. | First compare a locked reference with finite initial travel followed by near-locking. Later drive engagement by measured cam or equivalent closing motion, including brake-side tension. Fit the onset, closure curve and any post-engagement slip separately. |
| [Edelrid PINCH](https://edelrid.com/us-en/sport/belay-devices/pinch) | Cam assistance, a direct harness attachment option and a different rope path. Edelrid describes an independently activating mechanism and still requires brake-hand control. | Share the cam state representation but use different geometry and activation data. Do not copy GRIGRI parameters. Model the attachment offset explicitly. Lowering and anti-panic lever behaviour are outside a normal catch. |
| [Salewa ERGO BELAY](https://www.salewa.com/media/pdf/3a/4f/9d/b8c93646-c45e-4e74-9873-bb32a0994455.pdf#page=6) | The device tips and the rope is pinched between the specified carabiner and braking stud. | Use one tilt coordinate relative to the connector. Closing torque and grip depend on both strand directions. Transition from tube-like drag to high resistance when the gap closes. Measure orientation and passage together for the actual pairing. |
| Other geometry-assisted devices | The [Austrian Alpine Club comparison](https://www.alpenverein.at/portal/bergsport/sicheramberg/sportklettern/Dokumente/SicherungsgeraeteEmpfehlung2019.pdf#page=3) discusses SMART, JUL² and related designs. | Reuse the contact interface. Each design needs its own connector geometry, hysteresis and measured resistance. A common class does not imply a common slip distance. |

For a cam or tilting body a future intermediate model can use a dimensionless closure $z\in[0,1]$ with $\dot z=(z_{\rm eq}-z)/\tau_c$. The target depends on load, speed, orientation and design. Different closing and reopening branches prevent rapid switching. Let the extra resisting capacity be $zR_{\rm clamp}$, where $R_{\rm clamp}$ is in N and may depend on the applied load. This is a **candidate constitutive law**. Without measurements, bracket early and late engagement and report sensitivity. An ideal lock can instead impose zero relative speed through a constraint. Avoid an arbitrarily large friction coefficient when a strand unloads.

A ratio $A=\exp(\mu\theta)$ is a useful reference for a round guide. A tube can amplify force through rope distortion as well as sliding friction. [Stronge and Thomas](https://doi.org/10.1007/s12283-013-0147-6) measured variation with the device, rope and grip. If measured gains include local bending losses, exclude that contribution from any separate device-bend model. Keep elastic bending in the adjacent free spans.

[Petzl's device comparison](https://www.petzl.com/us/en/sport/tech-tips/product-information-and-specifications/influence-of-the-belay-device/CORDES-chute-influence-appareil_SPO_a77w0000000KywFAAS.html) found up to 30% less anchor load with a REVERSO 4 than a GRIGRI 2 in the tested falls, with greater climber displacement and considerable variation between catches. Use this as a paired comparison. It does not identify a unique slip curve or provide constants for newer models. I found no comparable open, synchronized traces of both strand tensions, rope travel and engagement for all four requested devices.

## 6. Hands and arms

**The brake hand is the first hand worth modelling.** It supplies resistance to the tail and influences its angle. The guide hand can alter the leader-side path, take up a little slack, move with the rope and transmit some force to the arm. It cannot be assumed to provide a second independent brake. A hand moving towards the device can supply rope even if the same material point remains in its grip.

Start with a separate moving grip on each side. Place it relative to the torso with a compliant, force-limited arm. Distinguish hand travel, rope motion through the hand and rope motion through the device. Fit a grip capacity $H_s$ in N. The hand can stick to a straight strand while the local tension difference is within $H_s$. If the limit is exceeded use a lower or equal sliding bound $H_k$ opposing relative motion. For a turning strand, resolve the vector reaction as well. If a normal squeeze $N_g$ is independently known, $H_s=\mu_h N_g$ is a first approximation. Tension data alone cannot identify both factors.

For an arm with current reach $\ell$ and target $\ell_0$, use a limited spring and damper along the reach direction, with stiffness in N/m and damping in N s/m. Replace it later with shoulder and elbow torques. Apply the reaction to the person at the correct point. Do not apply a second equivalent hand force at the harness. Keep a finite reach, allow slip or release of the guide contact, and prevent a virtual grip passing through the device. Distinguish a measured initial hand position from a delayed increase of grip. The first catch can depend mostly on the initial state.

A useful check in a straight, nearly massless brake strand is to let $L_{BD}$ be the unloaded length between brake hand and device and $s_H$ the unloaded length that entered through the brake hand. Then

$$
\Delta L_{BD}=\Delta s_H-\Delta s.
$$

A 5 cm decrease of this material inventory with no slip at the hand means 5 cm passed the device. A camera sees a **geometric** length change, so correct for stretch and curvature before interpreting it as inventory. With negligible reserve-side tension a quasi-static tube can hold roughly $A_s H_s$ on the loaded side in the limiting case. A single loaded-side force measurement constrains the product. Doubling grip and halving amplification can look identical.

[Manin et al.](https://doi.org/10.1007/978-0-387-46050-5_13) describe a laboratory substitute for the brake hand and measurements of rope passage and load. [CEN/TR 15151-3, §6.3](https://ecommerce.sist.si/catalog/standards/sist/7c8f21c1-6914-4912-8e81-47126d3fb0a4/sist-tp-cen-tr-15151-3-2026) varies prescribed brake-side load under controlled geometry. These are useful ways to separate grip from device response. Static, anonymized device curves cannot specify dynamic parameters for a named product.

For an eventual experiment with synchronized laboratory data, compare four simulations on the same recorded motion. Use a fixed brake-side boundary, then a moving brake hand, then an additional light guide contact, then both articulated arms. Compare device travel, leader-side force, hand displacement and work at each contact. Keep the simplest model whose improvement persists on held-out trials.

## 7. Implementation and checks

Keep these additions opt-in and in the dependency-free Rust core. The 1D ratings fitter, existing point-body mode, historical JavaScript comparisons and UIAA rig should remain independent of human anatomy or belay technique. Start with headless scenarios. Choose the simplest model that can be falsified at each stage.

| Order | Deliverable | First discriminating check |
|---|---|---|
| 1 | Reconstruct the passive field geometry and a Petzl case. Add separate outputs for settled displacement and the first minimum. | Predict belayer lift across masses with one rope and one set of guide parameters. Compare with the published points and uncertainty. |
| 2 | Measured device-path input and finite-stroke point belayer, with the rope locked to the device. | Turn activity off to recover passive motion. An unsupported belayer cannot gain upward momentum from the leg. Check work and minimum height over a timing sweep. |
| 3 | Finite tail, device contact and a prescribed brake-side load on a bench fixture. | Compare frictionless passage, prescribed gain and lock against known limits. Conserve total rest length and mass through slip, reversal and remeshing. |
| 4 | Add a compliant moving grip, then generic cam and tilt laws. | Compare held-out slip and tension histories, with device travel tracked separately. Leave product names out of selectable quantitative presets until calibrated. |
| 5 | Floating harness and torso, then two articulated legs with foot contacts. | Check a passive pendulum, an offset harness pull and a drop of a simulated two-link leg against a plane. Compare bent and extended poses, including loss of contact. |
| 6 | Full 3D arms, body balance and contact-aware postures. | Check the same falls with the guide hand inactive and active. Look for unexplained momentum, arm overextension, hand/device crossing and implausible self-intersections. |
| 7 | Replay, controls and experimental overlays. | Show uncertainty, device passage, hand travel, floor clearance and wall contact separately. Preserve playback of the original point-body files. |

### Integration details that matter here

- [Body attachments](../../crates/fall-core/src/world.rs) currently coincide with centres. Introduce offset attachment position, velocity, inverse mass response and applied force/impulse including torque behind a common interface. Start with a single rotating segment. Use a normalized quaternion, a positive inertia tensor and a test for free rotation. For the full 13-link figure that is 26 links for the pair. Avoid allocating dense matrices over every rope node. Solve local joint and contact constraints iteratively with shared body velocities.
- [Scenario construction](../../crates/fall-cli/src/scenario.rs) currently associates a tether with the tied first endpoint. [Recording](../../crates/fall-cli/src/record.rs) and [rope statistics](../../crates/fall-cli/src/channels.rs) also rely on path order. Introduce explicit roles for the belayer, brake, hand contacts, route eyes and tie-in. Keep the tether on the harness. Preserve the belayer-side **loaded** strand channel even when a long tail precedes it. Report active-route strain and whole-rope strain separately, with the appropriate instantaneous rest lengths.
- At [settling](../../crates/fall-core/src/world/settling.rs), hold the intended pose and device state, preserve rope history and start response clocks at release. A held standing pose may collapse under gravity if its support torques are missing. Check static balance before interpreting a fall. Do not initialize a climber with fictitious holds after release.
- In the [world step](../../crates/fall-core/src/world/step.rs), evaluate control inputs from the accepted state, assemble gravity and rope loads, solve relative passage and constrained motion, resolve events and commit together. Re-evaluate the brake if the hand or device changes direction during that interval. Subdivide at grip changes, lock, liftoff and impacts when required. Retry must restore passage, contact state, timers, commanded work and joint state. Never apply a trigger twice.
- Keep the existing rope step initially. Interpolate targets between controller updates. Check convergence of contact time, impulse and cumulative slip with step refinement. Run a small set with 70 nominal route segments, 10 µs nominal step, 1,000 FPS recording and a 50 ms force window, then vary step and mesh separately. Preserve the exact resolved positions, velocities, slack, material coefficients, tail inventory and controller inputs. Record sub-frame events at solver time. Retain the original force series or define any additional filtering explicitly.
- Use the [capture format's separate playback and rerun requirements](../capture-format-v1.md). Store fixed skeleton geometry once, sampled physical poses with stable IDs, and event times and impulses. Keep joint targets, grip laws and device parameters in the rerun input. An optional pose overlay can coexist with a point-harness replay. Require the new playback feature if the recording cannot be interpreted without it. Keep drawing style in the UI.

### What would convince me?

A believable animation is useful, but a model should also predict new observations. The strongest early result would be **one measured friction model predicting both single-guide and multi-guide motion**, and **one passive belayer model predicting both people's displacements across the mass sweep**. For the later features, insist on at least two independent observables. A softer rope, a rising belayer and a slipping brake can all lower a force peak. Only simultaneous measurements of path geometry, rope passage and loading can distinguish their contributions reliably.
