// Each run opens a fresh copy of the real setup screen. Fix only the release
// jitter. The form, engine, Stop request, capture decode and rendering are live.
const delay = ms => new Promise(resolve => setTimeout(resolve,ms));
function expect(ok,message) { if (!ok) throw Error(message); }
async function until(test,message) {
    const deadline = performance.now()+45000;
    while (!test()) {
        if (performance.now()>deadline) throw Error(message);
        await delay(15);
    }
}

let layout;
let fitDurationMs;
const boa = new URLSearchParams(location.search).get('boa');
const fitVersions = [];
const initialize = FallSimulationLayout.prototype.setupInitializationLayout;
FallSimulationLayout.prototype.setupInitializationLayout = function (...args) {
    layout = this;
    FallSimulationLayout.prototype.setupInitializationLayout = initialize;
    const original = Math.random;
    let seed = 61793;
    Math.random = () => ((seed = (Math.imul(seed,1664525)+1013904223)>>>0)/4294967296);
    try { return initialize.apply(this,args); } finally { Math.random = original; }
};

function edit(id,value) {
    const field = document.getElementById(id);
    field.value = value;
    field.dispatchEvent(new Event('input',{bubbles:true}));
}

/** Switch models on the real rope step, then leave the edited fit ready for Run. */
async function checkRopeControls(engine) {
    const get = id => document.getElementById(id);
    const form = get('rope-setup').querySelector('form');
    const next = form.querySelector('button[type="submit"]');
    const select = get('simulation-engine');
    const compliance = get('elasticity-constant');
    const estimate = get('change-elasticity-setup');
    const impact = get('impact-force');
    const ready = () => !next.disabled && !get('fit-ratings').hidden;
    const enabled = value => !select.querySelector('[value="'+value+'"]').disabled;
    const fitStatus = () => get('fit-status').textContent;
    let fits = 0, missingAsset = false;
    const OriginalWorker = window.Worker;
    window.Worker = class extends OriginalWorker {
        constructor(url,options) {
            // Only the fitter runs during this part of the setup. On file:
            // its entry point is an in-memory URL with no filename.
            const fit = String(url).endsWith('/fit-worker.mjs') || String(url).startsWith('blob:');
            super(fit && missingAsset ? 'resources/wasm/missing-test-worker.mjs' : url,options);
            if (fit) fits++;
        }
    };
    try {
        if (engine==='wasm' && location.protocol!=='file:') {
            // A missing worker must leave Back, model switching and Retry usable.
            missingAsset = true;
            edit('rope-model','power-law');
            await until(()=>!get('fit-retry').hidden,'Worker error was hidden');
            expect(next.disabled && get('fit-ratings').hidden,'Failed fit allowed submission');
            missingAsset = false;
            get('fit-retry').click();
            await until(ready,'Retry did not complete');
            expect(fits===2 && get('fit-ratings').textContent.includes('8.800 kN'),'Unexpected default fit');
            const started = performance.now();
            edit('impact-force',9);
            edit('dynamic-elongation',40);
            edit('static-elongation',6);
            await until(ready,'Approximate fit did not finish');
            fitDurationMs = Math.round(performance.now()-started);
            expect(fitStatus().includes('Approximate') && fitStatus().includes('extrapolates'),'Approximation warning missing');
            edit('impact-force',8.9);
            await until(()=>fits===4,'No new search to cancel');
            edit('rope-model','linear');
            expect(!next.disabled && get('power-law-result').hidden,'Switch left a pending fit on the linear form');
            form.reset();
            await delay(20);
            // Archived packages restore SLS. A current form restores its fitted rope.
            const powerDefault = get('rope-model').querySelector('[value="power-law"]').defaultSelected;
            expect(get('rope-model').value===(powerDefault?'power-law':'sls') &&
                compliance.disabled===powerDefault && impact.disabled!==powerDefault &&
                impact.valueAsNumber===8.8,'Reset did not restore the default rope');
            edit('rope-model','sls');
            fits = 0;
        }
        expect(compliance.valueAsNumber===0.079 && !compliance.disabled && impact.disabled &&
            !next.disabled,'Direct SLS mode was lost');
        edit('elasticity-constant',0.103);
        estimate.click();
        edit('impact-force',9.5);
        const expected = estimateRopeCompliance(9500,0.055,0.32);
        expect(compliance.disabled && compliance.valueAsNumber === Math.round(expected.weightedCompliance*1e6)/1000,
            'SLS estimate changed');
        edit('rope-model','linear');
        expect(!compliance.disabled && impact.disabled && !estimate.getClientRects().length,'Linear controls');
        expect(enabled('javascript') && !enabled('wasm') && !enabled('native'),'Linear host choices');
        edit('elasticity-constant',0.045);
        edit('rope-model','power-law');
        expect(!compliance.getClientRects().length && compliance.disabled && !impact.disabled,'Power-law controls');
        expect(!enabled('javascript') && enabled('wasm') && select.value==='wasm','Power-law host choices');
        expect(impact.valueAsNumber===8.8,'SLS ratings leaked into the fitted rope');
        edit('impact-force',8);
        edit('static-elongation',7);
        await until(ready,'Missing fit: '+fitStatus());
        expect(fits===1 && fitStatus().includes('all three'),'Missing matched fit');
        expect(get('fit-ratings').textContent.includes('8.000 kN'),'Missing impact prediction');
        const first = get('fit-ratings').textContent;
        edit('rope-model','sls');
        expect(compliance.disabled && impact.valueAsNumber===9.5,'Lost SLS estimate mode or its ratings');
        estimate.click();
        expect(compliance.valueAsNumber===0.103 && impact.disabled,'Lost manual SLS compliance');
        edit('rope-model','linear');
        expect(compliance.valueAsNumber===0.045,'Lost linear compliance');
        edit('rope-model','power-law');
        expect(ready() && fits===1 && get('fit-ratings').textContent===first,'Model switch lost the cached fit');
        edit('static-elongation',0);
        expect(next.disabled && get('fit-ratings').hidden,'Invalid input retained the last fit');
        form.requestSubmit();
        expect(form.getClientRects().length,'Submitted invalid ratings');
        edit('static-elongation',2);
        expect(next.disabled && get('fit-ratings').hidden,'Stale fit visible while refitting');
        await until(ready,'Edited fit missing');
        expect(fits===2 && fitStatus().includes('Static elongation differs') && fitStatus().includes('extrapolates'),
            'Missing revised fit or extrapolation message: '+fitStatus());
        const gauge = get('fit-ratings').tBodies[0].rows[1].cells;
        expect(get('fit-ratings').textContent!==first && Number(gauge[2].title.split(' ')[0])>0,
            'Predictions or signed static residual did not refresh');
        edit('rope-weight',0.062);
        expect(fits===2 && ready(),'Unrelated edit invalidated fit');
        // Keep the 2% static regression case and optionally run the
        // higher-power manufacturer example through both spatial solvers.
        if (boa) {
            edit('impact-force',8.8);
            edit('static-elongation',9.3);
            await until(ready,'Alternative power did not finish');
        }
        const status = fitStatus();
        edit('rope-model','linear');
        edit('rope-model','power-law');
        expect(fits===(boa?3:2) && ready() && fitStatus()===status,'Alternative fit cache lost on switch');
        await until(()=>enabled(engine),'Missing compatible engine');
    } finally {window.Worker = OriginalWorker;}
}

