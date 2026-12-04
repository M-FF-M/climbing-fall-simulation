// Prescribed horizontal motion of one end of an SLS rope on the JS world's floor.
// Run through capture.py so the replay, diagnostic trace and inputs are archived together.
const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert/strict');
const E = require('./engine.cjs');
const [name, directory] = process.argv.slice(2);
const length = 0.80, travel = 0.20, driveTime = 2.4, duration = 3;
const segments = 32, offsetLimit = 0.001;
const randomOffsets = name === 'tabletop-random';
const seed = 61793;
const settings = E.configuration({
  'wall-angle': 0, 'belayer-wall-distance': 1, 'climber-wall-distance': 1 + length,
  'draw-number': 0, 'draw-slings': false, 'ground-present': true, 'ground-level': 0,
  'fixed-anchor': true, 'climber-weight': 0, 'climber-height': 0, 'climber-sideways': 0,
  'rope-segments': segments, 'slack': 0, 'simulation-duration': duration,
  'physics-step-size': 0.01,
});
const input = E.seededSetup(() => E.resolveFallInput(settings));
// Both endpoints are massless fixtures. Resolve their positions exactly and bypass
// setup jitter. The distant vertical wall never touches the specimen.
input.belayerPosition = [0, 0, 0];
input.climberPosition = [length, 0, 0];
const {fall, world, view, runner, dt} = E.scene(settings, input);
const rope = fall.rope;
// The random fixture uses one independent uniform draw per interior joint.
// Restart the generator here so form jitter cannot change the rope shape.
E.seededSetup(() => {
  for (let i = 1; i < segments; ++i) {
    const joint = rope.bodies[i];
    const offset = randomOffsets ? 2 * Math.random() - 1 : Math.sin(Math.PI * i / segments);
    joint.pos = new E.V(joint.pos.x, 0, offsetLimit * offset);
  }
}, seed);
// Initialize each Maxwell arm relaxed in this starting geometry,
// just as its constructor would do if supplied directly with these positions.
for (const segment of rope.ropeSegments) {
  const spring = segment.springStates[0];
  spring.updateTension();
  spring.viscExt = spring.currentLength - spring.restLength;
}
const initialRopeBodies = rope.bodies.map(b => ({position: b.pos.arr, velocity: b.velocity.arr, mass_kg: b.mass}));
const initialSprings = rope.ropeSegments.map(({springStates: [s]}) => ({
  restLength_m: s.restLength, viscousExtension_m: s.viscExt,
}));

// Sample both displacement and its derivative at the new step boundary. The
// world advances the free joints with the previous forces, then assembles the
// next forces using the new fixture and joint positions. No interior point is driven.
function placeJaw(time) {
  const phase = Math.PI * Math.min(time / driveTime, 1);
  fall.climber.pos = new E.V(length - travel * (1 - Math.cos(phase)) / 2, 0, 0);
  const speed = time < driveTime ? -travel * Math.PI * Math.sin(phase) / (2 * driveTime) : 0;
  fall.climber.velocity = new E.V(speed, 0, 0);
}

const replay = fs.openSync(path.join(directory, 'replay.json'), 'w');
const channels = fs.openSync(path.join(directory, 'channels.csv'), 'w');
fs.writeSync(replay, '{"configuration":' + JSON.stringify(settings) + ',"result":[\n');
fs.writeSync(channels, 'time_s,travel_m,span_m,contour_m,min_z_m,max_z_m,moving_end_rope_Fx_N\n');
const stride = Math.round(1 / (settings['frame-rate'] * dt));
assert.ok(Math.abs(stride * dt - .001) < 1e-14);
let frameCount = 0;
for (let step = 0; step <= Math.round(duration / dt); ++step) {
  runner.stepsDone = step;
  placeJaw(runner.time);
  world.timeStep(step === 0 ? 0 : dt);
  if (step % stride !== 0) continue;
  const points = rope.bodies;
  assert.equal(points.length, segments + 1);
  assert.ok(points.every(b => b.pos.y === 0 && Number.isFinite(b.pos.x) && Number.isFinite(b.pos.z)));
  const side = points.map(b => b.pos.z);
  const span = fall.climber.pos.x - fall.anchor.pos.x;
  const row = [runner.time, length - span, span, rope.currentLength,
    Math.min(...side), Math.max(...side), fall.climber.appliedForces.x];
  assert.ok(row.every(Number.isFinite));
  fs.writeSync(channels, row.join(',') + '\n');
  fs.writeSync(replay, (frameCount++ ? ',\n' : '') + JSON.stringify(view.displayFrame(runner.capture())));
}
fs.writeSync(replay, '\n]}\n');
fs.closeSync(replay);
fs.closeSync(channels);
assert.equal(frameCount, 3001);
assert.ok(Math.abs(fall.climber.pos.x - (length - travel)) < 1e-14);
const run = {
  name, node: process.version, hashes: E.hashes, configuration: settings, resolvedInput: input,
  initialRopeBodies, initialSprings, restLength_m: rope.restLength, dt_s: dt,
  captureHz: settings['frame-rate'], forceAverage_s: runner.statistics.forceWindow, frameCount,
  tabletop: {floor_y_m: 0, tableFriction: 0,
    ...(randomOffsets ? {initialJitter: {seed, maxOffset_m: offsetLimit, distribution: 'uniform per interior joint'}}
      : {initialBow_m: offsetLimit}), initialSpan_m: length,
    travel_m: travel, driveTime_s: driveTime, duration_s: duration,
    jawMotion: 'x = initialSpan - travel * (1 - cos(pi * min(t / driveTime, 1))) / 2',
    imageTimes_s: [0, driveTime / 3, driveTime / 2, 2 * driveTime / 3, driveTime]},
};
fs.writeFileSync(path.join(directory, 'run.json'), JSON.stringify(run, null, 2) + '\n');
