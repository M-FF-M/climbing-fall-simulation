// Extract default-fall.zip and free-ends.zip, then pass their *-run.json paths.
// The archives save one replay frame per line. Read them in step order so the
// comparison can report the first differing coordinate without loading both runs into memory.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const readline = require('node:readline');
const E = require('./engine.cjs');

async function checkArchive(runPath) {
  const run = JSON.parse(fs.readFileSync(runPath, 'utf8'));
  assert.ok(['default-fall', 'free-ends'].includes(run.name), 'Expected a default-fall or free-ends capture');
  const {view, fall, world, runner, dt} = E.scene(run.configuration, run.resolvedInput);
  const rope = fall.rope;
  if (run.name === 'free-ends') {
    // The recorder assigned 2 g of the adjacent joint to the bare tip.
    rope.bodies.at(-2).mass = run.initialRopeBodies.at(-2).mass_kg;
  }
  assert.deepEqual(rope.bodies.map(b => ({position: b.pos.arr, velocity: b.velocity.arr, mass_kg: b.mass})),
    run.initialRopeBodies, 'Initial rope state');
  assert.equal(dt, run.dt_s);
  assert.equal(runner.statistics.forceWindow, run.forceAverage_s);
  assert.equal(runner.captureInterval, 1 / run.captureHz);
  const stride = Math.round(1 / (dt * run.captureHz));
  assert.equal(stride * dt, 1 / run.captureHz);

  const draws = world.capturedBodies.filter(b => b.name === 'quickdraw');
  let threaded = draws;
  const exits = [];
  let tipContact = null;
  let peak = {value: -Infinity, time_s: 0};
  function observeStep() {
    const time = runner.time;
    const force = fall.climber.appliedForces;
    const magnitude = Math.hypot(force.x, force.y + fall.climber.mass * E.GRAVITY_OF_EARTH, force.z);
    if (magnitude > peak.value) peak = {value: magnitude, time_s: time};
    if (run.ground) {
      assert.equal(fall.anchor.pos.y, run.ground.floor_m, 'Belayer left floor');
      if (tipContact === null && fall.climber.pos.y <= run.ground.floor_m) tipContact = time;
      const remaining = rope.ropeSegments.reduce((n, segment) => n + segment.deflectionPoints.length, 0);
      if (remaining !== threaded.length) {
        const now = rope.ropeSegments.flatMap(segment => segment.deflectionPoints);
        for (const draw of threaded) {
          if (!now.includes(draw)) exits.push({exitedDraw: draws.indexOf(draw) + 1, time_s: time});
        }
        threaded = now;
      }
    }
    // Yield to the checker every 1 ms, exactly as the reference recorder sampled.
    return runner.stepsDone % stride === 0;
  }

  const simulation = view.simulation;
  simulation.start();
  observeStep();
  let frames = 0;
  const stream = fs.createReadStream(runPath.replace(/-run\.json$/, '-replay.json'), {encoding: 'utf8'});
  const lines = readline.createInterface({input: stream, crlfDelay: Infinity});
  for await (const line of lines) {
    if (!line.startsWith('{"time":')) continue;
    const frame = JSON.parse(line.endsWith(',') ? line.slice(0, -1) : line);
    if (frames > 0) simulation.advanceBatch(observeStep, () => {});
    assert.equal(runner.time, frame.time, 'Archived sample time');
    for (const body of [fall.climber, fall.anchor]) {
      const saved = frame.bodies.find(b => b.name === body.name);
      assert.deepEqual(body.pos.arr, saved.visibleState.position, `${run.name}: ${body.name} at ${frame.time} s`);
    }
    frames++;
  }
  assert.equal(frames, run.frameCount);
  assert.ok(runner.completed, 'Archive ended before the final step');
  assert.deepEqual(peak, run.peaks.climberRopeForce_N, 'Peak rope force and time');
  if (run.ground) {
    assert.deepEqual(exits, run.events.map(({exitedDraw, time_s}) => ({exitedDraw, time_s})), 'Draw exits');
    assert.deepEqual(threaded.map(draw => draws.indexOf(draw) + 1), run.remainingDraws);
    assert.equal(tipContact, run.ground.freeTipFirstContact_s);
  }
  console.log(`${run.name}: ${frames} matching endpoint samples, peak ${peak.value.toFixed(3)} N at ${peak.time_s.toFixed(5)} s`);
  if (run.ground) {
    const times = exits.map(e => `draw ${e.exitedDraw} at ${e.time_s.toFixed(5)} s`);
    console.log(`${times.join(', ')}; tip contact at ${tipContact.toFixed(5)} s`);
  }
}

async function main(paths) {
  if (!paths.length) throw Error('Pass the extracted *-run.json path for each case to check.');
  for (const path of paths) await checkArchive(path);
}

main(process.argv.slice(2)).catch(error => { console.error(error); process.exitCode = 1; });
