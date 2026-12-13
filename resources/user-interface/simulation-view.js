/**
 * @typedef {Object} ForceSnapshot snapshot of the forces applied to a body at a given time
 * @property {number} current the current force (in Newton) applied to a given body
 * @property {number} [average] the averaged force (in Newton) applied to a given body over the last averageWindow seconds
 * @property {number} [averageWindow] the length of the force averaging window in seconds
 * @property {number} [climberStretching] the current stretching force (in Newton) at the climber's end of the rope; available for type 'rope'
 */

/**
 * @typedef {Object} StateSnapshot snapshot of the visible state of a body at a given time (excludes e.g. speed or acceleration)
 * @property {[number, number, number]} [position] the current position of a given body (in 3D, coordinates are in meters); available for type 'point mass'
 * @property {[number, number, number][]} [segmentPositions] the current positions of the rope segments (in 3D, coordinates are in meters); available for type 'rope'
 * @property {number} [elongation] the current elongation of the rope in meters; available for type 'rope'
 * @property {Color} [color] the color of the body
 * @property {number} [radius] the radius used for drawing the point mass (in meters), or the radius used for drawing segment joints of a rope
 * @property {number} [thickness] the thickness of the rope, used for drawing purposes (in meters)
 */

/**
 * @typedef {Object} MaximaSnapshot snapshot of running maxima statistics of a body (e.g. maximal speed, maximal applied force up to current time point)
 * @property {number} [speed] the running maximal speed (in m/s) (maximal speed of the climber's rope end in case of a rope)
 * @property {number} [force] the running maximal force (in Newton) applied to the body (stretching force in case of a rope)
 * @property {number} [forceAvgWindow] the length of the force averaging window in seconds, if the maximum force reported is taken from an averaged force value
 * @property {number} [climberStretching] the running maximal stretching force (in Newton) at the climber's end of the rope
 * @property {number} [belayerStretching] the running maximal stretching force (in Newton) at the belayer's end of the rope
 * @property {number} [relativeElongation] the running maximal relative elongation (elongation divided by rest length) of the rope
 */

/**
 * @typedef {Object} EnergySnapshot snapshot of the energy stored in a body
 * @property {number} kinetic the kinetic energy (in Joule)
 * @property {number} potential the potential energy (in Joule)
 * @property {number} [elastic] the elastic energy (in Joule) stored in a rope due to stretching
 * @property {number} [overall] the overall energy (in Joule) stored in the body
 */

/**
 * @typedef {Object} SpeedSnapshot snapshot of the current speed of a body
 * @property {number} current the current speed (in m/s) of a given body
 */

/**
 * @typedef {Object} ObjectSnapshot snapshot of the state of a body at a given time
 * @property {'point mass'|'rope'} type the type of the body, can be used e.g. to draw the body appropriately
 * @property {string} id a unique string identifying this body
 * @property {string} name a name for this body, interpretable by a human
 * @property {StateSnapshot} visibleState the current visible state of the body (excludes e.g. speed or acceleration)
 * @property {ForceSnapshot} [forces] the current forces applied to the body
 * @property {EnergySnapshot} [energy] the current energy stored in the body
 * @property {SpeedSnapshot} [speed] the current speed of the body
 * @property {MaximaSnapshot} [runningMaxima] some running maxima statistics (e.g. running maximal speed, etc.)
 */

