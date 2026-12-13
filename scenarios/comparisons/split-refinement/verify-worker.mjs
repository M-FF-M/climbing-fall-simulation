// Run the actual spatial worker with the two recorded H1 inputs in Node.
// Exercise the same 40 FPS and 50 ms force averaging as in the UI.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import {listenForFall} from '../../../resources/wasm/spatial-worker.mjs';

const read = file => fs.readFileSync(new URL(file, import.meta.url));
const binary = read('../../../resources/wasm/fall_runner.wasm');
assert.ok(read('../../../resources/wasm/file-modules.js').includes(binary.toString('base64')));
const module = await WebAssembly.compile(binary);
const rows = read('catch.csv').toString().trim().split(/\r?\n/).slice(1);

for (const [id, file, damping] of [
    ['u11-70-02', 'release', 0.02], ['u12-70-04', 'control', 0.04],
]) {
    const scenario = JSON.parse(read('../uiaa-damping/' + file + '.json'));
    scenario.rope.material.transverse_damping_N_s = damping;
    const instance = await WebAssembly.instantiate(module);
    globalThis.self = {close() {}};
    listenForFall(() => instance.exports);
    const send = data => new Promise(resolve => {
        self.postMessage = resolve;
        self.onmessage({data});
    });
    let reply = await send({type: 'start', scenario});
    const frames = [];
    while (frames.length < 49) {
        assert.ok(!reply.error, reply.error);
        assert.equal(reply.run.outcome, 'running', reply.run.reason);
        frames.push(...reply.frames);
        if (frames.length < 49) reply = await send({type: 'advance', steps: 128});
    }
    const stop = await send({type: 'cancel'});
    assert.equal(stop.run?.outcome, 'stopped', stop.error);
    delete globalThis.self;

    let largest = 0;
    for (let i = 0; i <= 48; ++i) {
        const {time, bodies} = frames[i];
        assert.ok(Math.abs(time - i / 40) < 1e-8);
        if (i < 40) continue;
        const force = bodies.find(b => b.name === 'rope').forces.current;
        const row = rows.find(r => r.startsWith(id + ',' + (i*25) + ','));
        largest = Math.max(largest, Math.abs(force - Number(row.split(',')[3])));
    }
    console.log(id, 'largest native/Wasm mean force difference from 1.0 to 1.2 s (N)', largest);
    assert.ok(largest < 5);
}
