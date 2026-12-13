// Resolve the UIAA form once per seed, including its random coordinate offsets.
// The reference recorder overrides FPS for archival runs, so read the actual
// control here. Both cases share the same fitted numbers and piece masses.
import {listenForFall} from '../../../resources/wasm/spatial-worker.mjs';
import fs from 'node:fs';
import path from 'node:path';
import assert from 'node:assert/strict';
import E from '../../../baselines/js-sls/engine.cjs';
import {fitSingleRope} from '../../../resources/wasm/ratings.mjs';

const read = file => fs.readFileSync(path.join(E.root,file));
const html = read('index.html').toString();
const fps = Number(html.match(/id="frame-rate"[^>]+value="([^"]+)"/)[1]);
const settings = E.configuration({...E.UIAA_NORM_FALL_SETUP,
    'rope-model':'power-law', 'frame-rate':fps});
const ratings = {impactForceKN:settings['impact-force'],
    dynamicPercent:settings['dynamic-elongation'],staticPercent:settings['static-elongation']};
const {instance} = await WebAssembly.instantiate(read('resources/wasm/fall_wasm.wasm'));
const fit = fitSingleRope(instance.exports,ratings.impactForceKN,
    ratings.dynamicPercent,ratings.staticPercent);
settings['rope-fit'] = {ratings,...fit};
assert.equal(fit.status,'Matched');
assert.equal(settings['rope-bend-damping'],0.02);
assert.equal(fps,40);

// Drive the shipped WebAssembly worker with a local message sink. No DOM,
// network or browser timing is involved. Stop only after the comparison.
const module = await WebAssembly.compile(read('resources/wasm/fall_runner.wasm'));
const rows=['seed,damping_Ns,t_s,rope_N,end_N,body_N,average_N,extension_m,y_m'];
async function sample(scenario,seed,damping) {
    const input=structuredClone(scenario);
    input.rope.material.transverse_damping_N_s=damping;
    const wasm = await WebAssembly.instantiate(module);
    globalThis.self = {close(){}};
    listenForFall(()=>wasm.exports);
    const send = data => new Promise(resolve=>{
        self.postMessage=resolve;
        self.onmessage({data});
    });
    let reply=await send({type:'start',scenario:input});
    let last=0;
    while(true) {
        assert.ok(!reply.error,reply.error);
        assert.equal(reply.run.outcome,'running',reply.run.reason);
        for (const {time,bodies} of reply.frames) {
            const rope=bodies.find(b=>b.name==='rope');
            const body=bodies.find(b=>b.name==='climber');
            rows.push([seed,damping,time.toFixed(3),rope.forces.current,
                rope.forces.climberStretching,body.forces.current,body.forces.average,
                rope.visibleState.elongation,body.visibleState.position[1]].join(','));
            last=time;
        }
        if(last>=1.2) break;
        reply=await send({type:'advance',steps:128});
    }
    const stopped=await send({type:'cancel'});
    assert.equal(stopped.run?.outcome,'stopped',stopped.error);
    delete globalThis.self;
}

for (const seed of [11,12]) {
    const preview=new E.FallSetupPreview();
    E.seededSetup(()=>preview.prepare(settings),seed);
    const scenario=preview.spatialScenario();
    assert.equal(scenario.run.step_s,1e-5);
    assert.equal(scenario.run.capture_interval_s,0.025);
    assert.equal(scenario.rope.mesh.pieces.length,71);
    const file=new URL(seed===11?'release.json':'control.json',import.meta.url);
    fs.writeFileSync(file, JSON.stringify(scenario,null,2)+'\n');
    for (const damping of [0.02,0.04]) {
        await sample(scenario,seed,damping);
        console.log('Recorded',seed,damping);
    }
}
fs.writeFileSync(new URL('frames.csv',import.meta.url),rows.join('\n')+'\n');
