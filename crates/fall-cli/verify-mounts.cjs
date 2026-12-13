// Use the browser engine in Node. The digest covers every vertex, body,
// energy and force in the historical replay except the new bolt channels.
const E = require('../../baselines/js-sls/engine.cjs');
const assert = require('node:assert/strict');
const {createHash} = require('node:crypto');
const settings = E.configuration({'draw-slings': true, 'draw-number': 2, 'simulation-duration': 0.06});
const input = E.seededSetup(() => E.resolveFallInput(settings));
const {view, runner} = E.scene(settings, input);
runner.start();
while (!runner.completed) runner.step();
const hash = createHash('sha256');
for (const frame of runner.frames) {
  const displayed = view.displayFrame(frame);
  for (const body of displayed.bodies) {
    if (body.name === 'bolt') {
      delete body.forces;
      delete body.runningMaxima;
    }
  }
  hash.update(JSON.stringify(displayed));
}
assert.equal(hash.digest('hex'), '9e9a2651541d74b7dc58bf7fa5a13e9423abeb97ff555a3b607305a0735367ba');
const bolts = view.displayFrame(runner.frames.at(-1)).bodies.filter(b => b.name === 'bolt');
assert.equal(bolts.length, 2);
assert.ok(bolts.every(b => b.runningMaxima.force > 0));
assert.notEqual(bolts[0].runningMaxima.force, bolts[1].runningMaxima.force);

// Separate the applied force and the radial impulse in a single controlled
// step. The 40 g eye moves away at 2 m/s, giving the fixed bolt 0.08 N s.
const fresh = E.scene(settings, input);
const sling = fresh.world.capturedBodies.find(b => b.name === 'sling');
const bolt = sling.bodies[0], eye = sling.bodies.at(-1);
eye.pos = bolt.pos.plus(new E.V(0, -sling.restLength - sling.maxExtension, 0));
eye.velocity = new E.V(0, -2, 0);
bolt.applyForce(new E.V(0, -3, 0));
sling.timeStep(0.001);
const measured = fresh.runner.statistics.sample(bolt.id);
assert.equal(bolt.mass, 0);
assert.ok(Math.abs(measured.boltLoad - 83) < 1e-10);
assert.ok(Math.abs(measured.average - 0.083 / 0.05) < 1e-10);
assert.equal(eye.velocity.norm(), 0);
console.log('PASS: historical two-draw motion, distinct bolt loads, fixed-support impulse and startup average.');

// Give the harness a known upward speed. With the ground removed it can
// move freely relative to a low bolt. A long tether must leave each joint
// of the trajectory identical to a run with no tether at all.
function lift(length) {
  const [x,y,z] = input.belayerPosition;
  const options = {...input, groundLevel:null};
  if (length) options.belayerSling = {boltPosition:[x,y-0.2,z],length};
  const trial = E.scene(settings,options);
  trial.fall.anchor.velocity = new E.V(0,1,0);
  trial.runner.start();
  while (!trial.runner.completed) trial.runner.step();
  return trial.runner.frames.map(f=>trial.view.displayFrame(f));
}
const bare = lift(), loose = lift(0.4), short = lift(0.223);
const find = (frame,id) => frame.bodies.find(b=>b.id===id);
for (const [i,f] of loose.entries()) {
  assert.deepEqual(f.bodies.slice(0,-2),bare[i].bodies);
  assert.equal(find(f,'bolt:belayer').forces.current,0);
  const line = find(f,'sling:belayer').visibleState.segmentPositions;
  const total = line.slice(1).reduce((sum,p,j)=>sum+Math.hypot(...p.map((x,k)=>x-line[j][k])),0);
  assert.ok(Math.abs(total-0.4)<2e-8);
}
const heights = short.map(f=>f.bodies.find(b=>b.name==='belayer').visibleState.position[1]);
assert.ok(Math.max(...heights)>0.022 && Math.max(...heights)<=0.023+1e-12);
assert.ok(find(short.at(-1),'bolt:belayer').runningMaxima.force>0);
console.log('PASS: unchanged loose trajectory, sag length and unilateral harness catch.');

