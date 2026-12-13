// The JS archives contain rope loads on the eyes and omit bolt reactions.
// Observe the original sling step to recover the impulse delivered to each
// fixed bolt, including the radial stop when a sling reaches its length limit.
const fs = require('node:fs');
const assert = require('node:assert/strict');
const E = require('../baselines/js-sls/engine.cjs');
const run = JSON.parse(fs.readFileSync(0, 'utf8'));
for (const [file, hash] of Object.entries(run.hashes)) {
  if (file.startsWith('resources/physics-engine/')) assert.equal(E.hashes[file], hash, file);
}
const {world, fall, dt} = E.scene(run.configuration, run.resolvedInput);
const slings = world.capturedBodies.filter(b => b.name === 'sling');
assert.equal(slings.length, 5);
const bins = slings.map(() => [0, 0, 0]);
const eyes = new Map(slings.map(s => [s.id, s.bodies.at(-1)]));
const beforeLimit = new Map();
world.stepObserver = {
  // Rope.timeStep observes the endpoint after the ordinary spring kick.
  // StaticSling.timeStep then removes any excess separating radial speed.
  ropeStep(id) {
    const eye = eyes.get(id);
    if (eye) beforeLimit.set(id, eye.velocity);
  }
};
slings.forEach((sling, i) => {
  const bolt = sling.bodies[0], eye = eyes.get(sling.id);
  assert.equal(bolt.mass, 0);
  const advance = sling.timeStep;
  sling.timeStep = function(h, ...args) {
    const smooth = bolt.appliedForces;
    advance.call(this, h, ...args);
    // The bolt receives the opposite of the eye's constraint impulse.
    // Position projection has no separately defined mechanical impulse.
    const impulse = smooth.times(h).plus(beforeLimit.get(sling.id).minus(eye.velocity).times(eye.mass));
    for (let k = 0; k < 3; k++) bins[i][k] += impulse.arr[k];
  };
});

const stride = Math.round(1 / (dt * run.captureHz));
const steps = (run.frameCount - 1) * stride;
console.log(['time_s', 'climber_y_m', 'belayer_y_m', 'climber_span_N',
             ...slings.map((_, i) => `draw${i + 1}_bolt_mean_N`)].join(','));
world.timeStep(0);
for (let step = 0; step <= steps; step++) {
  if (step) world.timeStep(dt);
  if (step % stride) continue;
  const strand = fall.rope.ropeSegments.at(-1).spanTensions.at(-1);
  console.log([step * dt, fall.climber.pos.y, fall.anchor.pos.y, strand,
               ...bins.map(bin => Math.hypot(...bin) / (dt * stride))].join(','));
  for (const bin of bins) bin.fill(0);
}
