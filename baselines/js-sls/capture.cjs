// Usage through capture.py. Write ordinary JSON and CSV incrementally so a full
// frame history never has to fit in memory while integrating or packaging it.
const fs = require('node:fs');
const path = require('node:path');
const E = require('./engine.cjs');
const [name, directory] = process.argv.slice(2);
const uiaa = name === 'uiaa-fall' || name === 'uiaa-hanging';
const staggered = name.startsWith('staggered');
const free = name === 'free-ends';
const overrides = uiaa ? {...E.UIAA_NORM_FALL_SETUP} : {};
if (name === 'uiaa-hanging') overrides['simulation-duration'] = 12;
if (staggered) {
  Object.assign(overrides, {'draw-number': 5, 'draw-slings': true, 'climber-height': 8,
    'last-draw-height': 7, 'simulation-duration': 3,
    'friction-coefficient': name === 'staggered-frictionless' ? 0 : 0.125});
  [0.35, -0.5, 0.55, -0.45, 0.25].forEach((z, i) => { overrides[`draw-${i}-sideways`] = z; });
}
if (free) {
  // (Height above the ground, sideways offset), in metres, from belayer to free end.
  // Draws 2 and 3 protect the traverse. The long strand hangs down to the belayer,
  // who starts at rest on the floor. The short strand has only a bare rope tip.
  const bolts = [[6.5, 0], [8, 0.45], [8.25, 2.05], [10, 2.3]];
  Object.assign(overrides, {'draw-number': bolts.length, 'draw-slings': true, 'wall-angle': 25,
    'ground-present': true, 'ground-level': 0, 'slack': 0, 'rope-segments': 56,
    'simulation-duration': 12, 'last-draw-height': bolts.at(-1)[0], 'climber-height': 9.45,
    'climber-sideways': 2.33, 'climber-wall-distance': 0.26, 'belayer-wall-distance': 3,
    'fixed-anchor': false, 'belayer-weight': 70, 'climber-weight': 0.002, 'friction-coefficient': 0.125});
  for (const [i, [height, sideways]] of bolts.entries()) {
    overrides[`draw-${i}-height`] = height;
    overrides[`draw-${i}-sideways`] = sideways;
  }
}

const settings = E.configuration(overrides);
const input = E.seededSetup(() => E.resolveFallInput(settings));
const distance = (a, b) => Math.hypot(...a.map((v, i) => v - b[i]));
if (name === 'uiaa-hanging') {
  // Rotate just the released strand into its hanging orientation about the orifice.
  // Its relaxed length, the fixed side and the complete material law stay the same.
  const [x, y, z] = input.boltPositions[0];
  input.climberPosition = [x, y - distance(input.climberPosition, [x, y, z]), z];
  settings['climber-height'] = input.climberPosition[1];
  settings['climber-sideways'] = z;
}
const {view, fall, world, runner, dt} = E.scene(settings, input);
const rope = fall.rope;
if (free) {
  // A zero-mass JS body is fixed. Assign 2 g from the adjacent joint to the
  // bare tip. The belayer already has a body mass separate from the rope.
  rope.bodies.at(-2).mass -= fall.climber.mass;
}
const draws = world.capturedBodies.filter(b => b.name === 'quickdraw');
const files = Object.fromEntries(['replay.json', 'channels.csv'].map(f => [f, fs.openSync(path.join(directory, f), 'w')]));
const write = (file, s) => fs.writeSync(files[file], s);
write('replay.json', '{"configuration":' + JSON.stringify(settings) + ',"result":[\n');
const columns = ['time_s', 'climber_y_m', 'belayer_y_m', 'rope_length_m', 'climber_span_N',
  'belayer_span_N', 'climber_rope_force_N'];
for (let i = 0; i < draws.length; i++) {
  for (const field of ['material_m', 'incoming_N', 'outgoing_N', 'rope_Fx_N', 'rope_Fy_N', 'rope_Fz_N'])
    columns.push(`draw${i + 1}_${field}`);
}
write('channels.csv', columns.join(',') + '\n');
const samples = [];
const events = [];
const peaks = {};
function maximum(key, value, step) {
  if (!peaks[key] || value > peaks[key].value) peaks[key] = {value, time_s: step * dt};
}
const attached = new Set(draws);
// The floor constrains vertical motion after every world step. Track the full
// height range to check whether the belayer contributes gravitational work.
const ground = free ? {floor_m: input.groundLevel, belayerMinHeight_m: fall.anchor.pos.y,
  belayerMaxHeight_m: fall.anchor.pos.y, freeTipFirstContact_s: null} : null;
