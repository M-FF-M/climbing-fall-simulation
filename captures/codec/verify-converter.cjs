// Exercise the command as a user would. Additional arguments can be extracted
// baseline replays. Only files in a fresh temporary directory are written.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const {createHash} = require('node:crypto');
const {spawnSync} = require('node:child_process');
const {openCapture} = require('./capture.cjs');
const {restoreResultColors} = require('../../baselines/js-sls/engine.cjs');

const cli = path.resolve(__dirname, '../convert.cjs');
const stopped = path.resolve(__dirname, '../legacy-fixtures/stopped-mixed-bodies.json');
const scratch = fs.mkdtempSync(path.join(os.tmpdir(), 'fall-converter-'));
const input = path.join(scratch, 'old replay.json');
const output = path.join(scratch, 'converted replay.fallcap');
const hash = bytes => createHash('sha256').update(bytes).digest('hex');

function run(...args) {
  const child = spawnSync(process.execPath, [cli, ...args], {cwd: scratch, encoding: 'utf8'});
  if (child.error) throw child.error;
  return child;
}

function checkReplay(file) {
  const original = fs.readFileSync(file);
  const {result, ...envelope} = JSON.parse(new TextDecoder().decode(original));
  const written = run(file, output);
  assert.equal(written.status, 0, written.stderr);
  const replay = openCapture(output);
  try {
    assert.deepEqual(replay.manifest.envelope, envelope);
    assert.equal(replay.manifest.rerun, undefined);
    assert.equal(replay.manifest.run?.outcome, undefined);
    assert.equal(replay.count, result.length);
    for (const [i, frame] of result.entries()) {
      assert.deepEqual(replay.frame(i, true), frame, 'frame '+i);
      if (frame.bodies.some(b => typeof b === 'string')) {
        const bodies = frame.bodies.map(b => typeof b === 'string' ? JSON.parse(b) : b);
        assert.deepEqual(replay.frame(i), {...frame, bodies});
      }
    }
    console.log(path.basename(file)+' matched all '+replay.count+' frames and envelope fields ('+
      original.length+' input bytes, '+fs.statSync(output).size+' output bytes).');
  } finally {
    replay.close();
  }
  assert.equal(hash(fs.readFileSync(file)), hash(original));
}

try {
  fs.copyFileSync(stopped, input);
  checkReplay(input);
  const converted = fs.readFileSync(output);
  assert.match(run(input, output).stderr, /already exists/);
  assert.deepEqual(fs.readFileSync(output), converted);
  assert.match(run(input, input).stderr, /already exists/);
  assert.deepEqual(fs.readFileSync(input), fs.readFileSync(stopped));
  fs.unlinkSync(output);

  // The actual site's color-restoration path must still accept mixed snapshots.
  const {result} = JSON.parse(fs.readFileSync(input));
  restoreResultColors(result);
  const climber = result[1].bodies[0];
  const {r,g,b,a} = climber.visibleState.color;
  assert.deepEqual([r,g,b,a], [64,128,192,128/255]);
  assert.equal(Object.hasOwn(climber,'speed'), false);

  // No date or configuration. Keep an unrecognized producer field and a
  // quoted snapshot exactly, including its whitespace and a nested string.
  const minimal = {producerNote: {value:null}, result:[{time:0,bodies:['{ "id": "p", "note": "123" }']}]};
  fs.writeFileSync(input, '\ufeff'+JSON.stringify(minimal));
  checkReplay(input);
  fs.unlinkSync(output);

  fs.writeFileSync(input, '{"result":[{"time":0,"bodies":["bad JSON"]}]}');
  const damaged = run(input, output);
  assert.equal(damaged.status, 1);
  assert.match(damaged.stderr, /body 0 in frame 0/);
  assert.equal(fs.existsSync(output), false);

  for (const file of process.argv.slice(2)) {
    checkReplay(path.resolve(file));
    fs.unlinkSync(output);
  }
  console.log('Passed source preservation, existing-output, shared UI decoder and invalid-input checks.');
} finally {
  for (const file of [input, output]) {
    if (fs.existsSync(file)) fs.unlinkSync(file);
  }
  fs.rmdirSync(scratch);
}
