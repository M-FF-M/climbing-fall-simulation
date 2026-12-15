// Loaded only by the verifier. Observe the ordinary setup screen and give
// its initial jitter a fixed seed so that mesh counts are reproducible.
import {runSpatialFall} from './wasm/spatial-run.mjs';
import {runNativeFall} from './native-run.mjs';

// A deliberately moving belayer starts 4 mm inside the tether radius and
// is caught between frames. Both paths go through their real file codecs.
async function checkTetherRecording(original) {
    const scenario = structuredClone(original);
    const belayer = scenario.bodies.find(b=>b.id==='belayer');
    const [x,y,z] = belayer.position_m;
    belayer.velocity_m_s = [1,0,0];
    scenario.version = 5;
    scenario.belayer_sling = {bolt_position_m:[x-0.3,y,z],length_m:0.304};
    Object.assign(scenario.run,{duration_s:0.02,capture_interval_s:0.01});
    const native = await runNativeFall(scenario,{signal:new AbortController().signal,onProgress:()=>{}});
    const wasm = await runSpatialFall(scenario);
    const rerun = {feature:'fall-scenario-v5',input:scenario};
    const saved = await ReplayExport.fromRun({},wasm.frames,{...wasm,rerun}).file();
    const decoded = await readFallCapture(saved);
    for (const {frames,scene} of [native,{frames:decoded.frames,scene:decoded.manifest.scene}]) {
        if (frames.length!==3 || !scene.events.some(e=>e.id==='sling:belayer') ||
            !scene.attachments.some(link=>link.from[0]==='body:belayer' && link.to[0]==='sling:belayer'))
            throw Error('Missing tether event or attachment');
        for (const [i,frame] of frames.entries()) {
            const get = id=>frame.bodies.find(b=>b.id===id);
            const line = get('sling:belayer').visibleState.segmentPositions;
            const load = get('bolt:belayer').runningMaxima.force;
            const reference = wasm.frames[i].bodies.find(b=>b.id==='bolt:belayer').runningMaxima.force;
            if (Math.abs(load-reference)>1e-6 || (i>0 && load<=0) ||
                JSON.stringify(line[0])!==JSON.stringify(get('bolt:belayer').visibleState.position) ||
                JSON.stringify(line.at(-1))!==JSON.stringify(get('body:belayer').visibleState.position))
                throw Error('Inconsistent support load or tether endpoints');
        }
    }
}

// Exercise the actual release mesh, including a low quickdraw. Capture
// the whole moving sling so a correct pair of pins alone cannot pass.
async function checkSlingClearance(preview, defaults) {
    for (const [angle,length,ground] of [[10,0.8,true],[-20,0.8,true],[60,2.4,true],[10,0.8,false]]) {
        // Continue through the first climbing-rope catch in the ordinary
        // overhang, or the belayer's own tether catch without a floor.
        const duration = angle===10 ? (ground ? 1 : 0.55) : 0.025;
        const view = preview.prepare({...defaults, 'settle-rope':false, 'wall-angle':angle,
            'draw-slings':true,'draw-0-height':0.06,'draw-0-sling-length':0.2,
            'draw-1-sling-length':0.2,'draw-2-sling-length':0.2,
            'belayer-fixed':true,'belayer-bolt-height':0,'belayer-bolt-sideways':0,
            'belayer-sling-length':length, 'ground-present':ground,
            'simulation-duration':duration,'frame-rate':200});
        const scenario = preview.spatialScenario();
        const eye = scenario.bodies.find(b=>b.id==='draw-1').position_m;
        if (ground ? Math.abs(eye[1])>1e-12 : eye[1]>=0) throw Error('Wrong low draw height');
        function check(bodies) {
            const slings = bodies.filter(b=>b.name==='sling');
            if (slings.length!==4) throw Error('Missing draw or harness sling');
            for (const sling of slings) {
                for (const p of sling.visibleState.segmentPositions) {
                    for (const {id,normal,offset_m} of scenario.planes) {
                        const gap = normal.reduce((d,x,j)=>d+x*p[j],-offset_m);
                        if (!(gap>=-1e-10)) throw Error(sling.id+' crossed '+id+' by '+(-gap)+' m');
                    }
                }
            }
            return slings.find(b=>b.id==='sling:belayer').visibleState.segmentPositions;
        }
        const initial = check(view.preview());
        const total = initial.slice(1).reduce((s,p,i)=>s+Math.hypot(...p.map((x,j)=>x-initial[i][j])),0);
        if (Math.abs(total-length)>1e-10) throw Error('Preview changed tether length');
        view.simulation.start();
        const runner = view.simulation.runner;
        while (!runner.completed) runner.step();
        const js = runner.frames.map(f=>view.displayFrame(f));
        const wasm = await runSpatialFall(scenario);
        const native = await runNativeFall(scenario,{signal:new AbortController().signal,onProgress:()=>{}});
        for (const [engine,frames] of Object.entries({js,wasm:wasm.frames,native:native.frames})) {
            if (frames.length < Math.round(duration*200))
                throw Error(engine+' at '+angle+' degrees, floor '+ground+', frames '+frames.length+
                    ', last time '+frames.at(-1)?.time+', Rust status '+JSON.stringify(wasm.run));
            if (!ground && !(frames.at(-1).bodies.find(b=>b.id==='bolt:belayer').runningMaxima.force>0))
                throw Error('Belayer did not reach the tether without ground');
            for (const [i,frame] of frames.entries()) {
                const line = check(frame.bodies);
                if (!i && (line.length!==initial.length ||
                    line.some((p,k)=>p.some((x,j)=>Math.abs(x-initial[k][j])>1e-10))))
                    throw Error('Preview and recorded tether differ at '+angle+' degrees');
            }
        }
    }
}