const stride = Math.round(0.001 / dt);
const steps = Math.round(settings['simulation-duration'] / dt);
if (Math.abs(stride * dt - .001) > 1e-14) throw Error('Capture cadence is not an integer number of steps');
const initialBodies = rope.bodies.map(b => ({position: b.pos.arr, velocity: b.velocity.arr, mass_kg: b.mass}));
let firstBottom = null, firstRebound = null;
let lastVy = 0, frameCount = 0;
world.timeStep(0);
for (let step = 0; step <= steps; step++) {
  if (step) world.timeStep(dt);
  runner.stepsDone = step;
  const time = step * dt;
  if (ground) {
    ground.belayerMinHeight_m = Math.min(ground.belayerMinHeight_m, fall.anchor.pos.y);
    ground.belayerMaxHeight_m = Math.max(ground.belayerMaxHeight_m, fall.anchor.pos.y);
    if (ground.freeTipFirstContact_s === null && fall.climber.pos.y <= ground.floor_m)
      ground.freeTipFirstContact_s = time;
  }
  const capture = step % stride === 0;
  const segments = rope.ropeSegments;
  const climberT = segments.at(-1).spanTensions.at(-1);
  const belayerT = segments[0].spanTensions[0];
  // On the falling mass the world assembles gravity plus rope forces. Subtract
  // gravity vectorially to retain the contribution of the rope's velocity damping.
  const force = fall.climber.appliedForces;
  const climberForce = Math.hypot(force.x, force.y + fall.climber.mass * E.GRAVITY_OF_EARTH, force.z);
  if (!Number.isFinite(climberForce + rope.currentLength)) throw Error(`Invalid state at ${time} s`);
  maximum('climberRopeForce_N', climberForce, step);
  maximum('climberSpan_N', climberT, step);
  maximum('belayerSpan_N', belayerT, step);
  maximum('elongation_m', rope.currentLength - rope.restLength, step);
  const vy = fall.climber.velocity.y;
  if (lastVy < 0 && vy >= 0 && !firstBottom)
    firstBottom = {time_s: time, height_m: fall.climber.pos.y};
  if (firstBottom && lastVy > 0 && vy <= 0 && !firstRebound)
    firstRebound = {time_s: time, height_m: fall.climber.pos.y};
  lastVy = vy;

  // Topology changes occur at physics cadence. Count memberships even between
  // frames, and locate each lost draw on the very step where it disappears.
  let clipCount = 0;
  for (const segment of segments) clipCount += segment.deflectionPoints.length;
  if (clipCount !== attached.size) {
    const now = new Set(segments.flatMap(s => s.deflectionPoints));
    for (const draw of attached) if (!now.has(draw)) {
      events.push({time_s: time, exitedDraw: draws.indexOf(draw) + 1, shortTip_m: fall.climber.pos.arr});
      attached.delete(draw);
    }
    if (now.size !== attached.size) throw Error('Unexpected change in clip membership');
  }
  if (!capture) continue;
  const frame = view.displayFrame(runner.capture());
  write('replay.json', (frameCount++ ? ',\n' : '') + JSON.stringify(frame));
  const row = [time, fall.climber.pos.y, fall.anchor.pos.y, rope.currentLength, climberT, belayerT, climberForce];
  const atDraw = new Map();
  let passed = 0;
  for (const segment of segments) {
    for (const [i, spring] of segment.springStates.entries()) {
      passed += spring.restLength;
      if (i >= segment.deflectionPoints.length) continue;
      const next = segment.springStates[i + 1];
      const resultant = spring.diff.normalize().times(-spring.tension).plus(next.diff.normalize().times(next.tension));
      atDraw.set(segment.deflectionPoints[i], [passed, spring.tension, next.tension, ...resultant.arr]);
    }
  }
  for (const draw of draws) row.push(...(atDraw.get(draw) ?? ['', '', '', '', '', '']));
  if (row.some(x => typeof x === 'number' && !Number.isFinite(x))) throw Error('Invalid diagnostic');
  write('channels.csv', row.join(',') + '\n');
  samples.push({force: climberForce, height: fall.climber.pos.y});
}
write('replay.json', '\n]}\n');
for (const fd of Object.values(files)) fs.closeSync(fd);
const summary = {name, node: process.version, hashes: E.hashes, configuration: settings,
  resolvedInput: input, initialRopeBodies: initialBodies, dt_s: dt, captureHz: 1000, forceAverage_s: .05,
  restLength_m: rope.restLength, frameCount, firstBottom, firstRebound, peaks, events,
  remainingDraws: [...attached].map(draw => draws.indexOf(draw) + 1)};
if (free) {
  summary.ground = ground;
  if (attached.size || ground.freeTipFirstContact_s === null ||
      ground.belayerMaxHeight_m !== ground.floor_m || ground.belayerMinHeight_m !== ground.floor_m)
    throw Error(`Incomplete grounded-belayer run: ${JSON.stringify({events, ground, remaining: summary.remainingDraws})}`);
}
if (uiaa) {
  const draw = input.boltPositions[0];
  summary.fixedSide_m = distance(input.belayerPosition, draw);
  summary.drawHeight_m = draw[1];
  summary.finalHeight_m = samples.at(-1).height;
  const lastSecond = samples.slice(-1001).map(s => s.height);
  summary.finalSecondHeightRange_m = Math.max(...lastSecond) - Math.min(...lastSecond);
}
if (name === 'uiaa-fall') {
  // Reproduce the measurement report's centred Gaussian (sigma 3 ms).
  // Include the complete first catch, through the first rebound apex.
  const kernel = Array.from({length: 25}, (_, j) => Math.exp(-0.5 * ((j - 12) / 3) ** 2));
  const norm = kernel.reduce((a, b) => a + b);
  const end = Math.floor(firstRebound.time_s * 1000);
  let peak = 0, peakIndex = 0;
  for (let i = 12; i <= end; i++) {
    const value = kernel.reduce((s, w, j) => s + w * samples[i + j - 12].force, 0) / norm;
    if (value > peak) { peak = value; peakIndex = i; }
  }
  summary.filteredFirstPeak = {force_N: peak, time_s: peakIndex / 1000};
}
fs.writeFileSync(path.join(directory, 'run.json'), JSON.stringify(summary, null, 2) + '\n');
console.log(name, frameCount, 'frames;', 'peak', peaks.climberRopeForce_N, 'events', events);