window.checkEngineRun = async function (engine,stop,fitted,immediate=false,withoutGround=false) {
    // The cross-engine reference and the first controls exercise both use SLS.
    edit('rope-model','sls');
    expect(document.getElementById('version-info').textContent==='(v'+GLOBALS.version+' from '+GLOBALS.versionDate+')',
        'Setup version or date differs from the application');
    // Both Rust hosts advance the same one-second fall. At 200 FPS a
    // complete native run crosses the 128-frame gzip group boundary.
    edit('simulation-duration',1);
    edit('frame-rate',200);
    // The supplementary manufacturer comparison accepts 10 or 5 µs.
    // The form stores the physics step in milliseconds.
    if (boa) edit('physics-step-size',Number(boa)/1000);
    if (immediate) document.getElementById('settle-rope').click();
    for (const id of SETUP_MASK_STEPS.order.slice(0,-1)) {
        if (id==='basic-setup' && withoutGround) document.getElementById('ground-present').click();
        if (id==='rope-setup' && fitted) await checkRopeControls(engine);
        document.querySelector('#'+id+' form').requestSubmit();
    }
    const select = document.getElementById('simulation-engine');
    await until(()=>!select.querySelector('option[value="'+engine+'"]').disabled,'Engine unavailable: '+engine);
    edit('simulation-engine',engine);
    const form = document.querySelector('#simulation-start form');
    if (fitted) {
        const saved = layout.setupMaskSettings['rope-fit'];
        expect(saved.ratings.staticPercent===(boa?9.3:2) && !('elasticity-constant' in layout.setupMaskSettings),'Wrong submitted fields');
        if (saved.calibrationVersion==='ift-two-catch-v2') {
            const status = document.getElementById('fit-status').textContent;
            const power = boa ? 1.40 : 1.10;
            expect(saved.material.exponent===power && saved.status===(boa?'Matched':'DynamicMatch') &&
                status.includes('p = '+power.toFixed(2)) && status.includes('p = 1.25') &&
                status.includes('extrapolates'),'Missing alternative fit or warning');
        }
        const scenario = layout.setupPreview.spatialScenario();
        expect(scenario.version===(immediate?4:6) && scenario.rope.material.model==='fitted-power-law','Wrong material type');
        for (const [field,key] of Object.entries({K_N:'forceScaleN',p:'exponent',Kr0_N:'initialStiffnessN',
            Kr1_N:'softenedStiffnessN',tau_s:'recoveryTimeS',b_s:'shorteningFactorS'}))
            expect(scenario.rope.material[field]===saved.material[key],'Coefficient mismatch for '+field);
        form.querySelector('.back-button').click();
        document.querySelector('#physics-setup .back-button').click();
        edit('rope-model','sls');
        edit('rope-model','power-law');
        document.querySelector('#rope-setup form').requestSubmit();
        document.querySelector('#physics-setup form').requestSubmit();
        expect(select.value===engine && saved===layout.setupMaskSettings['rope-fit'],'Lost host or fit on return');
    }
    expect(form.checkValidity(),select.validationMessage);
    const geometry = JSON.stringify(layout.setupPreview.spatialScenario());
    let competingJob;
    if (stop === 'retry') {
        const competing = JSON.parse(geometry);
        competing.run.duration_s = 30;
        const response = await fetch('/api/v1/runs',{method:'POST',
            headers:{'Content-Type':'application/json'},body:JSON.stringify(competing)});
        expect(response.status===202,'Could not start competing job');
        competingJob = response.headers.get('Location');
    }
    form.requestSubmit();
    if (competingJob) {
        try {
            await until(()=>document.getElementById('engine-status')?.textContent.includes('already in progress'),
                'Native admission error did not return to setup');
            expect(JSON.stringify(layout.setupPreview.spatialScenario())===geometry,'Retry changed the release');
        } finally { await fetch(competingJob+'/stop',{method:'POST'}); }
        edit('simulation-engine','javascript');
        form.requestSubmit();
        layout.stopCalculationBtn.click();
    }
    if (stop === 'release') layout.stopCalculationBtn.click();
    if (stop === 'live') {
        await until(()=>parseFloat(layout.progressBar.style.width)>3 || layout.inSimResLayout,'Missing solver progress');
        expect(!layout.inSimResLayout,'Solver finished before Stop');
        layout.stopCalculationBtn.click();
    }
    await until(()=>{
        const problem = document.getElementById('engine-status');
        if (problem?.textContent) throw Error(problem.textContent);
        return layout.inSimResLayout && layout.snapshots?.length;
    },'Missing playback for '+engine);
    const frames = layout.snapshots;
    const expected = stop ? 'stopped' : 'completed';
    expect(layout.progressInfoText.textContent.includes(expected),layout.progressInfoText.textContent);
    expect(frames[0].time === 0 && frames.at(-1).time <= layout.simulationDuration,'Invalid replay clock');
    if (!stop && engine!=='javascript') expect(frames.length===201 && frames.at(-1).time===1,'Incomplete full recording');
    if (engine==='javascript' && !stop) expect(frames.length>=195 && layout.simulationDuration===1,'Incomplete JavaScript run');
    if (stop === 'live') expect(frames.length>1 && frames.length<201,'Invalid stopped prefix');
    if (stop === 'release') expect(frames.length===1 && layout.simulationDuration===0,'Missing release-only playback');
    layout.drawSnapshotAtIndex(frames.length-1);
    expect(layout.graphicsManagers.length>0 && layout.graphicsManagers.every(g=>g.currentSnapshot===frames.at(-1).bodies),'Animation did not draw the capture');
    expect(layout.graphCanvases.length>0 && layout.graphCanvases.every(g=>g.graphs.some(series=>series.coordinates.some(line=>line.length===frames.length))),'Graph missed a sample');
    const forceGraph = layout.graphCanvases.find(g=>g.graphType==='forces');
    const rope = forceGraph.graphs.find(g=>g.name==='rope');
    expect(rope.coordinates[rope.lines.indexOf('current')].at(-1)[1]===frames.at(-1).bodies.find(b=>b.name==='rope').forces.current,
        'Force graph does not show the recorded rope force');
    expect(document.getElementById('peak-impact-climber').textContent.trim(),'Missing rope statistics');
    await until(()=>layout.simResAutoSaved!==undefined,'Automatic save still pending');
    expect(layout.simResAutoSaved,document.getElementById('saved-automatically').textContent);
    const saved = SimulationStorageManager.autoSavedResults[0];
    expect(saved.fallcap && !saved.result,'Automatic save must be a compact recording');
    const replay = await readSimulationSource(saved);
    expect(replay.outcome===expected && replay.duration===layout.simulationDuration &&
        replay.result.length===frames.length,'Automatic save lost clock or frames');
    const {manifest} = await readFallCapture(await replay.recording.file());
    expect(manifest.producer.version===GLOBALS.version,'Recording and UI versions differ');
    if (withoutGround) {
        const planes = manifest.scene.planes;
        expect(planes.length===1 && planes[0].id==='wall','Removing ground must leave just the wall');
        const height = frame => frame.bodies.find(b=>b.name==='belayer').visibleState.position[1];
        const drop = height(frames[0])-height(frames.find(frame=>frame.time>=0.1));
        expect(drop>0.035 && drop<0.065,'Unexpected untethered belayer drop at 100 ms: '+drop+' m');
    }
    const hold = immediate ? undefined : 0.25;
    expect(manifest.run.settledBeforeRelease_s===hold,'Missing or mis-timed preparation');
    if (engine!=='javascript' && stop!=='retry') {
        const version = immediate ? (fitted ? 4 : 1) : 6;
        expect(manifest.rerun.feature==='fall-scenario-v'+version && manifest.rerun.input.run.settle_s===hold,
            'Missing resolved Rust setup');
        const material = manifest.rerun.input.rope.material;
        const original = JSON.parse(geometry).rope.material;
        for (const key of Object.keys(original))
            expect(material[key]===original[key],'Recording changed material field '+key);
    } else expect(manifest.rerun.feature===(immediate ? 'javascript-fall-v1' : 'javascript-fall-v2') &&
        manifest.rerun.input.release.settleSeconds===hold,'Missing JavaScript setup');
    return {geometry,frames,solverTime:layout.simulationDuration,fitDurationMs,
        fitVersion:layout.setupMaskSettings?.['rope-fit']?.calibrationVersion};
};

