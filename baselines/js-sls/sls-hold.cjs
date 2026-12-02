// Regenerate the Rust integration test's fixed-extension reference with the JS material.
const fs = require('node:fs');
const path = require('node:path');
const E = require('./engine.cjs');

const fixed = new E.Body(0, 0, 0, 0, 'anchor');
const jaw = new E.Body(2, 0, 0, 0, 'jaw');
const spring = E.linearSpringWithViscoelasticDamping(fixed, jaw, 2, 0.079e-3, 0.6, 0.1);
// At rest the dashpot strain is zero. Impose 10% strain instantaneously,
// measure the initial force, then let the JS dashpot evolve at fixed length.
jaw.pos = new E.V(2.2, 0, 0);
const dt = 0.00001;
const rows = ['time_s,force_n,energy_j'];
for (let step = 0; step <= 50000; step++) {
  if (step > 0) spring.timeStep(dt);
  spring.updateTension();
  if (step % 1000 === 0)
    rows.push([step * dt, spring.tension, spring.elasticEnergy].join(','));
}
const destination = path.join(E.root, 'crates/fall-core/tests/data/js-sls-hold.csv');
fs.writeFileSync(destination, rows.join('\n') + '\n');
