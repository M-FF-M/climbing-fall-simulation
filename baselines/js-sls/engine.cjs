// Load the same classic scripts, in browser order, without a DOM or a second
// implementation of the physics. File hashes identify the exact inputs to a run.
const fs = require('node:fs');
const path = require('node:path');
const crypto = require('node:crypto');
const root = path.resolve(__dirname, '../..');
const html = fs.readFileSync(path.join(root, 'index.html'), 'utf8');
const scripts = [...html.matchAll(/<script src="([^"]+)"/g)].map(match => match[1])
  .filter(file => file.startsWith('resources/physics-engine/') ||
    ['resources/simulation-runner.js', 'resources/javascript-fall-simulation.js', 'resources/colors.js', 'resources/globals.js',
     'resources/user-interface/setup-mask.js', 'resources/resolved-scenario.js', 'resources/user-interface/simulation-view.js',
     'resources/legacy-replay.js', 'resources/user-interface/storage-manager.js'].includes(file));
const hashes = {};
const sources = scripts.map(file => {
  const bytes = fs.readFileSync(path.join(root, file));
  // Ignore checkout line endings when identifying equivalent source code.
  const source = bytes.toString('utf8').replace(/\r\n/g, '\n');
  hashes[file] = crypto.createHash('sha256').update(source).digest('hex');
  return source;
});
const engine = Function('module', sources.join('\n') + `
return {ClimbingFallWorld, JavaScriptFallSimulation, FallSimulationView, SimulationStatistics, SimulationRunner,
  Body, V, PHYSICS_GLOBALS, GLOBALS, GRAVITY_OF_EARTH, linearSpringWithViscoelasticDamping,
  quickdrawDefaults, resolveFallInput, FallSetupPreview, resolvedSlsScenario: resolvedRopeScenario,
  UIAA_NORM_FALL_SETUP, restoreResultColors};`)({});

// Freeze the setup form defaults and fill draw positions using its own helper.
function configuration(overrides = {}) {
  const settings = {...engine.GLOBALS};
  for (const [tag, type, id] of html.matchAll(/<input type="(number|checkbox)" id="([^"]+)"[^>]*>/g)) {
    settings[id] = type === 'checkbox' ? /\bchecked\b/.test(tag) : Number(tag.match(/ value="([^"]+)"/)[1]);
  }
  // Historical scenarios start before the rope has had time to settle.
  delete settings['settle-rope'];
  Object.assign(settings, {'rope-model': 'sls', 'frame-rate': 1000}, overrides);
  for (let i = 0; i < settings['draw-number']; i++) {
    const draw = engine.quickdrawDefaults(i, settings, overrides);
    for (const [field, value] of Object.entries({height: draw.height, sideways: draw.sideways, 'wall-distance': draw.wallDistance}))
      settings[`draw-${i}-${field}`] = value;
  }
  return settings;
}

// Jitter affects setup only. The recorder also saves the resolved coordinates.
function seededSetup(fn, seed = 61793) {
  const original = Math.random;
  let state = seed;
  Math.random = () => {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return state / 4294967296;
  };
  try { return fn(); } finally { Math.random = original; }
}

function scene(settings, input) {
  // Give the captured bodies reproducible IDs and share the resolved world
  // with the view that formats its samples for playback.
  engine.PHYSICS_GLOBALS.idCounter = 0;
  const dt = settings['physics-step-size'] / 1000;
  const simulation = new engine.JavaScriptFallSimulation(input, {
    stepSize: dt, duration: settings['simulation-duration'], frameRate: 1000
  });
  const view = new engine.FallSimulationView(settings, simulation);
  return {view, fall: simulation.fall, world: simulation.fall.physicsWorld, runner: simulation.runner, dt};
}

module.exports = {...engine, configuration, seededSetup, scene, root, hashes};
