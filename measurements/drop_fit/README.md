# What the four IFT drop tests say about rope tension

For a simulator user who has a rope datasheet, the recommended calibration starts from the three catalogue ratings, then refines two parameters in a short virtual drop. The fit below using entire recordings provides a comparison benchmark. [Calibration from manufacturer ratings](#calibration-from-manufacturer-ratings)

An 80 kg mass put **4.07–4.37 kJ** of work into stretching the rope on the first catch. The rope returned **0.75–1.02 kJ** to the mass on its way back up, or **19–24%**. A spring with a single force for each elongation would trace the same path in both directions and return all its stored work over a closed cycle. The different loading and unloading paths, and the smaller loop on the next bounce, are the most informative features of these recordings.

**For reproducing these falls, use a mildly nonlinear spring in series with one slowly recovering extension.** Allow that internal extension to change faster while the taut rope shortens. This captures the nearly straight first loading branch, the delayed force peak and the steep unloading branch with one internal state. Fitting the whole record gives the following results. Peaks in the measured columns are from the smoothed, baseline-corrected force signal described below.

| Drop | Diameter | First peak, measured / model (kN) | Maximum effective elongation, measured / model (m) | Work returned, measured / model | Second peak, measured / model (kN) |
|---|---:|---:|---:|---:|---:|
| 1 | 9.2 mm | 7.17 / 7.03 | 1.281 / 1.290 | 20.1% / 20.5% | 2.47 / 2.57 |
| 2 | 8.7 mm | 8.10 / 7.88 | 1.103 / 1.111 | 23.8% / 22.8% | 2.95 / 3.22 |
| 3 | 9.8 mm | 8.37 / 8.14 | 1.118 / 1.111 | 23.6% / 23.0% | 3.05 / 3.30 |
| 4 | 8.9 mm | 8.27 / 8.34 | 0.888 / 0.914 | 18.6% / 19.3% | 2.92 / 3.09 |

The largest first-extension error is 26 mm. The model overpredicts every second peak by 0.10–0.27 kN. Drop 4 also has a shoulder on the way up to peak force that the smooth law misses. These are fits to four different specimens, each at one drop severity. Diameter alone does not explain their ordering. [Whole-record coefficients and errors](whole-record.csv) · [Measured peaks and work](observed.csv)

![Measured force–elongation loops and whole-record model predictions for all four ropes](whole-record.png)

## Matching the two clocks

1. **Recover each sampling grid.** The force rows span a regular 0.5 ms grid. The printed times in reports 2 and 3 occasionally round adjacent instants to the same millisecond. Reconstructing the grid from the row count and endpoints reproduces every printed time to within 0.5 ms. Height is a shorter sequence at the head of the displacement column, followed by zero padding. As an independent first estimate of its interval, fit $h_n=A+Bn+Cn^2$ to the descent above −2.3 m. With upward-positive height, free fall gives $\Delta t=\sqrt{-2C/g}$. Free-fall residuals are 2.5–4.1 mm RMS.
2. **Use the acceleration during both catches to determine offset and rate.** The EN 892 measurement is the force the rope applies to the falling mass. During a catch the loaded strand is nearly vertical, so $F\simeq m(g+\ddot h)$. For a trial clock $t_n=t_0+n\Delta t$, estimate acceleration from $(h_{n+4}-2h_n+h_{n-4})/(4\Delta t)^2$. This is a triangular average of acceleration. Apply the identical average to the unfiltered, baseline-corrected force by integrating it twice and taking the same second difference. Minimize the squared force mismatch near the first two height minima, using only windows fully inside both recordings. The sharp first pulse locates the clocks relative to each other. The next pulse, about a second later, distinguishes an offset from a rate error. The peak times seed the search. The fit uses the waveforms and preserves the observed lead of peak force over maximum extension, about 10–27 ms. [Rig geometry](../UIAANormFall_Setup.png) · [EN 892:2012, §§5.6.2.4–6](../UIAANormFall_BS_EN_892_2012.pdf)
3. **Set the elongation reference after matching the clocks.** Detect the first sustained force rise with the existing 10 ms moving-average detector, then backtrack to its low onset threshold. Interpolate height at that instant to get $h_e$. The plotted elongation is $\max(0,h_e-h)$, the extra downward travel since engagement. The strand's 80 mm horizontal offset changes its vertical projection by less than 0.1% in the loaded region. This gives an effective elongation of the test assembly, including knot tightening and any rope movement at the orifice. The reports' dynamic elongation percentages use a preloaded hanging datum and a reference length. They answer a different question. [Onset detector and free-fall calculation](../rope_elongation_force_plot_v2.py)

| Drop | Free-fall / final frame interval (ms) | Frame 0 on force clock (ms) | Engagement on force clock (s) | Engagement height (m) | Incident speed (m/s) | Timing fit RMS (kN) |
|---|---:|---:|---:|---:|---:|---:|
| 1 | 13.990 / 14.032 | +5.44 | 0.8860 | −2.301 | 9.47 | 0.38 |
| 2 | 13.944 / 14.121 | +21.63 | 0.9097 | −2.305 | 9.38 | 0.24 |
| 3 | 13.902 / 14.117 | −2.68 | 0.8905 | −2.284 | 9.35 | 0.34 |
| 4 | 14.053 / 14.130 | +13.04 | 0.9090 | −2.293 | 9.45 | 0.30 |

I favor this alignment because it uses the known mass and two observed arrest shapes without assuming a rope stiffness or unloaded length. The older static-elongation rule, $h_e=0.3-2.8/(1+\epsilon_{\rm static})$ in metres, places engagement 20–82 mm away from the kinematic estimates. Matching the force and height peaks would remove a real signature of damping. The vendor-filtered peak also arrives 5.5–7.5 ms after the peak of the centered-smoothed raw signal. For plots and material fits, subtract the median raw force from 0.2–0.7 s, then apply a centered Gaussian with 3 ms standard deviation. The resulting four peaks agree with the report's filtered maxima to within 0.06 kN. [Clock diagnostics](clock.csv)

**Timing uncertainty matters more for the inferred material parameters than for the peak.** Reducing the acceleration half-window from four frames to three moves the first turning point on the force clock by 0.33–1.17 ms. As a separate sensitivity check, shifting the entire height clock by ±5 ms and refitting moves engagement by roughly ±47 mm. For drop 3, the inferred recovery time ranges from 2.36 to 5.79 s while its first predicted peak stays between 8.09 and 8.12 kN. The shifts of five milliseconds in either direction were chosen to probe sensitivity. Their size has no assigned statistical confidence level. A further check compares measured loading work with the incident kinetic energy plus gravitational work to the bottom. The measured work falls short by 2.3–4.9%. The data leave room for clock error, sensor error and guide or fixture effects. [Timing sensitivity](timing-sensitivity.csv) · [Work balance](observed.csv)

## The three rope laws

Let $x=h_e-h$ be downward travel, $v=\dot x$, and $z$ the slowly recovering part of the extension. The instantaneous spring carries tension only. With tension $T$ in kN, lengths in m and time in s, the selected law is

$$
T=k\max(x-z,0)^p,\qquad
\dot z=\frac{T/k_r-z}{\tau}\,M,\qquad
\dot x=v,\qquad \dot v=g-\frac{1000T}{m}.
$$

For a taut rope, $M=1+\beta\max(-v,0)$. During slack, $M=1$ and $z$ decays on the time scale $\tau$. The retarded element is a spring and dashpot in parallel, in series with the instantaneous spring. Its dashpot dissipates power $(T-k_r z)\dot z\geq0$. The shortening-speed term is an empirical way to capture the abrupt unloading on rebound. These records cannot distinguish between rearrangement of the rope fibres and losses in the fixture. Bedogni and Manes also measured different loading and unloading branches and used recovering residual strain in a more detailed constitutive law. [Bedogni & Manes, 2011](https://theuiaa.org/documents/safety/sdarticle.pdf)

| Candidate | Instantaneous spring | Retarded element |
|---|---|---|
| Linear solid | Linear, $p=1$ | Constant mobility, $\beta=0$ |
| Power spring | Fit $p$ per rope | Constant mobility, $\beta=0$ |
| Rebound-sensitive | Common $p=1.25$ | Fit $\beta$ per rope |

The common power was selected by the summed first-catch calibration loss over a grid of 1, 1.25, 1.5 and 1.75. All four ropes individually favored 1.25 on this grid. Each simulation starts at engagement with $x=z=0$ and incident speed from the free-fall parabola differentiated on the final clock. From there it predicts both force and height by advancing the equations. [Exponent comparison](exponent-scan.csv) · [Equations and fitting code](models.py)

| Drop | Whole-record $k$ (kN/m$^{1.25}$) | $k_r$ (kN/m) | $\tau$ (s) | $\beta$ (s/m) |
|---|---:|---:|---:|---:|
| 1 | 6.54 | 1.34 | 2.64 | 2.97 |
| 2 | 8.65 | 1.82 | 2.38 | 2.75 |
| 3 | 8.29 | 1.82 | 3.57 | 5.14 |
| 4 | 14.96 | 2.20 | 1.12 | 0.51 |

These are effective whole-rope coefficients for this rig. Applying them to individual simulation segments would require a strain-based formulation and a known active rope length. The end-of-record equilibrium constrains the hanging length after the drop. The tests provide little information about recovery over minutes, repeated independent falls, or how the fitted coefficients change with rope length, age or impact speed.

## How much do the later catches tell us?

For the three-candidate comparison, fit the force and height histories only from engagement to the first rebound apex. Also use one scalar from the end of the record, the median of the last 20 height frames. Treating it as a hanging equilibrium gives $x_\infty=(W/k)^{1/p}+W/k_r$, where $W=mg/1000$ in kN. The later force waveforms and intermediate heights are held out from material fitting. The clock still uses both catches. This is a within-drop prediction check.

| Drop and detailed plot | First active-pulse force RMSE, linear / power / rebound (kN) | Withheld second-pulse force RMSE, linear / power / rebound (kN) |
|---|---:|---:|
| [1 · 9.2 mm](drop-1.png) | 0.84 / 0.54 / **0.18** | 0.23 / 0.16 / **0.16** |
| [2 · 8.7 mm](drop-2.png) | 0.89 / 0.57 / **0.18** | 0.38 / **0.16** / 0.32 |
| [3 · 9.8 mm](drop-3.png) | 1.02 / 0.56 / **0.15** | **0.26** / 0.29 / 0.47 |
| [4 · 8.9 mm](drop-4.png) | 0.65 / 0.40 / **0.22** | 0.56 / **0.27** / 0.28 |

The extra unloading term earns its place on the first catch for every rope. The constant-mobility power spring is a useful simpler choice for the later bounces. Drop 3 shows the clearest limit to the selected law. Its first-pulse error is 0.15 kN, yet its withheld second-pulse error reaches 0.47 kN. In the detailed plots, dots on the measured loops mark native height samples, and shading in the time histories marks the fitted interval. The two channels have different end times, so the height histories extend beyond the force histories. [Comparison parameters](parameters.csv) · [Per-model errors and energy return](scores.csv)

The comparison minimizes the sum of mean squared force and height errors scaled by 0.25 kN and 0.025 m respectively. Force is sampled every 5 ms for fitting. Height uses its native frames. These scales set the relative priorities of the fit. The first-pulse score ends at the beginning of the first 20 ms interval below 0.1 kN after the bottom. The second-pulse score uses ±180 ms about the next bottom, clipped to the available force record. Later height errors exclude the 20 terminal calibration frames. Work is the path integral $\int T\,dx$ split at the first bottom. “Returned” refers to work on the mass by the first rebound apex. The remaining work includes dissipation and energy still stored in the system.

For the whole-record overlay at the top, refit the same law with $p=1.25$ to all available force and height samples on the fitting grids. Both stiffnesses can vary independently. First and later portions of each signal each contribute one normalized mean squared error, and the two peak forces each contribute one squared error on the same force scale. The resulting whole-record coefficients are useful for replaying these experiments. The separate withheld-pulse scores above are the measure of predictive performance.

## Calibration from manufacturer ratings

**Use the rebound-sensitive law with a shared estimate of impact softening. Solve the static rating algebraically, then refine two parameters against impact force and dynamic elongation.** On these four single ropes, the first-pulse force error averaged **0.45 kN RMS**, and the second peak was **0.28 kN too high on average**. Each held-out rope supplied only its published-style first impact force and two elongations to the fitter. The other three ropes supplied the defaults. The held-out force and height histories were used to score the predictions.

### What the three numbers constrain

Let $P$ be the reported **filtered** impact force in kN, $d$ the dynamic elongation and $s$ the static elongation, both expressed as fractions. We use the report headers at their available precision.

- **Static elongation** measures the increase from a 5 kg gauge load to 80 kg. The procedure preconditions the sample, lets it rest, then measures at the two loads after approximately 60 s each. We approximate those holds by equilibrium. The longest retardation time allowed in the calculation is 5 s. [EN 892:2012, §5.5](../UIAANormFall_BS_EN_892_2012.pdf) · [UIAA comparison of rope standards](https://www.theuiaa.org/documents/safety-standards/UIAA_110_2025_ExplantoryNote_v1.0.pdf)
- **Dynamic elongation** uses the hanging reference. For every IFT file, $(H_{\max}-H_0)/(H_0+0.30)$ reproduces the header to its printed precision, with depths positive downwards in metres. For example, drop 1 gives $(3.582-2.581)/(2.581+0.30)=34.74\%$. This matters because the older 2012 document in the repository uses a fixed 2.80 m denominator. During calibration, the model must predict the 80 kg hanging length and the bottom. The lab's $H_0$, $H_{\max}$, engagement height and incident speed are unavailable to the fitter. [UIAA 101](https://www.theuiaa.org/documents/safety-standards/UIAA_101-DynamicRopes-2025.pdf) · [CEN draft amendment describing the revised datum and setup, §§5.6.3–4](https://cdn.standards.iteh.ai/samples/58441/ac0bf9cfd25a40039b06ed46834704cb/SIST-EN-892-2012-oprA1-2015.pdf)
- **Impact force** and **maximum elongation** describe the first arrest. In all simulations the force maximum occurs on the way down. The shortening coefficient first acts on the way up. Any value of that coefficient gives the same three ideal ratings. A power spring with an unknown exponent also has an ambiguity. For drop 1, the original law matches all three ratings with either $(p,\tau)=(1.675,0.057\,\mathrm{s})$ or $(1.048,0.949\,\mathrm{s})$ after adjusting its stiffnesses. Those fits predict second peaks of 5.24 and 6.06 kN respectively. The measured value is 2.47 kN. [Per-rope fits](rating-fits.csv)

### An explicit starting formula

A quick energy calculation shows how far a purely elastic formula can go. For a lossless loading curve $T=P(x/X)^n$ reaching tension $P$ at bottom extension $X$, the work is $PX/(n+1)=W(H+X)$, where $H$ is the free-fall distance. Hence $n=PX/[W(H+X)]-1$. Taking $H=4.60$ m and the rough estimate $X=2.60[(1+s)(1+d)-1]$ gives $n=0.90,0.99,0.96,0.67$ for the four ropes. This describes a loading envelope. A conservative spring would give back all its work over a closed cycle, while the mass recovered only 19–24% on its first rebound.

Work in **strain** so the result can be used at another active rope length. Write $W=0.784532$ kN for the 80 kg test weight and $q=5/80$. Let $A$ and $B$ be the instantaneous and retarded equilibrium strains at $W$ before the drop. At force $F$, the initial equilibrium strain is $A(F/W)^{1/p}+BF/W$. The gauge definition fixes one exact relation. Introduce a share $0<u<1$ to enforce it for every trial:

$$
s=\frac{1+A+B}{1+Aq^{1/p}+Bq}-1,\qquad
A=\frac{us}{1-(1+s)q^{1/p}},\qquad B=\frac{(1-u)s}{1-(1+s)q}.
$$

Use a nominal just-taut length $L=2.60$ m, comprising 2.30 m to the orifice and 0.30 m on the fixed side. This gives an engagement speed $v_0=\sqrt{2g(2.30+L-0.30)}$ and a pre-drop hanging length $L_{80}=L(1+A+B)$. The target strain at the bottom is $E=(1+d)(1+A+B)-1$. The norm's setup weight hangs beyond the bollard wraps. Its transmitted tension is uncertain. Treating the active span as carrying the full 10 kg changed bottom errors from **0.5–3.9 cm** to **3.3–10.1 cm** here. Both reductions are saved. [Geometry sensitivity](rating-rig.csv)

The recordings also show that the settled mass is **0.317–0.456 m below its pre-drop hanging position**. Across the four drops, the median ratio $\rho=(H_{\rm settled}-H_0)/(H_{\max}-H_0)$ is **0.430**. To represent this with one extra flag, let the retarded strain at $W$ rise from $B$ to $B+C$ once tension first reaches $2W$, where $C=\rho\,d(1+A+B)$. Keep displacement, velocity and internal extension continuous at the switch. This lowers the retarded stiffness and its stored energy. The flag lasts for the simulated drop. The observations cover only a few seconds and cannot distinguish slow recovery, permanent rope set and knot tightening. Moving the switch from $1.5W$ to $3W$ changed the refitted second peak by at most 0.10 kN on these falls. The threshold dependence for smaller falls remains unmeasured. For each original law set $C=0$.

To estimate $u$ explicitly, take a provisional $\tau$ from the population defaults. Evaluate $E$ and $v_0$ at $u=1/2$ to estimate the loading duration $t_b=\pi LE/(2v_0)$. Approximate the force rise by a quarter sine. For a linear retarded element, its extension at $t_b$ is a fraction $\phi$ of the equilibrium response to the peak. With $R=P/W$,

$$
a=\frac{\pi\tau}{2t_b},\qquad
\phi=\frac{1+a\exp(-t_b/\tau)}{1+a^2},\qquad
A R^{1/p}+\phi R(B+C)=E.
$$

The last equation is **linear in $u$** once $\phi$ is fixed. Evaluate its left side minus its right side at $u=0$ and $u=1$, giving $g_0,g_1$. The seed is $u=-g_0/(g_1-g_0)$, clipped to the interior. This approximation treats force and extension as peaking together and applies the softer branch throughout loading. The numerical replay removes both approximations.

### Refinement and defaults for a new single rope

1. Use $p=1.25$, $\rho=0.4304$ and start $\tau$ at **2.51 s**. For the shortening term in strain units, use $b=\max(0,4.810\,\tau-4.292\,\mathrm{s})$, with $M=1+b\max(-\dot\epsilon,0)$ while taut. This population relation comes from the four earlier whole-record fits. A single median $b$ was also tested. Its held-out second-peak error was 0.71 kN versus 0.28 kN with the relation. The slope is empirical and uncertain with four specimens. [Population and leave-one-rope-out constants](rating-defaults.csv)
2. Solve for **$u$ and $\log\tau$** by replaying the first 0.45 s from engagement. Use the errors in $P$ and $d$, scaled by 0.1 kN and one percentage point. The bounds tested were $0.005\leq u\leq0.995$ and $0.01\leq\tau\leq5$ s. The solver uses a 1 ms output grid with local parabolic peak interpolation. A smooth simulated tension peak approximates the instrument-filtered peak. For a simulator, calculate once when the catalogue inputs change and cache the result. Stop when **both** rating residuals are within the precision of the inputs. If a bound prevents that, retain the residuals with the estimate.
3. Use $K=W/A^p$ for the instantaneous spring and $K_r=W/B$ before impact, then $K_r=W/(B+C)$ after the switch. In strain units $T=K\max(\epsilon-\zeta,0)^p$ and $\dot\zeta=(T/K_r-\zeta)M/\tau$. In a segment of rest length $\ell$, the displacement-form constants are $K/\ell^p$, $K_r/\ell$ and $b/\ell$. For example, the three inputs **8.10 kN, 33.24%, 6.70%** with the all-rope defaults give $K=27.76$ kN, $K_r=45.68$ then $4.59$ kN, $\tau=2.96$ s and $b=9.93$ s. [Runnable three-input calibration](ratings.py)

**Is the formula alone enough?** For the first three held-out ropes, its peak predictions were within 0.16 kN and dynamic elongations within one percentage point. For drop 4 it predicted **9.28 kN and 29.76%**, against **8.33 kN and 27.09%**. One bounded numerical update brought the first three ropes within 0.01 kN and 0.25 percentage points, but left drop 4 at **31.06%**. Full refinement matched all four triples to their printed precision in **15–24 short forward evaluations**, including numerical derivatives. These are single-mass first catches and can be computed independently of the site's segmented fall simulation. [Formula, single-update and converged results](rating-fits.csv)

### Comparison against withheld measurements

For each row below, each rope's defaults were calculated using only the **other three** ropes. The power law was tested both ways of closing its extra degree of freedom, fixing the training median $p$ or fixing the training median $\tau$. Each shortening fit used the training-only $b(\tau)$ unless stated otherwise. Waveforms were lined up at first engagement for scoring. Absolute heights, velocities, the second peak's amplitude and its time were predicted. Errors are equally weighted means over the four ropes. Catalogue residuals are the largest absolute errors over the four. All fits satisfy the static constraint algebraically.

| Model and quantity supplied by other ropes | First-pulse force RMSE (kN) | First catch and rebound height RMSE (m) | Second-peak mean absolute error (kN) | Max catalogue error, impact (kN) / dynamic (percentage points) |
|---|---:|---:|---:|---:|
| Original linear solid | 1.54 | 1.05 | 4.03 | 0.034 / 0.54 |
| Original power spring, fix $p$ | 1.33 | 0.86 | 3.38 | <0.001 / <0.01 |
| Original power spring, fix $\tau$ | 1.60 | 1.05 | 4.15 | <0.001 / <0.01 |
| Original rebound-sensitive, supply $p,b(\tau)$ | 1.07 | 0.73 | 2.70 | <0.001 / <0.01 |
| With impact softening, linear solid | 1.16 | 0.86 | 3.29 | 0.142 / 2.23 |
| With impact softening, power spring, fix $p$ | 0.64 | 0.20 | 0.84 | 0.003 / 0.18 |
| With impact softening, power spring, fix $\tau$ | 0.67 | 0.07 | **0.21** | 0.080 / 1.72 |
| **With impact softening, rebound-sensitive** | **0.45** | **0.04** | **0.28** | **<0.001 / <0.01** |

The power spring with a fixed recovery time is a simpler alternative if second-peak amplitude is the priority. The recommended law also matches the three inputs, better tracks the first force history, and predicts the second peak's time with a mean absolute error of **16 ms**. Its predicted second peaks for drops 1–4 are **2.73, 3.26, 3.41 and 3.10 kN**, compared with **2.47, 2.95, 3.05 and 2.92 kN** measured. All four are high. The mean predicted fraction of work returned is **21.4%** versus **21.5%** measured. [All fits and errors](rating-fits.csv)

![Held-out force and height predictions for each rope from its three ratings](rating-predictions.png)

The catalogue inputs themselves limit precision. Perturbing the three fields over all eight corners of ±0.05 kN impact, ±0.5 percentage points dynamic and ±0.05 percentage points static gave second peaks of **2.74–3.47 kN for drop 4**, even with identical population assumptions. This is a sensitivity range for rounding. The four first drops informed model selection as well as leave-one-out testing of the defaults. Transfer to other ropes, fall factors, light catches and repeated drops still needs independent measurements. [Rounding experiment](rating-rounding.csv)

## Reproduce

Run these commands from the repository root with Python 3.12.

~~~sh
python -m pip install numpy==2.5.4 scipy==1.18.1 matplotlib==3.11.2
python -B measurements/drop_fit/analyse.py
python -B measurements/drop_fit/analyse_ratings.py
~~~

The first script reads the four original CSVs, reconstructs the clocks, fits the models, runs the timing perturbations and writes five PNG figures and seven CSV tables in this directory. It uses deterministic starting points, an adaptive LSODA integrator, and a 1 ms output grid for plots and scores. The 1 ms interval is independent of the integrator's internal step. [Analysis entry point](analyse.py) · [Clock reconstruction](measurement.py)

The second command uses the first analysis's fitted coefficients to estimate population defaults, runs the catalogue-only comparisons, and writes four additional CSVs and the prediction figure. To fit an individual single rope with the saved population defaults, run the following command with impact force in kN, dynamic elongation in percent and static elongation in percent. [Catalogue benchmark](analyse_ratings.py)

~~~sh
python -B measurements/drop_fit/ratings.py 8.10 33.24 6.70
~~~
