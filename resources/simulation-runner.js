/**
 * Collects the measurements used in the result display at integration cadence.
 * One instance belongs to one run. Force magnitudes are weighted by the length
 * of each body step, including a fractional oldest sample at the window edge.
 */
class SimulationStatistics {
  /**
   * @param {(Body|Rope)[]} bodies bodies to measure
   * @param {number} forceWindow window duration in seconds
   */
  constructor(bodies, forceWindow = 0.05) {
    this.forceWindow = forceWindow;
    this.bodies = new Map();
    this.ropes = new Map();
    for (const body of bodies) {
      if (body instanceof Rope) {
        const force = body.currentStretchingForce;
        this.ropes.set(body.id, {
          speed: body.bodies[body.bodies.length - 1].velocity.norm(),
          force,
          climberStretching: force,
          belayerStretching: force,
          relativeElongation: 0
        });
      } else {
        this.bodies.set(body.id, {
          bolt: body.name === 'bolt', current: 0,
          forces: [], durations: [], duration: 0, weightedForce: 0,
          average: 0, peakForce: 0, peakSpeed: 0
        });
      }
    }
  }

  bodyStep(id, delta, force, speed) {
    const stats = this.bodies.get(id);
    // A fixed bolt also has a later velocity projection. Observe it once
    // after that correction so the sample spans the complete interval.
    if (!stats || stats.bolt) return;
    this.observe(stats, delta, force, speed);
  }

  /** The legacy sling has mass and elastic joints. Its support feels
   * the local force plus the impulse of the hard extension limit. Combine
   * vectors before taking the magnitude, even if they oppose each other.
   */
  boltStep(id, delta, force, impulse) {
    const stats = this.bodies.get(id);
    if (!stats?.bolt || delta <= 0) return;
    stats.current = (impulse ? force.plus(impulse.times(1 / delta)) : force).norm();
    this.observe(stats, delta, stats.current, 0);
  }

  observe(stats, delta, force, speed) {
    stats.weightedForce += delta * force;
    stats.forces.push(force);
    stats.durations.push(delta);
    stats.duration += delta;
    while (stats.duration - stats.durations[0] >= this.forceWindow) {
      stats.duration -= stats.durations[0];
      stats.weightedForce -= stats.durations[0] * stats.forces[0];
      stats.forces.shift();
      stats.durations.shift();
    }
    // Before release a bolt carries zero load. Extending an initial
    // impact backwards would count the same impulse many times.
    const excess = stats.duration - this.forceWindow;
    const edge = stats.bolt ? Math.max(0, excess) : excess;
    stats.average = (stats.weightedForce - edge * stats.forces[0]) / this.forceWindow;
    if (stats.bolt) stats.average = Math.max(0, stats.average);
    stats.peakForce = Math.max(stats.peakForce, stats.average);
    stats.peakSpeed = Math.max(stats.peakSpeed, speed);
  }

  ropeStep(id, speed) {
    const peaks = this.ropes.get(id);
    if (peaks) peaks.speed = Math.max(peaks.speed, speed);
  }

  ropeForces(id, force, climber, belayer, elongation) {
    const peaks = this.ropes.get(id);
    if (!peaks) return;
    peaks.force = Math.max(force, peaks.force);
    peaks.climberStretching = Math.max(peaks.climberStretching, climber);
    peaks.belayerStretching = Math.max(peaks.belayerStretching, belayer);
    peaks.relativeElongation = Math.max(peaks.relativeElongation, elongation);
  }

  /** Returns a copy of the current reporting values for one captured object. */
  sample(id) {
    const rope = this.ropes.get(id);
    if (rope) return {runningMaxima: {...rope}};
    const body = this.bodies.get(id);
    if (body) {
      if (body.bolt) return {
        boltLoad: body.current, average: body.average, averageWindow: this.forceWindow,
        runningMaxima: {force: body.peakForce, forceAvgWindow: this.forceWindow}
      };
      return {
        average: body.average,
        averageWindow: this.forceWindow,
        runningMaxima: {speed: body.peakSpeed, force: body.peakForce, forceAvgWindow: this.forceWindow}
      };
    }
    return null;
  }
}

/** Advances a world and samples results on the original fixed-step schedule. */
class SimulationRunner {
  /**
   * @param {PhysicsWorld} world
   * @param {number} stepSize integration step size in seconds
   * @param {number} targetTime requested simulation duration in seconds
   * @param {number} framesPerSecond desired capture rate
   * @param {SimulationStatistics|null} [statistics] optional recording of force averages and maxima
   */
  constructor(world, stepSize, targetTime, framesPerSecond, statistics = null) {
    this.world = world;
    this.stepSize = stepSize;
    this.captureInterval = 1 / framesPerSecond;
    this.totalSteps = Math.ceil(targetTime / stepSize);
    this.statistics = statistics;
    this.stepsDone = 0;
    this.lastCaptureTime = 0;
    this.frames = [];
    world.stepObserver = statistics;
  }

  get time() { return this.stepsDone * this.stepSize; }
  get completed() { return this.stepsDone === this.totalSteps; }

  /** Read the scene at its current time, including before force initialization for previews. */
  capture() {
    return {
      time: this.time,
      bodies: this.world.sample().map(body => ({
        body,
        statistics: this.statistics?.sample(body.id) ?? null
      }))
    };
  }

  /** Initialize the force accumulators and take the run's first frame. */
  start() {
    this.world.timeStep(0);
    this.frames.push(this.capture());
  }

  /** Advance one step and take a frame if its capture interval has elapsed. */
  step() {
    this.world.timeStep(this.stepSize);
    this.stepsDone++;
    if (this.time - this.lastCaptureTime >= this.captureInterval) {
      this.frames.push(this.capture());
      this.lastCaptureTime = this.time;
    }
  }
}
