// A force-controlled tensile machine exercises the JS SLS material directly.
// One uniform 1.5 m specimen is sufficient because the prescribed axial force
// is uniform. There are no moving drop masses or rope self-weight in this rig.
const fs = require('node:fs');
const path = require('node:path');
const E = require('./engine.cjs');
const [name, directory] = process.argv.slice(2);
const restLength = 1.5;
const dt = 0.001;
const fixed = new E.Body(0, 0, 0, 0, 'belayer');
const jaw = new E.Body(0, -restLength, 0, 0, 'climber');
const settings = E.configuration({'wall-angle': 0, 'fixed-anchor': true, 'ground-present': false,
  'climber-height': -restLength, 'climber-sideways': 0, 'climber-weight': 0,
  'climber-wall-distance': 1, 'belayer-wall-distance': 1, 'draw-number': 0, 'rope-segments': 1,
  'physics-step-size': dt * 1000, 'slack': 0, 'simulation-duration': 940});
const spring = E.linearSpringWithViscoelasticDamping(fixed, jaw, restLength, settings['elasticity-constant'] / 1000);
const k1 = 1 / (restLength * spring.elasticityConstant);
const k2 = 1 / (restLength * spring.elasticityConstant2);
// Linear ramps give a reproducible interpretation of loading without shock.
const schedule = [[0, 0], [10, 80], [190, 80], [200, 0], [800, 0],
  [810, 5], [870, 5], [880, 80], [940, 80]];
const steps = 940000;
let interval = 1;
let length5, length80;
const fd = fs.openSync(path.join(directory, 'channels.csv'), 'w');
let buffer = 'time_ms,applied_kg,jaw_distance_m,tension_N,viscous_extension_m,elastic_energy_J\n';
for (let ms = 0; ms <= steps; ms++) {
  const t = ms / 1000;
  while (t > schedule[interval][0]) interval++;
  const [start, kg0] = schedule[interval - 1], [end, kg1] = schedule[interval];
  const kg = kg0 + (kg1 - kg0) * (t - start) / (end - start);
  if (ms > 0) spring.timeStep(dt);
  // Invert the instantaneous spring equation for jaw position at this load.
  // The actual JS spring advances viscous history and evaluates force and energy.
  const extension = (kg * E.GRAVITY_OF_EARTH + k2 * spring.viscExt) / (k1 + k2);
  jaw.pos = new E.V(0, -(restLength + extension), 0);
  spring.updateTension();
  if (!(Math.abs(spring.tension - kg * E.GRAVITY_OF_EARTH) < 1e-8))
    throw Error('Tension disagrees with prescribed load');
  if (ms === 870000) length5 = spring.currentLength;
  if (ms === 940000) length80 = spring.currentLength;
  buffer += [ms, kg, spring.currentLength, spring.tension, spring.viscExt, spring.elasticEnergy].join(',') + '\n';
  if (ms % 4096 === 0 || ms === steps) { fs.writeSync(fd, buffer); buffer = ''; }
}
fs.closeSync(fd);
// A material interval spanning one metre at 5 kg occupies this fraction of the
// uniform specimen under every load. Read the same two marks at the second load.
const gaugeFraction = 1 / length5;
const summary = {name, node: process.version, hashes: E.hashes, configuration: settings,
  dt_s: dt, captureHz: 1000, frameCount: steps + 1, restLength_m: restLength,
  gravity_m_s2: E.GRAVITY_OF_EARTH, schedule_time_s_load_kg: schedule,
  jaw5_m: length5, jaw80_m: length80, gaugeFraction, gauge5_m: 1,
  gauge80_m: length80 * gaugeFraction, staticElongation_percent: 100 * (length80 / length5 - 1),
  replayWindow_s: [868, 882]};
fs.writeFileSync(path.join(directory, 'run.json'), JSON.stringify(summary, null, 2) + '\n');
