// Reconstruct the frozen JS setup to recover the spring lengths on either
// side of a draw. The archive records the material nodes and their masses,
// while the replay also records the guide vertices.
const fs = require('node:fs');
const crypto = require('node:crypto');
const assert = require('node:assert/strict');
const {ClimbingFallWorld, resolvedSlsScenario, hashes} = require('../baselines/js-sls/engine.cjs');

const bytes = fs.readFileSync(0);
const run = JSON.parse(bytes);
assert.ok(['default-fall', 'uiaa-fall', 'uiaa-hanging', 'staggered', 'staggered-frictionless', 'free-ends'].includes(run.name));
// These two files have acquired optional equipment and observers since
// the reference captures. Identify the archived producer independently.
// The checks below still compare every reconstructed joint and mass.
const archiveSources = {
  'resources/physics-engine/physics.js': 'dcd4242fe8c75ea49af8644a9ac7ae6619ebaf8ea80a921d5d3e2ece07652e77',
  'resources/physics-engine/physics-world.js': '4de18dcef2a15a3629301fb6a1b0c3d7e12c1e193671e4e5ef2087641253d7da'
};
for (const [file, hash] of Object.entries(run.hashes)) {
  if (file.startsWith('resources/physics-engine/')) assert.equal(archiveSources[file] ?? hashes[file], hash, file);
}
const free = run.name === 'free-ends';
const refined = process.argv.includes('--double-mesh');
assert.ok(!refined || free || run.name === 'staggered-frictionless');
const input = {...run.resolvedInput};
if (refined) input.ropeSegments *= 2;
const fall = new ClimbingFallWorld(input);
const rope = fall.rope;
assert.equal(rope.ropeModel, 'sls');
assert.equal(rope.restLength, run.restLength_m);
// The recorder takes 2 g from the last interior joint to give the bare rope
// tip its own inertia. It is included in the rope's total mass exactly once.
if (free) rope.bodies.at(-2).mass -= fall.climber.mass;
if (!refined) assert.deepEqual(rope.bodies.map(b => ({
  position: b.pos.arr, velocity: b.velocity.arr, mass_kg: b.mass
})), run.initialRopeBodies);

// The recorder projects the bolted hardware at its first accepted frame.
if (input.drawSlings) fall.physicsWorld.timeStep(0);
const runSettings = {step_s: run.dt_s, duration_s: run.configuration['simulation-duration'],
  capture_interval_s: 1 / run.captureHz, force_average_s: run.forceAverage_s};
const source = {archive: `baselines/js-sls/${run.name}.zip`, member: `${run.name}-run.json`,
  member_sha256: crypto.createHash('sha256').update(bytes).digest('hex')};
const scene = resolvedSlsScenario(fall, input, runSettings, {id: run.name, source, bareTip: free});

// Check the archive's initially equilibrated springs against the exported
// material defaults. The browser and the archive now use one mesh mapping.
const law = scene.rope.material;
for (const segment of rope.ropeSegments) {
  assert.ok(segment.deflectionPointSlidingSpeeds.every(speed => speed === 0));
  for (const spring of segment.springStates) {
    assert.equal(spring.viscExt, spring.currentLength - spring.restLength);
    assert.equal(spring.elasticityConstant, rope.elasticityConstant / law.equilibrium_fraction);
    assert.equal(spring.elasticityConstant2, rope.elasticityConstant / (1 - law.equilibrium_fraction));
    assert.equal(spring.viscosity, law.relaxation_s * (1 - law.equilibrium_fraction) / rope.elasticityConstant);
  }
}
// Keep short numeric vectors on one line so positions and mass shares can
// be reviewed together. Every number retains its JSON round-trip precision.
console.log(JSON.stringify(scene, null, 2).replace(/\[\s*([-0-9.eE+,\s]+?)\s*\]/g,
  (_, values) => '[' + values.trim().split(/,\s*/).join(', ') + ']'));
