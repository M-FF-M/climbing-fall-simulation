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
    // peaks for the rope, its endpoints, the top draw and every bolt.
    const lastDrawId = this.fall.deflectionPoint?.id;
    const measuredBodies = world.capturedBodies.filter(body =>
      body.name !== 'sling' && (body.name !== 'quickdraw' || body.id === lastDrawId)
    );
    this.runner = new SimulationRunner(world, stepSize, duration, frameRate, new SimulationStatistics(measuredBodies));
    const seconds = input.settleSeconds ?? 0;
    if (!Number.isFinite(seconds) || seconds < 0 || seconds / stepSize > 1e7)
      throw Error('Invalid preparation duration.');
    this.preparationSteps = seconds === 0 ? 0 : Math.max(1, Math.round(seconds / stepSize));
    this.preparedSteps = 0;
    this.stopRequested = false;
  }

  /** Sample the current physical state for preview without advancing or initializing the forces. */
  preview() {
    return this.runner.capture();
  }

  /** Advance the held setup without ticking the recording clock. The
   * observer stays detached until release, so even a brief initial force
   * transient cannot enter a peak or the 50 ms averaging window.
   * @param {() => boolean} shouldYield host scheduling callback
   * @return {boolean} whether the complete release is now available
   */
  prepareRelease(shouldYield) {
    if (this.preparedSteps === this.preparationSteps) return true;
    const {world, stepSize, statistics} = this.runner;
    if (this.preparedSteps === 0) {
      world.stepObserver = null;
      this.fall.holdRoute();
      world.timeStep(0);
    }
    while (this.preparedSteps < this.preparationSteps) {
      world.timeStep(stepSize);
      this.preparedSteps++;
      if (this.preparedSteps < this.preparationSteps && shouldYield()) return false;
    }
    this.fall.releaseRoute();
    world.stepObserver = statistics;
    return true;
  }

  /** Headless callers can start directly. The browser prepares in batches.
   * Recompute forces after removing the holds before capturing time zero.
   */
  start() {
    this.prepareRelease(() => false);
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
    // Keep the historical batch boundary for a running fall. A request
    // received during preparation has no fall step to finish.
    if (this.stopRequested && this.preparationSteps && runner.stepsDone === 0)
      return {completed:false, time:0, frames:runner.frames.splice(0)};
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
