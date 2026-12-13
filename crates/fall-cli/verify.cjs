// Run the native binary and read its files with the independent v1 reader.
// The archived comparison gives physical reference values for the same mesh.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const {spawnSync} = require('node:child_process');
const {gunzipSync} = require('node:zlib');
const {openCapture} = require('../../captures/codec/capture.cjs');

const root = path.resolve(__dirname, '../..');
const exe = path.resolve(process.argv[2] ?? path.join(root, 'target/release', process.platform === 'win32' ? 'fall.exe' : 'fall'));
const temp = fs.mkdtempSync(path.join(os.tmpdir(), 'fall-run-'));
const readers = [];
const defaultPath = path.join(root, 'scenarios/default-fall.v1.json');
const original = JSON.parse(fs.readFileSync(defaultPath));

function command(input, output, flags = []) {
    const result = spawnSync(exe, ['run', input, '--output', output, ...flags], {encoding:'utf8'});
    if (result.error) throw result.error;
    return result;
}

function run(name, input, version, ...flags) {
    const output = path.join(temp, name + '.fallcap');
    const result = command(input, output, flags);
    assert.equal(result.status, 0, result.stderr);
    const reader = openCapture(output, ['fall-scenario-v' + version]);
    readers.push(reader);
    reader.require('playback');
    reader.require('rerun');
    assert.deepEqual(reader.manifest.rerun.input, JSON.parse(fs.readFileSync(input)));
    return reader;
}

const near = (a,b,tol) => assert.ok(Math.abs(a-b) <= tol, `${a} vs ${b}`);
const sample = (frame, id) => frame.bodies.find(b => b.id === id);
try {
    const full = run('complete', defaultPath, 1);
    assert.equal(full.manifest.run.outcome, 'completed');
    assert.equal(full.manifest.run.lastSolverTime_s, original.run.duration_s);
    const stopped = run('stopped', defaultPath, 1, '--stop-at', '0.13745');
    assert.equal(stopped.manifest.run.outcome, 'stopped');
    assert.equal(stopped.manifest.run.requestedDuration_s, original.run.duration_s);
    near(stopped.manifest.run.lastSolverTime_s, 0.13745, 1e-14);
    assert.equal(stopped.count, 138);
    assert.equal(stopped.groupCount, 2);
    for (let i=0; i<stopped.count; i++) assert.deepEqual(stopped.frame(i), full.frame(i));
    near(stopped.frameAtTime(1).time, 0.137, 1e-14);

    const reference = path.join(root, 'scenarios/comparisons/default-fall/channels.csv.gz');
    const rows = gunzipSync(fs.readFileSync(reference)).toString().trim().split(/\r?\n/);
    const fields = rows.shift().split(',');
    const indices = ['time_s','rust_climber_y_m','rust_belayer_y_m','rust_climber_span_N'].map(k => fields.indexOf(k));
    assert.equal(full.count, rows.length);
    let heightError = 0, forceError = 0;
    rows.forEach((row,i) => {
        const values = row.split(',').map(Number);
        const [t,yc,yb,f] = indices.map(j => values[j]);
        const frame = full.frame(i);
        near(frame.time, t, 1e-14);
        heightError = Math.max(heightError, Math.abs(sample(frame,'body:climber').visibleState.position[1]-yc),
            Math.abs(sample(frame,'body:belayer').visibleState.position[1]-yb));
        forceError = Math.max(forceError, Math.abs(sample(frame,'rope:0').forces.climberStretching-f));
    });
    near(heightError, 0, 1e-6);
    near(forceError, 0, 1e-3);

    const source = file => path.join(root, 'scenarios',file);
    const zero = run('slung release',source('staggered.v2.json'),2,'--stop-at','0');
    assert.equal(zero.count,1);
    assert.equal(zero.manifest.run.outcome,'stopped');
    assert.ok(sample(zero.frame(0),'sling:0').visibleState.segmentPositions.length >= 2);
    const tip = run('free end',source('free-ends.v3.json'),3,'--stop-at','0.35');
    const clearance = tip.manifest.scene.events.find(e => e.type === 'rope.clear');
    assert.equal(clearance.eye, 'body:draw-4');
    const threaded = time => tip.attachmentsAt(time).some(a => a.id === 'thread:3');
    assert.ok(threaded(clearance.time - 1e-8));
    assert.equal(threaded(clearance.time),false);
    assert.deepEqual(sample(tip.frameAtTime(0.35),'body:draw-4').forces.ropeForce_N,[0,0,0]);

    const short = structuredClone(original);
    const dt = short.run.step_s;
    Object.assign(short.run,{duration_s:3.75*dt,capture_interval_s:1.75*dt,force_average_s:2.25*dt});
    const shortPath = path.join(temp,'fractional.json');
    fs.writeFileSync(shortPath,JSON.stringify(short));
    const between = run('fractional',shortPath,1);
    assert.equal(between.manifest.run.outcome,'completed');
    assert.equal(between.manifest.run.lastSolverTime_s,short.run.duration_s);
    assert.equal(between.count,2);
    assert.equal(between.frame(1).time,2*dt);
    assert.equal(sample(between.frame(1),'body:climber').forces.averageWindow,2*dt);

    const collision = command(defaultPath, path.join(temp,'complete.fallcap'), ['--stop-at','0']);
    assert.notEqual(collision.status,0);
    assert.match(collision.stderr,/already exists/);
    const badInput = path.join(temp,'unsupported.json');
    fs.writeFileSync(badInput, JSON.stringify({...original,version:99}));
    const missing = path.join(temp,'invalid.fallcap');
    assert.notEqual(command(badInput,missing).status,0);
    assert.equal(fs.existsSync(missing),false);
    const specimen = JSON.parse(fs.readFileSync(source('ift-drop4.v4.json')));
    const slsV4 = path.join(temp,'sls-v4.json');
    fs.writeFileSync(slsV4,JSON.stringify({...original,version:4}));
    assert.deepEqual(run('sls-v4',slsV4,4,'--stop-at','0').frame(0),full.frame(0));
    const rejectMaterial = (version, changes, message) => {
        const scene = structuredClone(specimen);
        scene.version = version;
        Object.assign(scene.rope.material,changes);
        fs.writeFileSync(badInput, JSON.stringify(scene));
        const result = command(badInput,missing,['--stop-at','0']);
        assert.notEqual(result.status,0);
        assert.match(result.stderr,message);
        assert.equal(fs.existsSync(missing),false);
    };
    rejectMaterial(3,{},/version 4/);
    rejectMaterial(4,{model_version:2},/model_version/);
    rejectMaterial(4,{initial_memory:'equilibrated'},/recovered/);
    rejectMaterial(4,{Kr1_N:specimen.rope.material.Kr0_N},/Kr1_N/);
    rejectMaterial(4,{b_s:-1},/b_s/);
    console.log(`Verified ${full.count} frames, ${stopped.count} identical prefix frames, release-only and draw clearance. Maximum height/force errors: ${heightError} m / ${forceError} N.`);
} finally {
    for (const reader of readers) reader.close();
    fs.rmSync(temp,{recursive:true,force:true});
}