/**
 * @typedef {Object} ClimbingFallSetup setup parameters for a climbing fall simulation
 * @property {number} wall-angle the angle of the climbing wall, in overhanging degrees
 * @property {number} climber-height height of climber above ground / belay in meters
 * @property {number} climber-weight weight of climber in kilograms
 * @property {number} [climber-wall-distance] distance of climber to wall in meters (measured parallel to the ground) (default is 0.3)
 * @property {number} climber-sideways number of meters the climber is placed to the right of the belay
 * @property {boolean} fixed-anchor whether the belay is a fixed anchor (otherwise it is assumed to be a moving mass)
 * @property {number} [belayer-weight] weight of belayer in kilograms (needed if belay is not a fixed anchor)
 * @property {number} [belayer-wall-distance] distance of belayer to wall in meters (measured parallel to the ground) (default is 0.5)
 * @property {number} draw-number number of quickdraws through which the rope passes (can be 0)
 * @property {number} [last-draw-height] height of last draw on climber's side above ground / belay in meters (needed if draw-number > 0)
 * @property {number} [draw-i-height] height of i-th draw (0-indexed) above ground / belay in meters (measured orthogonally to the ground). i should be replaced by a number in the property name.
 * @property {number} [draw-i-wall-distance] distance of i-th draw (0-indexed) to wall in meters (measured parallel to the ground) (default is 0.1). i should be replaced by a number in the property name.
 * @property {number} [draw-i-sideways] number of meters the i-th draw (0-indexed) is placed to the right of the belay. i should be replaced by a number in the property name.
 * @property {number} [friction-coefficient] friction coefficient of quickdraws (default is 0.125, see constructor of Body class)
 * @property {boolean} draw-slings whether to model the quickdraws as being attached to a bolt in the wall via a sling (otherwise, they are just fixed points)
 * @property {number} [draw-i-sling-length] length of each sling in metres, indexed from zero
 * @property {boolean} [belayer-fixed] tether the moving belayer to an independent wall bolt
 * @property {number} [belayer-bolt-height] bolt height from the belay origin in metres
 * @property {number} [belayer-bolt-sideways] lateral coordinate along the wall in metres
 * @property {number} [belayer-sling-length] maximum distance to the bolt in metres
 * @property {number} [slack] amount of rope slack in the system in meters (default is 0.1)
 * @property {boolean} [settle-rope] allow positive slack to settle before starting the fall clock
 * @property {number} rope-segments number of segments used for the simulation of the rope
 * @property {number} [elasticity-constant] linear or SLS compliance in 10^-3 per Newton
 * @property {Object} [rope-fit] manufacturer ratings, predictions, residuals and full-precision power-law coefficients
 * @property {number} rope-weight weight of the rope in kilograms per meter
 * @property {'linear'|'sls'|'power-law'} rope-model physical rope law
 * @property {number} rope-bend-damping the higher the value, the stiffer the rope (less bending)
 * @property {number} rope-stretch-damping the higher the value, the less springy the rope is
 * @property {boolean} ground-present whether the ground should be inserted as a barrier into the model (like the climbing wall); it might make sense to remove the ground in multi-pitch settings
 * @property {number} [ground-level] height of ground relative to the belay in meters, <= 0 because belay cannot be below ground (needed if ground-present is true)
 * @property {number} physics-step-size the time step size for a single step of the simulation in milliseconds
 * @property {number} frame-rate the rate at which snapshots are captured in the simulation in frames per second
 * @property {number} simulation-duration the time in seconds for which the fall simulation should be run (not computation time, but simulated time)
 * @property {'javascript'|'wasm'|'native'} [simulation-engine] execution host, defaulting to JavaScript for old configurations
 * @property {string} version the version of the climbing simulation for which this setup object was created
 * @property {string} versionDate the date corresponding to the above version
 */

/**
 * Translate current form values or a saved configuration to physical inputs.
 * Draw positions are resolved in rope order with the same jitter as the original
 * setup. Headless callers can supply coordinates directly to ClimbingFallWorld.
 * @param {ClimbingFallSetup} settings
 * @param {() => number} [random] source of the unit samples for the release offsets
 * @return {ClimbingFallInput}
 */