const immediateMode = location.search.includes('immediate');
async function visit(engine,stop,fitted=false,withoutGround=false) {
    const page = document.createElement('iframe');
    page.style.cssText = 'position:fixed;inset:0;width:1200px;height:760px;';
    page.src = location.pathname+'?embedded'+(boa?'&boa='+boa:'');
    const loaded = new Promise(resolve=>page.onload=resolve);
    document.body.append(page);
    try {
        await loaded;
        // Retain plain replay data after the child window is closed.
        const run = await page.contentWindow.checkEngineRun(engine,stop,fitted,immediateMode,withoutGround);
        return JSON.parse(JSON.stringify(run));
    } finally {page.remove();}
}

async function check(fitted) {
    const checks = [];
    let reference;
    for (const engine of ['wasm','native']) {
        const full = await visit(engine,undefined,fitted);
        if (reference) {
            expect(reference.geometry===full.geometry,'Hosts received different inputs');
            let height = 0, force = 0, peak = 0, at = 0, filtered = 0, release = 0;
            full.frames.forEach((frame,i) => {
                const other = reference.frames[i];
                expect(frame.time===other.time,'Capture clocks differ');
                const body = (f,id) => f.bodies.find(b=>b.id===id);
                height = Math.max(height,Math.abs(body(frame,'body:climber').visibleState.position[1]-body(other,'body:climber').visibleState.position[1]));
                const delta = Math.abs(body(frame,'rope:0').forces.climberStretching-body(other,'rope:0').forces.climberStretching);
                if (delta>force) { force = delta; at = frame.time; }
                filtered = Math.max(filtered,Math.abs(body(frame,'body:climber').forces.average-body(other,'body:climber').forces.average));
                if (!i) {
                    const line = body(other,'rope:0').visibleState.segmentPositions;
                    body(frame,'rope:0').visibleState.segmentPositions.forEach((p,k)=>{
                        release = Math.max(release,Math.hypot(...p.map((x,j)=>x-line[k][j])));
                    });
                }
                peak = Math.abs(body(frame,'rope:0').runningMaxima.climberStretching-body(other,'rope:0').runningMaxima.climberStretching);
            });
            // Keep the original raw-force bound for immediate releases.
            // A settled SLS rope carries transverse motion into the fall.
            // Check the raw sample against 1% of the catch and separately
            // limit the actual catch peak and 50 ms load differences.
            const catchN = full.frames.at(-1).bodies.find(b=>b.name==='rope').runningMaxima.climberStretching;
            const rawBound = immediateMode || fitted ? 10 : 0.01 * catchN;
            const details = JSON.stringify({height,force,at,peak,filtered,release,catchN});
            expect(height<0.005 && release<1e-8 && peak<10 && Number.isFinite(force+filtered),
                'Host trajectories diverged '+details);
            const samplesAgree = force<rawBound && filtered<5;
            if (boa) {
                // This new sensitivity experiment starts from the same
                // resolved input on both hosts. Report discrepancies against
                // the older fixture's limits separately from the checks on
                // transfer, peak load and height. See the exponent study.
                checks.push('Boa at '+boa+' µs, sample comparison against the 10 N and 5 N limits '+
                    (samplesAgree ? 'passed.' : 'FAILED. '+details));
            } else {
                expect(samplesAgree,'Host force samples diverged '+details);
            }
            checks.push(`Rust differences in release geometry ${release} m, height ${height} m, rope-end sample ${force} N at ${at} s, peak ${peak} N and averaged body load ${filtered} N.`);
        } else reference = full;
        if (fitted) {
            fitVersions.push(full.fitVersion);
            checks.push(`${engine}: ${full.frames.length} frames from ${full.fitVersion}, p = ${JSON.parse(full.geometry).rope.material.p}. Verified model controls, cache and coefficients.`);
            if (full.fitDurationMs) checks.push(`Rating edit to approximate result took ${full.fitDurationMs} ms.`);
            continue;
        }
        for (const stop of engine==='wasm' ? ['live','release'] : ['live']) {
            const partial = await visit(engine,stop);
            expect(partial.geometry===full.geometry,'Stopped fall received different inputs');
            expect(JSON.stringify(partial.frames)===JSON.stringify(full.frames.slice(0,partial.frames.length)),'Stopped frames differ from full run');
            checks.push(`${engine}: ${full.frames.length} completed frames, ${partial.frames.length} identical prefix frames, solver stopped at ${partial.solverTime} s.`);
        }
    }
    if (fitted) return checks;
    if (!immediateMode) {
        await visit('native',undefined,false,true);
        checks.push('Native run without ground retained the wall and let the untethered belayer fall.');
    }
    await visit('native','retry');
    checks.push('A busy native solver returned to the same setup; retry with JavaScript accepted Stop.');
    return checks;
}

