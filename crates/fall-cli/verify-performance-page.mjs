// Injected into a temporary copy only. Exercise the same forms, worker,
// native client and playback code that the user sees, with repeatable jitter.
const params = new URLSearchParams(location.search);
const engine = params.get('engine');
const now = () => performance.now();
const get = id => document.getElementById(id);
const results = {engine, browser:navigator.userAgent};
let layout;
function check(value, problem) {
    if (!value) throw Error(problem);
}
async function until(test, problem) {
    const end = now() + 120000;
    while (!test()) {
        check(now() < end, problem);
        await new Promise(resolve => setTimeout(resolve, 20));
    }
}
function edit(id, value) {
    get(id).value = value;
    get(id).dispatchEvent(new Event('input',{bubbles:true}));
}

const initialize = FallSimulationLayout.prototype.setupInitializationLayout;
FallSimulationLayout.prototype.setupInitializationLayout = function (...args) {
    layout = this;
    const random = Math.random;
    let seed = 61793;
    Math.random = () => ((seed = (Math.imul(seed,1664525)+1013904223)>>>0)/4294967296);
    try { return initialize.apply(this,args); } finally { Math.random = random; }
};

// Each request has exactly one reply. Subtract the worker's local processing
// time from the round trip, including batches with no scheduled frame.
// Durations use differences on the same clock, so no clock offset is assumed.
function timeWorker() {
    let sent;
    results.deliveryMs = results.decodeMs = results.batchMs = results.batches = 0;
    window.Worker = class extends Worker {
        constructor(...args) {
            super(...args);
            this.addEventListener('message', ({data}) => {
                if (data.workerMs === undefined) return;
                results.deliveryMs += now() - sent - data.workerMs;
                results.decodeMs += data.decodeMs;
                if (results.batches) results.batchMs += data.workerMs - data.decodeMs;
                results.batches++;
            });
        }
        postMessage(...args) {
            sent = now();
            super.postMessage(...args);
        }
    };
}

function timeNative() {
    const request = window.fetch;
    const read = window.readFallCapture;
    let sent;
    window.fetch = (...args) => {
        if (String(args[0]).endsWith('/capture')) sent = now();
        return request(...args);
    };
    window.readFallCapture = async file => {
        const received = now();
        results.deliveryMs = received - sent;
        results.bytes = file.size;
        const data = await read(file);
        results.decodeMs = now() - received;
        return data;
    };
}

// Exclude rendering, statistics, capture, input parsing and release setup
// from this independent comparison. Warm up on a whole fall before timing
// three fresh worlds. The loop's final height must be observable.
async function measureSteps(input, scenario) {
    const {step_s:dt,duration_s:duration} = scenario.run;
    const count = Math.round(duration / dt);
    let wasm;
    if (engine === 'wasm') {
        const reply = await fetch('resources/bench_steps.wasm');
        wasm = (await WebAssembly.instantiateStreaming(reply)).instance.exports;
        const bytes = new TextEncoder().encode(JSON.stringify(scenario));
        const address = wasm.bench_input(bytes.length);
        new Uint8Array(wasm.memory.buffer,address,bytes.length).set(bytes);
    }
    function prepare() {
        if (wasm) {
            wasm.bench_prepare();
            return wasm.bench_run;
        }
        const fall = new ClimbingFallWorld(input);
        const world = fall.physicsWorld;
        world.ensureBarrierConstraints();
        world.timeStep(0);
        return () => {
            for (let i=0; i<count; i++) world.timeStep(dt);
            return fall.climber.pos.y;
        };
    }
    results.stepsMs = [];
    for (let trial=0; trial<4; trial++) {
        const run = prepare();
        const start = now();
        const y = run();
        const ms = now() - start;
        check(Math.abs(y - results.height) < 1e-8, 'Direct solver differs from UI at end of fall: '+y+' vs '+results.height);
        results.stepsMs.push(ms);
    }
}

