// This module runs in an actual browser. The Node checker supplies the
// resolved fixture and compares the returned frames with the native file.
import {runSpatialFall} from '../../resources/wasm/spatial-run.mjs';

const check = (condition, message) => {if (!condition) throw Error(message);};

// Compare the browser's structured clones before JSON transport to the test
// server. Object.is also checks the sign of a floating-point zero.
function sameSample(a,b) {
    if (Object.is(a,b)) return true;
    if (!a || !b || typeof a !== 'object' || typeof b !== 'object') return false;
    const keys = Object.keys(a);
    return Array.isArray(a) === Array.isArray(b) && keys.length === Object.keys(b).length &&
        keys.every(k => Object.hasOwn(b,k) && sameSample(a[k],b[k]));
}

async function exercise() {
    const scenario = await (await fetch('./scenario.json')).json();
    const dt = scenario.run.step_s;
    let responses = 0;
    let emptyProgress = false;
    let previous = 0;
    const full = await runSpatialFall(scenario, {stepsPerBatch:256, onBatch(batch) {
        const time = batch.run.lastSolverTime_s;
        check(time >= previous && time - previous <= 256*dt + 1e-14, 'solver step budget');
        check(batch.frames.length <= 8, 'frame budget');
        previous = time;
        responses++;
    }});
    check(responses > 1,'full run should yield');
    const trace = full.frames.map(frame => [frame.time,
        frame.bodies.find(b=>b.id === 'body:climber').visibleState.position[1],
        frame.bodies.find(b=>b.id === 'rope:0').forces.climberStretching]);
    if (scenario.rope.material.model === 'fitted-power-law') return {trace, run:full.run};

    const controller = new AbortController();
    const stopped = await runSpatialFall(JSON.stringify(scenario), {signal:controller.signal, stepsPerBatch:73,
        onBatch({run,frames}) {
            if (run.lastSolverTime_s > 0 && !frames.length && run.outcome === 'running') emptyProgress = true;
            if (run.lastSolverTime_s >= 0.045) controller.abort();
        }});
    check(emptyProgress, 'progress between captured frames');
    check(stopped.frames.every((f,i)=>sameSample(f,full.frames[i])),'exact cancelled prefix');
    // Queue a user action for the next event-loop turn. The client sends its
    // first advance before that timer runs, so a batch is already in flight.
    const interrupt = new AbortController();
    const inFlight = await runSpatialFall(scenario,{signal:interrupt.signal, stepsPerBatch:256,
        onBatch({frames}) {if (frames[0]?.time === 0) setTimeout(()=>interrupt.abort(),0);}});
    check(inFlight.run.outcome === 'stopped' && inFlight.frames.length >= 3 &&
        inFlight.frames.every((f,i)=>sameSample(f,full.frames[i])), 'retain the outstanding batch');
    const release = await runSpatialFall(scenario, {signal:AbortSignal.abort()});
    check(release.frames.length === 1 && release.frames[0].time === 0 &&
        release.run.outcome === 'stopped' && release.run.lastSolverTime_s === 0, 'cancel at release');

    const dense = structuredClone(scenario);
    dense.run.duration_s = 17.25*dt;
    dense.run.capture_interval_s = dt;
    const counts = [];
    const fractional = await runSpatialFall(dense,{stepsPerBatch:256,onBatch:batch => counts.push(batch.frames.length)});
    check(counts.join(',') === '1,8,8,1', 'dense recording must also yield after eight frames');
    check(fractional.run.lastSolverTime_s === dense.run.duration_s,'fractional final solver step');

    const bare = await (await fetch('./free-ends.json')).json();
    const freeEnd = await runSpatialFall(bare, {stepsPerBatch:256});
    const clear = freeEnd.scene.events.filter(e => e.type === 'rope.clear');
    const thread = freeEnd.scene.attachments.find(link => link.id === 'thread:3');
    check(clear.length === 1 && clear[0].eye === 'body:draw-4' && thread.end === clear[0].time,
        'preserve clearance event and the final threading interval');

    let error = '';
    try {await runSpatialFall({...scenario, version:99});} catch (e) {error = e.message;}
    check(error.includes('version'), 'invalid scenario should reject');
    // Send all climber heights and end forces through the catch and rebound.
    // A dense prefix supplies every body field for an independent codec check.
    return {full:{...full,frames:full.frames.slice(0,151)},trace,stopped,clearance:thread.end};
}

try {
    const report = await exercise();
    await fetch('./result', {method:'POST', body:JSON.stringify(report)});
} catch (error) {
    await fetch('./result', {method:'POST', body:JSON.stringify({error:error.stack || String(error)})});
}