if (window===top) window.addEventListener('load',async () => {
    let report;
    if (location.protocol==='file:') {
        try {
            await until(()=>layout?.setupPreview,'The setup screen did not initialize');
            const select = document.getElementById('simulation-engine');
            const choices = [...select.options].filter(o=>!o.disabled).map(o=>o.value);
            const power = document.getElementById('rope-model').value==='power-law';
            expect(choices.join(',')===(power?'wasm':'javascript,wasm') && (!power || select.value==='wasm'),
                'Incorrect default file host options: '+choices);
            expect(!document.querySelector('#rope-model [value="power-law"]').disabled,'Missing file fitter');
            const fitted = new URLSearchParams(location.search).has('fitted');
            const engine = immediateMode && !fitted ? 'javascript' : 'wasm';
            // Exercise the same ground switch with browser Rust and JavaScript.
            const full = await window.checkEngineRun(engine,undefined,fitted,immediateMode,!fitted);
            report = {filePlayback:'passed',engine,frames:full.frames.length,fitVersion:full.fitVersion,
                powerDefault:power};
        } catch (e) { report = {error:e.stack}; }
    } else {
        try { report={checks:await check(location.search.includes('fitted')),fitVersions}; } catch (e) { report={error:e.stack}; }
    }
    const params=new URL(location.href).searchParams;
    await fetch('http://127.0.0.1:'+params.get('replyPort')+(params.get('replyPath') ?? '/result'),
        {method:'POST',mode:'no-cors',body:JSON.stringify(report)});
});