let layout;
const initialize = FallSimulationLayout.prototype.setupInitializationLayout;
FallSimulationLayout.prototype.setupInitializationLayout = function (...args) {
    layout = this;
    FallSimulationLayout.prototype.setupInitializationLayout = initialize;
    const original = Math.random;
    let seed = 61793;
    Math.random = () => {
        seed = (Math.imul(seed,1664525) + 1013904223) >>> 0;
        return seed / 4294967296;
    };
    // Pin the historical SLS fixture before creating the first preview.
    try { return initialize.call(this, {...args[0], 'rope-model':'sls'}); } finally { Math.random = original; }
};

async function check() {
    const defaults = fillWithRemainingSteps(0, layout.setupMaskSettings);
    const preview = layout.setupPreview;
    const initial = layout.fallSimulation;
    if (preview.prepare(defaults) !== initial) throw Error('A redraw recreated the initial world');
    const geometry = JSON.stringify(initial.preview().map(b => b.visibleState));
    const changed = preview.prepare({...defaults, 'frame-rate': 100});
    if (changed.frameRate !== 100 || JSON.stringify(changed.preview().map(b => b.visibleState)) !== geometry)
        throw Error('Changing the frame rate moved the rope or failed to update the clock');

    const cases = [];
    for (const [label, overrides] of [
        ['default', {}],
        ...[10,-20].map(angle => ['slung traverse '+angle+'°', {'wall-angle':angle,
            'belayer-fixed':true,'belayer-bolt-height':0.15,'belayer-bolt-sideways':-0.1,'belayer-sling-length':0.8,
            'draw-slings':true,'draw-1-sideways':0.6,'draw-0-sling-length':0.15,
            'draw-1-sling-length':0.36,'draw-2-sling-length':0.22}]),
        ['fixed belay without draws or floor', {'draw-number': 0, 'fixed-anchor': true, 'ground-present': false}]
    ]) {
        // Compare geometry directly in the historical immediate-release mode.
        const view = preview.prepare({...defaults, ...overrides, 'settle-rope':false});
        const scenario = preview.spatialScenario();
        const before = view.preview();
        if (overrides['draw-slings']) {
            const [x,y,z] = scenario.belayer_sling.bolt_position_m;
            if (Math.abs(x-y*Math.tan(Math.PI*overrides['wall-angle']/180)+defaults['belayer-wall-distance'])>1e-12 ||
                y!==0.15 || z!==-0.1 || scenario.belayer_sling.length_m!==0.8)
                throw Error('Belayer bolt misses the wall');
            for (const [i,guide] of scenario.rope.guides.entries()) {
                const {length_m:length,bolt_position_m:bolt} = guide.sling;
                const eye = scenario.bodies.find(b=>b.id===guide.body).position_m;
                const slope = Math.tan(Math.PI * overrides['wall-angle']/180);
                if (length!==overrides['draw-'+i+'-sling-length'] ||
                    Math.abs(bolt[0]-slope*bolt[1]+defaults['belayer-wall-distance'])>1e-12 ||
                    Math.abs(Math.hypot(...eye.map((p,j)=>p-bolt[j]))-length)>1e-12)
                    throw Error('Wrong wall bolt or hanging length');
            }
        }
        const result = await runSpatialFall(scenario, {signal: AbortSignal.abort()});
        if (result.run.lastSolverTime_s !== 0 || result.frames.length !== 1)
            throw Error('The worker advanced during the preview');
        view.simulation.start();
        const release = view.displayFrame(view.simulation.runner.frames[0]);
        cases.push({label, scenario, before, release, wasm: result.frames[0]});
    }

    await checkTetherRecording(cases[1].scenario);
    await checkSlingClearance(preview, defaults);

    // At positive slack the preview precedes the settling interval. Check
    // the same slung route including its tether at two recording rates.
    const held = structuredClone(cases[1].scenario);
    held.version = 6;
    Object.assign(held.run,{settle_s:0.25,capture_interval_s:0.025,duration_s:0.025});
    const live = await runNativeFall(held,{signal:new AbortController().signal,onProgress:()=>{}});
    const slow = await runSpatialFall(held,{signal:AbortSignal.abort()});
    held.run.capture_interval_s = 0.005;
    const fast = await runSpatialFall(held,{signal:AbortSignal.abort()});
    if (slow.frames.length!==1 || slow.run.lastSolverTime_s!==0 || fast.run.settledBeforeRelease_s!==0.25 ||
        JSON.stringify(slow.frames[0])!==JSON.stringify(fast.frames[0]))
        throw Error('Stop or capture rate changed the prepared release');
    const release = slow.frames[0];
    for (const b of release.bodies) {
        const unprepared = cases[1].wasm.bodies.find(point=>point.id===b.id);
        const native = live.frames[0].bodies.find(point=>point.id===b.id);
        if (b.name==='rope') {
            if (JSON.stringify(b.visibleState)===JSON.stringify(unprepared.visibleState))
                throw Error('Rope did not settle');
            const line = b.visibleState.segmentPositions;
            if (line.some((p,i)=>p.some((x,j)=>Math.abs(x-native.visibleState.segmentPositions[i][j])>1e-8)))
                throw Error('Rust releases disagree');
        }
        if (b.type==='point mass' && (b.runningMaxima.force!==0 || b.forces.average!==0 ||
            JSON.stringify(b.visibleState)!==JSON.stringify(unprepared.visibleState)))
            throw Error('Hold moved a support or leaked into its history');
    }

    // At a coarse mesh an eye-to-eye piece can have zero JS nodal mass.
    // JS still previews it, and the Rust exporter must explain the mismatch.
    for (const [overrides, reason] of [[{'rope-model':'linear'}, 'signed SLS'],
        [{'rope-segments':2}, 'segment count']]) {
        if (!preview.prepare({...defaults, ...overrides}).preview().length) throw Error('Missing JS preview');
        let message = '';
        try { preview.spatialScenario(); } catch (e) { message = e.message; }
        if (!message.includes(reason)) throw Error('Expected an explanation for ' + JSON.stringify(overrides));
    }

    // Follow the normal form submissions through Run. A change to a clock
    // rebuilds the runner, but pressing Run must consume that prepared world.
    for (const id of SETUP_MASK_STEPS.order.slice(0,-1))
        document.querySelector('#'+id+' form').requestSubmit();
    const duration = document.getElementById('simulation-duration');
    duration.value = '1';
    duration.dispatchEvent(new Event('input',{bubbles:true}));
    const ready = layout.fallSimulation;
    document.querySelector('#simulation-start form').requestSubmit();
    if (layout.fallSimulation !== ready || !ready.simulation.preparedSteps)
        throw Error('The Run button did not start the previewed world');
    ready.stop();
    while (!layout.inSimResLayout) await new Promise(resolve=>setTimeout(resolve,10));
    if (layout.snapshots.length!==1 || layout.snapshots[0].time!==0 || ready.simulation.preparedSteps!==25000)
        throw Error('Stopping during preparation lost the release-only frame');
    return cases;
}

// The verifier supplies a private loopback receiver for this one report.
window.addEventListener('load', async () => {
    let report;
    try { report = {cases: await check()}; } catch (error) { report = {error: error.stack}; }
    const port = new URL(location.href).searchParams.get('replyPort');
    await fetch('http://127.0.0.1:'+port+'/result', {method:'POST', mode:'no-cors', body:JSON.stringify(report)});
});