// Check the stateless reconstruction independently of a time step. Include
// nearly taut lines, vertical or coincident pins and unusually long loops
// that cannot be placed as a circular arc at a wall/floor intersection.
function checkTetherShapes() {
  const {fall} = E.scene(settings,{...input,belayerSling:{boltPosition:input.belayerPosition,length:1}});
  const tether = fall.belayerTether;
  let count = 0, minGap = 0, maxError = 0;
  for (const degrees of [-30,-20,0,3,10,40,70]) {
    const angle = degrees*Math.PI/180;
    const normal = new E.V(Math.cos(angle),-Math.sin(angle),0);
    for (const floor of [null,0,-0.5]) {
      const planes = [{normal,shift:0}];
      if (floor!==null) planes.push({normal:new E.V(0,1,0),shift:floor});
      for (const y of [0,0.001,0.1,0.4,1,4,8]) {
        for (const x of [0,0.009,0.15,0.45,0.5,1.3,3]) {
          for (const z of [-2,-0.01,0,0.01,2]) {
            const a = tether.bolt.pos = new E.V(y*Math.tan(angle),y,z);
            const b = tether.harness.pos = new E.V(x,0,0);
            const d = b.minus(a).norm();
            for (const length of [d,d+1e-10,d+0.01,d+0.32,d+0.8,d+5,50]) {
              if (length<0.01 || length>50) continue;
              tether.length = length;
              const points = tether.sample(planes).segmentPositions.map(p=>new E.V(p));
              let contour = 0;
              for (const [i,p] of points.entries()) {
                for (const plane of planes) minGap = Math.min(minGap,plane.normal.dot(p)-plane.shift);
                if (i) contour += p.minus(points[i-1]).norm();
              }
              maxError = Math.max(maxError,Math.abs(contour-length));
              count++;
            }
          }
        }
      }
    }
  }
  assert.ok(minGap>=-1e-10 && maxError<1e-9);
  console.log('PASS:',count,'tether shapes, minimum gap',minGap,'m, maximum length error',maxError,'m.');
}
checkTetherShapes();

// Hold the same slung route for a fixed physical time. Stop during preparation
// must still deliver one fully prepared, unpolluted release frame.
function settle(fps,interrupt) {
  E.PHYSICS_GLOBALS.idCounter = 0;
  const sim = new E.JavaScriptFallSimulation({...input,settleSeconds:0.25},
    {stepSize:runner.stepSize,duration:0.1,frameRate:fps});
  const preview = new E.FallSimulationView(settings,sim);
  sim.fall.physicsWorld.ensureBarrierConstraints();
  const before = sim.fall.route.map(b=>b.pos.arr);
  const original = sim.fall.rope.bodies.map(b=>b.pos.arr);
  let slices = 0;
  while (!sim.prepareRelease(()=>sim.preparedSteps%5000===0)) {
    slices++;
    assert.deepEqual(sim.fall.route.map(b=>b.pos.arr),before);
    assert.equal(sim.runner.frames.length,0);
    if (interrupt) sim.stop();
  }
  assert.equal(slices,4);
  sim.start();
  assert.deepEqual(sim.fall.route.map(b=>b.pos.arr),before);
  assert.notDeepEqual(sim.fall.rope.bodies.map(b=>b.pos.arr),original);
  assert.equal(sim.runner.time,0);
  const frame = preview.displayFrame(sim.runner.frames[0]);
  for (const b of frame.bodies.filter(b=>b.type==='point mass' && b.forces)) {
    assert.equal(b.forces.average,0);
    assert.equal(b.runningMaxima.force,0);
  }
  if (interrupt) {
    const stopped = sim.advanceBatch(()=>false,()=>{});
    assert.equal(stopped.frames.length,1);
    assert.equal(stopped.time,0);
  } else {
    sim.runner.step();
    assert.ok(sim.fall.climber.velocity.norm()>0);
  }
  return frame;
}
assert.deepEqual(settle(40,true),settle(200,false));
console.log('PASS: stationary hands and draws, zero release peaks, Stop at zero and FPS-independent state.');