function resolveFallInput(settings, random = Math.random) {
  const has = key => Object.prototype.hasOwnProperty.call(settings, key);
  const belayerWallDistance = has('belayer-wall-distance') ? settings['belayer-wall-distance'] : 0.5;
  const climberWallDistance = has('climber-wall-distance') ? settings['climber-wall-distance'] : 0.3;
  const wallAngle = settings['wall-angle'];
  const wallSlope = Math.tan(Math.PI * wallAngle / 180);
  const climberHeight = settings['climber-height'];
  const climberPosition = [
    climberHeight * wallSlope + (climberWallDistance - belayerWallDistance) - 0.01 + 0.02 * random(),
    climberHeight,
    settings['climber-sideways'] - 0.01 + 0.02 * random()
  ];
  const belayerPosition = [-0.01 + 0.02 * random(), 0, -0.01 + 0.02 * random()];
  // Specify a bolt by height and lateral coordinate just like a draw.
  // The wall determines its third coordinate without normal jitter.
  const boltHeight = settings['belayer-bolt-height'];
  const belayerSling = settings['belayer-fixed'] ? {
    boltPosition: [boltHeight * wallSlope - belayerWallDistance, boltHeight, settings['belayer-bolt-sideways']],
    length: settings['belayer-sling-length']
  } : null;
  const drawSlings = settings['draw-slings'];
  const slack = has('slack') ? settings.slack : 0.1;
  const boltPositions = [];
  const slingLengths = drawSlings && has('draw-0-sling-length') ? [] : null;
  for (let i = 0; i < settings['draw-number']; i++) {
    const height = settings[`draw-${i}-height`];
    const distanceKey = `draw-${i}-wall-distance`;
    const drawWallDistance = has(distanceKey) ? settings[distanceKey] : 0.1;
    const lengthKey = `draw-${i}-sling-length`;
    slingLengths?.push(settings[lengthKey] ?? 0.2);
    // Keep the jitter sequence stable across equipment changes. New bolts
    // lie exactly on the wall. The archived setup generator has no length
    // fields and retains its original random wall-normal offsets.
    const xJitter = 0.02 * random();
    const x = height * wallSlope + ((drawSlings ? 0 : drawWallDistance) - belayerWallDistance);
    boltPositions.push([
      slingLengths ? x : x - 0.01 + xJitter,
      height,
      settings[`draw-${i}-sideways`] - 0.01 + 0.02 * random()
    ]);
  }
  return {
    wallAngle,
    belayerWallDistance,
    climberPosition,
    belayerPosition,
    climberMass: settings['climber-weight'],
    belayerMass: settings['fixed-anchor'] ? 0 : settings['belayer-weight'],
    ...(belayerSling ? {belayerSling} : {}),
    boltPositions,
    drawSlings,
    ...(slingLengths ? {slingLengths} : {}),
    frictionCoefficient: settings['friction-coefficient'],
    slack,
    ...(settings['settle-rope'] && slack > 0 ? {settleSeconds: 0.25} : {}),
    ropeSegments: settings['rope-segments'],
    ropeSettings: {
      // The JS preview builds the release mesh for all engines. The Rust
      // power-law run takes only geometry and masses from these JS springs.
      elasticityConstant: settings['rope-model'] === 'power-law' ? undefined : settings['elasticity-constant'] / 1000,
      weightPerMeter: settings['rope-weight'],
      ropeModel: settings['rope-model'] === 'power-law' ? 'sls' : settings['rope-model'],
      bendDamping: settings['rope-bend-damping'],
      stretchDamping: settings['rope-stretch-damping']
    },
    groundLevel: settings['ground-present'] ? settings['ground-level'] ?? 0 : null
  };
}

/** One visit to the setup form owns the offsets for its harnesses and draws. */
class FallSetupPreview {
  constructor() {
    this.offsets = [];
  }

  prepare(settings) {
    // A changed fit can reuse the same preview geometry.
    this.powerLaw = settings['rope-model'] === 'power-law';
    this.fit = this.powerLaw ? settings['rope-fit'] : undefined;
    // Sample an offset only on first seeing its coordinate. A clock change
    // or a new engine selection must not jitter the route again.
    let coordinate = 0;
    const input = resolveFallInput(settings, () => {
      if (coordinate === this.offsets.length) this.offsets.push(Math.random());
      return this.offsets[coordinate++];
    });
    // Allow intermediate edits, including changing the wall distance
    // before increasing the tether length. Never stretch a static sling
    // to make the preview feasible. Block starting until it fits.
    this.tetherProblem = '';
    this.tetherSpan = null;
    if (input.belayerSling) {
      const {boltPosition, length} = input.belayerSling;
      this.tetherSpan = Math.hypot(...boltPosition.map((x, i) => x - input.belayerPosition[i]));
      if (input.belayerMass === 0) this.tetherProblem = 'Select a moving belayer to use a tether.';
      else if (input.groundLevel !== null && boltPosition[1] < input.groundLevel)
        this.tetherProblem = 'Place the belayer bolt at or above the ground.';
      else if (this.tetherSpan > length + 1e-13)
        this.tetherProblem = 'Increase the sling length to at least ' + (Math.ceil(this.tetherSpan * 100) / 100).toFixed(2) + ' m.';
      if (this.tetherProblem) delete input.belayerSling;
    }
    const run = {stepSize: settings['physics-step-size'] / 1000,
      duration: settings['simulation-duration'], frameRate: settings['frame-rate']};
    const key = JSON.stringify([input, run]);
    if (this.key !== key || this.view.simulation.runner.stepsDone || this.view.simulation.runner.frames.length) {
      const simulation = new JavaScriptFallSimulation(input, run);
      // The JS runner projects the same points onto the wall and floor at
      // release. Show these coordinates in both previews before time advances.
      simulation.fall.physicsWorld.ensureBarrierConstraints();
      this.view = new FallSimulationView(settings, simulation);
      this.input = input;
      this.duration = run.duration;
      this.key = key;
    }
    return this.view;
  }