async function run() {
    await until(()=>layout?.setupPreview, 'No setup preview');
    edit('simulation-duration',1.4);
    edit('frame-rate',200);
    get('settle-rope').click();
    for (const id of SETUP_MASK_STEPS.order.slice(0,-1)) {
        // Check the separate fitting Wasm asset under the project prefix too.
        if (id==='rope-setup' && engine==='wasm') {
            edit('rope-model','power-law');
            await until(()=>!get('fit-ratings').hidden || !get('fit-retry').hidden,'Rating fit timed out');
            check(get('fit-ratings').textContent.includes('8.800 kN'), get('fit-status').textContent);
        }
        if (id==='rope-setup') edit('rope-model','sls');
        document.querySelector('#'+id+' form').requestSubmit();
    }
    const option = name => get('simulation-engine').querySelector('[value="'+name+'"]');
    await until(()=>!option(engine).disabled,'Missing engine '+engine);
    if (engine!=='native') check(option('native').disabled, 'Static site offered a native solver');
    edit('simulation-engine',engine);
    const setup = layout.setupPreview;
    const scenario = results.scenario = setup.spatialScenario();
    const input = setup.input;
    check(scenario.version===1 && scenario.rope.material.model==='signed-sls','Wrong SLS fixture');
    if (engine==='native') timeNative();
    if (engine==='wasm') timeWorker();

    // Stop the UI timer on entry to playback. Setup constructs the graph
    // series once, while drawSnapshotAtIndex paints an individual sample.
    const show = layout.setupSimulationResultLoop;
    let started;
    layout.setupSimulationResultLoop = function (...args) {
        const ready = now();
        results.toPlaybackMs = ready - started;
        show.apply(this,args);
        results.setupMs = now() - ready;
        this.playPauseBtn.click();
    };
    started = now();
    document.querySelector('#simulation-start form').requestSubmit();
    await until(()=> {
        const error = get('engine-status')?.textContent;
        if (error?.includes('could not finish')) throw Error(error);
        return layout.inSimResLayout && layout.simResAutoSaved!==undefined;
    },'Run did not reach playback');
    check(layout.progressInfoText.textContent.includes('completed') && layout.simResAutoSaved,'Incomplete playback or save');
    const frames = layout.snapshots;
    results.frames = frames.length;
    check(frames.length===(engine==='javascript'?280:281) && frames[0].time===0,'Unexpected sample count '+frames.length);
    // JS retains its original elapsed-interval sampler, whose last frame
    // may precede the final solver step. Read the actual final body there.
    results.height = engine==='javascript' ? setup.view.simulation.fall.climber.pos.y :
        frames.at(-1).bodies.find(b=>b.name==='climber').visibleState.position[1];
    results.peakN = frames.at(-1).bodies.find(b=>b.name==='rope').runningMaxima.climberStretching;
    // A speed comparison is only meaningful if the fall still includes
    // the catch and first rebound of the archived default setup.
    const heights = frames.map(f=>f.bodies.find(b=>b.name==='climber').visibleState.position[1]);
    results.lowM = Math.min(...heights);
    results.reboundM = Math.max(...heights.slice(heights.indexOf(results.lowM)));
    check(heights.at(-1)<results.reboundM && results.reboundM-results.lowM>0.1,'Incomplete rebound');
    check(results.peakN>1000 && layout.isPaused && layout.graphCanvases.length>0,'Missing catch or graphs');
    for (const button of [layout.playPauseBtn,layout.nextFrameBtn,layout.saveBtn,layout.settingsBtn]) {
        const icon = button.querySelector('svg');
        check(icon?.getBBox().width>0 && button.getAttribute('aria-label'),'Missing local playback icon');
    }
    layout.nextFrameBtn.click();
    check(layout.graphicsManagers.every(g=>g.currentSnapshot===frames[1].bodies),'Frame stepping failed');
    const graph = layout.graphCanvases.find(g=>g.graphType==='forces');
    const legend = graph.legendContainer.querySelector('.info-box');
    legend.click();
    check(graph.showLineTypeLegend && legend.querySelector('use').getAttribute('href')==='#icon-close','Missing legend');
    legend.click();
    results.panels = [layout.graphicsManagers.length,layout.graphCanvases.length];
    results.viewport = [innerWidth,innerHeight];
    results.drawMs = [];
    for (let i=0;i<4;i++) {
        const start = now();
        for (let j=0;j<frames.length;j++) layout.drawSnapshotAtIndex(j);
        results.drawMs.push((now()-start)/frames.length);
        await new Promise(resolve=>requestAnimationFrame(resolve));
    }
    if (engine!=='native') await measureSteps(input, scenario);
    for (const item of performance.getEntriesByType('resource')) {
        const url = new URL(item.name);
        check(url.origin===location.origin && url.pathname.startsWith(location.pathname), 'Unexpected resource '+item.name);
    }
}

window.addEventListener('load',async () => {
    try { await run(); } catch (e) { results.error = e.stack; }
    await fetch(params.get('reply'),{method:'POST',mode:'no-cors',body:JSON.stringify(results)});
});
