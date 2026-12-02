// Compare a stopped fall with the same fall run to completion. A fixed number
// of physics steps per batch makes the Stop time independent of machine speed.
const assert = require('node:assert/strict');
const {createHash} = require('node:crypto');
const E = require('./engine.cjs');

const settings = E.configuration({'frame-rate': 40});
const input = E.seededSetup(() => E.resolveFallInput(settings));
const stepsPerBatch = 5001;

function run(stopAfterFirstBatch) {
  E.PHYSICS_GLOBALS.idCounter = 0;
  const simulation = new E.JavaScriptFallSimulation(input, {
    stepSize: settings['physics-step-size'] / 1000,
    duration: settings['simulation-duration'],
    frameRate: settings['frame-rate']
  });
  const view = new E.FallSimulationView(settings, simulation);
  simulation.start();
  let batches = 0;
  let result;
  do {
    let steps = 0;
    result = simulation.advanceBatch(() => ++steps === stepsPerBatch, () => { batches++; });
    if (stopAfterFirstBatch && batches === 1) view.stop();
  } while (result === null);

  assert.equal(result.completed, !stopAfterFirstBatch);
  if (stopAfterFirstBatch) assert.equal(batches, 2);
  const frames = result.frames.map(frame => view.displayFrame(frame));
  const digest = createHash('sha256').update(JSON.stringify(frames)).digest('hex');
  console.log(result.completed ? 'Completed' : 'Stopped', result.time, 's,', frames.length, 'frames, SHA-256', digest);
  return frames;
}

const partial = run(true);
const full = run(false);
assert.ok(partial.length > 1 && partial.length < full.length);
assert.deepEqual(partial, full.slice(0, partial.length));