  /** Build a detached release description for a Rust worker or the native service. */
  spatialScenario() {
    if (this.tetherProblem) throw Error(this.tetherProblem);
    const {fall, runner} = this.view.simulation;
    if (runner.stepsDone || runner.frames.length)
      throw new Error('Build the spatial scenario before starting the JavaScript run.');
    if (this.powerLaw && !this.fit?.material) throw Error('Complete the power-law fit in Rope properties.');
    return resolvedRopeScenario(fall, this.input, {
      step_s: runner.stepSize, duration_s: this.duration,
      capture_interval_s: runner.captureInterval, force_average_s: runner.statistics.forceWindow
    }, {fit: this.fit});
  }
}

/** Approximate rope compliance from manufacturer inputs in SI units. */
function estimateRopeCompliance(impactForce, staticElongation, dynamicElongation) {
  const staticCompliance = staticElongation / (80 * GRAVITY_OF_EARTH);
  const dynamicCompliance = dynamicElongation / impactForce;
  return {
    staticCompliance,
    dynamicCompliance,
    weightedCompliance: 0.3 * staticCompliance + 0.7 * dynamicCompliance
  };
}

/** Owns browser scheduling and the presentation of one fall's captured frames. */
class FallSimulationView {
  /**
   * @param {ClimbingFallSetup} settings
   * @param {JavaScriptFallSimulation} [simulation] an existing simulation, e.g. a recorder's resolved fall
   */
  constructor(settings, simulation) {
    this.frameRate = settings['frame-rate'];
    this.stepSize = settings['physics-step-size'] / 1000;
    this.simulation = simulation ?? new JavaScriptFallSimulation(resolveFallInput(settings), {
      stepSize: this.stepSize,
      duration: settings['simulation-duration'],
      frameRate: this.frameRate
    });
    this.summary = this.simulation.summary;
    this.barriers = this.simulation.barriers;
  }

  /** Build the browser and saved-result shape from a physical frame. */
  displayFrame(frame) {
    return {
      time: frame.time,
      bodies: frame.bodies.map(({body, statistics}) => {
        const {type, id, name} = body;
        const isRope = type === 'rope';
        const geometry = isRope
          ? {segmentPositions: body.segmentPositions, elongation: body.elongation}
          : {position: body.position};
        const snapshot = {
          type, id: `${name} [${id}]`, name,
          visibleState: geometry
        };
        const tether = this.simulation.fall.belayerTether;
        if (id === tether?.id) snapshot.id = 'sling:belayer';
        if (id === tether?.bolt.id) snapshot.id = 'bolt:belayer';
        FallSimulationView.styleBody(snapshot);
        // Keep geometry for every object, even when its force and energy are omitted.
        if (statistics?.boltLoad !== undefined) {
          snapshot.forces = {current: statistics.boltLoad, average: statistics.average,
            averageWindow: statistics.averageWindow};
          snapshot.runningMaxima = statistics.runningMaxima;
        } else if (statistics) {
          const {current, climberStretching} = body.forces;
          snapshot.forces = isRope
            ? {current, climberStretching}
            : {current, average: statistics.average, averageWindow: statistics.averageWindow};
          const {kinetic, potential, elastic} = body.energy;
          snapshot.energy = isRope
            ? {kinetic, potential, elastic, overall: kinetic + potential + elastic}
            : {kinetic, potential, overall: kinetic + potential};
          if (body.speed) snapshot.speed = body.speed;
          snapshot.runningMaxima = statistics.runningMaxima;
        }
        return snapshot;
      })
    };
  }

