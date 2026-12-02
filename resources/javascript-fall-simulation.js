/** Runs one fall with the JavaScript engine from already resolved coordinates. */
class JavaScriptFallSimulation {
  /**
   * @param {ClimbingFallInput} input physical setup, including the actual bolt and endpoint positions
   * @param {Object} runSettings
   * @param {number} runSettings.stepSize fixed integration step in seconds
   * @param {number} runSettings.duration requested duration in seconds
   * @param {number} runSettings.frameRate capture frequency in frames per second
   */
  constructor(input, {stepSize, duration, frameRate}) {
    this.fall = new ClimbingFallWorld(input);
    const world = this.fall.physicsWorld;
    this.summary = this.fall.summary;
    this.barriers = world.barriers.map(({normal, shift}) => ({normal: normal.copy(), shift}));

    // Sample the geometry of every visible body. Record force histories and
    // peaks for the rope, its endpoints and the draw nearest the climber.
    const lastDrawId = this.fall.deflectionPoint?.id;
    const measuredBodies = world.capturedBodies.filter(body =>
      body.name !== 'bolt' && body.name !== 'sling' && (body.name !== 'quickdraw' || body.id === lastDrawId)
    );
    this.runner = new SimulationRunner(world, stepSize, duration, frameRate, new SimulationStatistics(measuredBodies));
    this.stopRequested = false;
  }

  /** Sample the current physical state for preview without advancing or initializing the forces. */
  preview() {
    return this.runner.capture();
  }

  /** Initialize forces and capture the run's first frame at time zero. */
  start() {
    this.runner.start();
  }

  /** Request a partial result at the next progress update. */
  stop() {
    this.stopRequested = true;
  }

  /**
   * Advance whole physics steps until the host needs control or the run ends.
   * The returned time is the last integration time in seconds. The last captured
   * frame can be earlier because the capture interval is independent of the step.
   * @param {() => boolean} shouldYield called after each step to check the host's batch budget
   * @param {(percent: number, time: number) => void} onProgress called at each batch boundary
   * @returns {{completed: boolean, time: number, frames: ReturnType<SimulationRunner['capture']>[]} | null}
   *          the captured physical frames on completion or Stop, or null to schedule another batch
   */
  advanceBatch(shouldYield, onProgress) {
    const runner = this.runner;
    while (runner.stepsDone < runner.totalSteps) {
      runner.step();
      if (shouldYield()) {
        onProgress(runner.stepsDone / runner.totalSteps * 100, runner.time);
        if (this.stopRequested) break;
        return null;
      }
    }
    return {completed: runner.completed, time: runner.time, frames: runner.frames.splice(0)};
  }
}
