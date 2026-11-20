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
 * @property {number} [slack] amount of rope slack in the system in meters (default is 0.1)
 * @property {number} rope-segments number of segments used for the simulation of the rope
 * @property {number} elasticity-constant elasticity constant of the rope in 10^-3 per Newton ("milli" per Newton)
 * @property {number} rope-weight weight of the rope in kilograms per meter
 * @property {'linear'|'sls'} rope-model which physical model to use for the rope (available models: linear spring, standard linear solid model)
 * @property {number} rope-bend-damping the higher the value, the stiffer the rope (less bending)
 * @property {number} rope-stretch-damping the higher the value, the less springy the rope is
 * @property {boolean} ground-present whether the ground should be inserted as a barrier into the model (like the climbing wall); it might make sense to remove the ground in multi-pitch settings
 * @property {number} [ground-level] height of ground relative to the belay in meters, <= 0 because belay cannot be below ground (needed if ground-present is true)
 * @property {number} physics-step-size the time step size for a single step of the simulation in milliseconds
 * @property {number} frame-rate the rate at which snapshots are captured in the simulation in frames per second
 * @property {number} simulation-duration the time in seconds for which the fall simulation should be run (not computation time, but simulated time)
 * @property {string} version the version of the climbing simulation for which this setup object was created
 * @property {string} versionDate the date corresponding to the above version
 */

/**
 * Translate current form values or a saved configuration to physical inputs.
 * Draw positions are resolved in rope order with the same jitter as the original
 * setup. Headless callers can supply coordinates directly to ClimbingFallWorld.
 * @param {ClimbingFallSetup} settings
 * @return {ClimbingFallInput}
 */
function resolveFallInput(settings) {
  const has = key => Object.prototype.hasOwnProperty.call(settings, key);
  const belayerWallDistance = has('belayer-wall-distance') ? settings['belayer-wall-distance'] : 0.5;
  const climberWallDistance = has('climber-wall-distance') ? settings['climber-wall-distance'] : 0.3;
  const wallAngle = settings['wall-angle'];
  const wallSlope = Math.tan(Math.PI * wallAngle / 180);
  const climberHeight = settings['climber-height'];
  const climberPosition = [
    climberHeight * wallSlope + (climberWallDistance - belayerWallDistance) - 0.01 + 0.02 * Math.random(),
    climberHeight,
    settings['climber-sideways'] - 0.01 + 0.02 * Math.random()
  ];
  const belayerPosition = [-0.01 + 0.02 * Math.random(), 0, -0.01 + 0.02 * Math.random()];
  const drawSlings = settings['draw-slings'];
  const boltPositions = [];
  for (let i = 0; i < settings['draw-number']; i++) {
    const height = settings[`draw-${i}-height`];
    const distanceKey = `draw-${i}-wall-distance`;
    const drawWallDistance = drawSlings ? 0 : (has(distanceKey) ? settings[distanceKey] : 0.1);
    boltPositions.push([
      height * wallSlope + (drawWallDistance - belayerWallDistance) - 0.01 + 0.02 * Math.random(),
      height,
      settings[`draw-${i}-sideways`] - 0.01 + 0.02 * Math.random()
    ]);
  }
  return {
    wallAngle,
    belayerWallDistance,
    climberPosition,
    belayerPosition,
    climberMass: settings['climber-weight'],
    belayerMass: settings['fixed-anchor'] ? 0 : settings['belayer-weight'],
    boltPositions,
    drawSlings,
    frictionCoefficient: settings['friction-coefficient'],
    slack: has('slack') ? settings.slack : 0.1,
    ropeSegments: settings['rope-segments'],
    ropeSettings: {
      elasticityConstant: settings['elasticity-constant'] / 1000,
      weightPerMeter: settings['rope-weight'],
      ropeModel: settings['rope-model'],
      bendDamping: settings['rope-bend-damping'],
      stretchDamping: settings['rope-stretch-damping']
    },
    groundLevel: settings['ground-present'] ? settings['ground-level'] ?? 0 : null
  };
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
  /** @param {ClimbingFallSetup} settings */
  constructor(settings) {
    const scenario = new ClimbingFallWorld(resolveFallInput(settings));
    const world = scenario.physicsWorld;
    this.summary = scenario.summary;
    this.barriers = world.barriers.map(({normal, shift}) => ({normal: normal.copy(), shift}));
    this.frameRate = settings['frame-rate'];
    this.stepSize = settings['physics-step-size'] / 1000;
    this.stopRequested = false;

    const lastDrawId = scenario.deflectionPoint?.id;
    const measuredBodies = world.capturedBodies.filter(body =>
      body.name !== 'bolt' && body.name !== 'sling' && (body.name !== 'quickdraw' || body.id === lastDrawId)
    );
    this.runner = new SimulationRunner(
      world, this.stepSize, settings['simulation-duration'], this.frameRate, new SimulationStatistics(measuredBodies)
    );
    this.styles = new Map([
      ['climber', {color: new Color(151, 95, 96)}],
      ['belayer', {color: new Color(77, 136, 78)}],
      ['quickdraw', {color: new Color(52, 90, 93)}],
      ['bolt', {color: new Color(153, 153, 153), radius: 0.04}],
      ['rope', {color: new Color(241, 160, 45)}],
      ['sling', {color: new Color(102, 102, 102), radius: 0.015}]
    ]);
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
        const {color, radius = isRope ? 0.03 : 0.07} = this.styles.get(name);
        const snapshot = {
          type, id: `${name} [${id}]`, name,
          visibleState: {...geometry, color, radius}
        };
        if (isRope) snapshot.visibleState.thickness = 0.03;
        // Keep geometry for every object, even when its force and energy are omitted.
        if (statistics) {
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
    return this.displayFrame(this.runner.capture()).bodies;
  }

  /**
   * Advance in browser-sized batches and deliver the result at completion or Stop.
   * @param {(percent: number, time: number) => void} onProgress
   * @param {(completed: boolean, time: number, frames: {time: number, bodies: ObjectSnapshot[]}[]) => void} onDone
   */
  run(onProgress, onDone) {
    const runner = this.runner;
    runner.start();
    const runBatch = () => {
      const started = Date.now();
      while (runner.stepsDone < runner.totalSteps) {
        runner.step();
        if (Date.now() - started > 500) {
          onProgress(runner.stepsDone / runner.totalSteps * 100, runner.time);
          if (this.stopRequested) break;
          window.setTimeout(runBatch, 10);
          return;
        }
      }
      const frames = runner.frames.map(frame => this.displayFrame(frame));
      runner.frames.length = 0;
      onDone(runner.completed, runner.time, frames);
    };
    runBatch();
  }
}