  preview() {
    return this.displayFrame(this.simulation.preview()).bodies;
  }

  /** Shared defaults for previews, live runs and captures without styling. */
  static styles = new Map([
    ['climber', {color: new Color(151, 95, 96)}],
    ['belayer', {color: new Color(77, 136, 78)}],
    ['quickdraw', {color: new Color(52, 90, 93)}],
    ['bolt', {color: new Color(153, 153, 153), radius: 0.04}],
    ['rope', {color: new Color(241, 160, 45)}],
    ['sling', {color: new Color(102, 102, 102), radius: 0.015}],
    ['point mass', {color: new Color(128, 128, 128)}]
  ]);

  /** A saved replay can override any subset of the drawing properties. */
  static styleBody(body, role) {
    const isRope = body.type === 'rope';
    const key = role ?? body.name ?? body.type;
    const style = this.styles.get(key === 'eye' ? 'quickdraw' : key) ?? this.styles.get('point mass');
    body.visibleState.color ??= style.color;
    body.visibleState.radius ??= style.radius ?? (isRope ? 0.03 : 0.07);
    if (isRope) body.visibleState.thickness ??= 0.03;
  }

  /** Ask the engine to finish with the frames captured so far. */
  stop() {
    if (this.spatialStop) this.spatialStop.abort();
    else this.simulation.stop();
  }

  /** Load the selected Rust host only after Run. Keep an early Stop request
   * while the module loads or the native job is being created.
   */
  async runSpatial(engine, scenario, onProgress) {
    this.spatialStop = new AbortController();
    const signal = this.spatialStop.signal;
    const progress = run => onProgress(100 * run.lastSolverTime_s / run.requestedDuration_s, run.lastSolverTime_s);
    try {
      if (engine === 'wasm') {
        return await BrowserRust.run(scenario, {signal, onBatch: batch => progress(batch.run)});
      }
      if (engine === 'native') {
        const {runNativeFall} = await import('../native-run.mjs');
        return await runNativeFall(scenario, {signal, onProgress: progress});
      }
      throw Error('Unknown simulation engine.');
    } finally {
      this.spatialStop = null;
    }
  }

  /**
   * Advance in browser-sized batches and deliver the result at completion or Stop.
   * @param {(percent: number, time: number) => void} onProgress
   * @param {(completed: boolean, time: number, frames: {time: number, bodies: ObjectSnapshot[]}[], failure?: string, recording?: object) => void} onDone
   * @param {'javascript'|'wasm'|'native'} [engine]
   * @param {Object} [scenario] resolved release for a Rust host
   */
  async run(onProgress, onDone, engine = 'javascript', scenario) {
    if (engine !== 'javascript') {
      const {frames, run, scene, file} = await this.runSpatial(engine, scenario, onProgress);
      for (const frame of frames) {
        for (const body of frame.bodies) FallSimulationView.styleBody(body);
      }
      this.frameRate = run.nominalFps;
      onDone(run.outcome === 'completed', run.lastSolverTime_s, frames, run.reason, {run, scene, file});
      return;
    }

    // Keep controls responsive during a long hold. A Stop here returns
    // the prepared frame at zero, never an intermediate preparation frame.
    let slice = Date.now();
    while (!this.simulation.prepareRelease(() => Date.now() - slice > 60)) {
      onProgress(0, 0);
      await new Promise(resolve => window.setTimeout(resolve, 0));
      slice = Date.now();
    }
    this.simulation.start();
    for (;;) {
      const started = Date.now();
      const result = this.simulation.advanceBatch(() => Date.now() - started > 500, onProgress);
      if (result !== null) {
        onDone(result.completed, result.time, result.frames.map(frame => this.displayFrame(frame)));
        return;
      }
      await new Promise(resolve => window.setTimeout(resolve, 10));
    }
  }
}

