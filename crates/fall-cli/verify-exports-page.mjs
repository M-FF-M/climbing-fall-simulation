// Runs only in the temporary profiles created by verify-preview.cjs --exports.
// The HTTP tab runs a long Wasm fall. A separate local HTML tab stops a JS
// fall, which also exercises the classic scripts without an HTTP server.
let exportLayout;
const setupExportTest = FallSimulationLayout.prototype.setupInitializationLayout;
FallSimulationLayout.prototype.setupInitializationLayout = function (...args) {
    exportLayout = this;
    return setupExportTest.apply(this,args);
};

function verify(ok,message) {
    if (!ok) throw Error(message);
}

async function waitForExport(test,message) {
    const deadline = performance.now() + 90000;
    while (!test()) {
        if (performance.now()>deadline) throw Error(message);
        await new Promise(resolve=>setTimeout(resolve,20));
    }
}

async function digest(file) {
    const hash = new Uint8Array(await crypto.subtle.digest('SHA-256',await file.arrayBuffer()));
    return Array.from(hash,b=>b.toString(16).padStart(2,'0')).join('');
}

// Compare all fields, including every individual rope vertex. Object member
// order can change when a constant becomes a manifest entry.
function same(a,b) {
    if (Object.is(a,b)) return true;
    if (!a || !b || typeof a!=='object' || typeof b!=='object') return false;
    const keys = Object.keys(a);
    return keys.length===Object.keys(b).length && keys.every(k=>Object.hasOwn(b,k) && same(a[k],b[k]));
}

async function verifyStorageLimit(file) {
    const manager = SimulationStorageManager;
    const key = 'auto-saved-results';
    const limit = 1572864;
    // Add legal JSON whitespace to the manifest. The body data and gzip
    // checksums stay valid, and index offsets are relative to the payload.
    const overhead = JSON.stringify({date:new Date().toISOString(),fallcap:''}).length;
    const maxBytes = (limit-overhead)/4*3;
    async function padded(size) {
        const header = new DataView(await file.slice(0,20).arrayBuffer());
        const manifest = header.getUint32(12,true);
        const padding = size-file.size;
        verify(padding>=0,'Stopped file too large for quota check');
        header.setUint32(12,manifest+padding,true);
        return new Blob([header,file.slice(20,20+manifest),' '.repeat(padding),file.slice(20+manifest)]);
    }
    const boundary = await padded(maxBytes);
    verify(await manager.storeRecording(boundary),'Exact auto-save boundary rejected');
    const atLimit = localStorage.getItem(key);
    const stored = JSON.parse(atLimit)[0];
    verify(JSON.stringify(stored).length===limit,'Measured wrong unit at the auto-save boundary');
    verify((await readSimulationSource(stored)).outcome==='stopped','Boundary recording did not play');
    verify(!await manager.storeRecording(await padded(maxBytes+1)) && localStorage.getItem(key)===atLimit,
        'One excess byte evicted an existing recording');

    // Keep an old entry in the list while appending and rotating new ones.
    const legacy = {date:'2026-01-01',result:[{time:0,bodies:[]}]};
    localStorage.setItem(key,JSON.stringify([legacy]));
    for (let i=0;i<2;i++) verify(await manager.storeRecording(file),'Short auto-save failed');
    verify(same(manager.autoSavedResults[2],legacy),'Rewrote the old browser save');
    verify(await manager.storeRecording(file) && manager.autoSavedResults.length===3 &&
        manager.autoSavedResults.every(e=>e.fallcap),'Failed to rotate three automatic saves');
    return 'Auto-save accepted exactly '+limit+' characters and refused one extra file byte. Three-save rotation passed.';
}

async function checkExport() {
    const local = location.protocol==='file:';
    const engine = local ? 'javascript' : 'wasm';
    const duration = local ? 30 : 4;
    const fps = local ? 40 : 1000;
    const get = id=>document.getElementById(id);
    await waitForExport(()=>exportLayout?.setupPreview,'No setup screen');
    const layout = exportLayout;
    for (const [id,value] of [['rope-model','sls'],['simulation-duration',duration],['frame-rate',fps]]) {
        get(id).value=value;
        get(id).dispatchEvent(new Event('input',{bubbles:true}));
    }
    for (const id of SETUP_MASK_STEPS.order.slice(0,-1))
        get(id).querySelector('form').requestSubmit();
    get('simulation-engine').value=engine;
    get('simulation-engine').dispatchEvent(new Event('input',{bubbles:true}));
    const resolved = local ? structuredClone(layout.setupPreview.input) : layout.setupPreview.spatialScenario();
    const namedKey = 'saved-results';
    const old = [{name:'old',date:'2026-01-01',result:[{time:0,bodies:[]}]}];
    localStorage.setItem(namedKey,JSON.stringify(old));
    get('simulation-start').querySelector('form').requestSubmit();
    if (local) {
        await waitForExport(()=>layout.fallSimulation.simulation.runner.frames.length>1,'No live JS frames');
        layout.stopCalculationBtn.click();
    }
    await waitForExport(()=>{
        const message = get('engine-status')?.textContent;
        if (message) throw Error(message);
        return layout.inSimResLayout;
    },'Missing playback');
    layout.isPaused = true;
    const frames = layout.snapshots;
    verify(local ? frames.length>1 && layout.simulationDuration<duration : frames.length===4001,
        'Unexpected frame count '+frames.length);
    // Press Download while auto-save may still be encoding the recording.
    (local ? get('save-on-disk') : layout.saveBtn).click();
    const file = await layout.recording.file();
    const checksum = await digest(file);
    await waitForExport(()=>layout.simResAutoSaved!==undefined && !layout.saveBtn.disabled,'Save still pending');
    verify(layout.simResAutoSaved===local,'Wrong auto-save decision for '+file.size+' bytes');
    const replay = await readSimulationSource(file);
    const {manifest} = await readFallCapture(file);
    verify(manifest.run.settledBeforeRelease_s===0.25,'Missing preparation metadata');
    const outcome = local ? 'stopped' : 'completed';
    verify(replay.outcome===outcome && replay.duration===layout.simulationDuration &&
        replay.fps===fps && manifest.run.requestedDuration_s===duration &&
        manifest.envelope.configuration['simulation-duration']===duration,'Wrong requested or accepted clock');
    verify(replay.result.length===frames.length,'Different frame counts');
    for (let i=0;i<frames.length;i++)
        verify(same(frames[i],replay.result[i]),'Different geometry, appearance or measured channels at '+i);
    verify(!manifest.columns.some(d=>['color','radius','thickness'].includes(d.path?.at(-1))),
        'New recording duplicated the default style');
    const input = manifest.rerun.input;
    verify(same(local ? input.release : input, JSON.parse(JSON.stringify(resolved))),
        'Wrong resolved input');
    const checks = [engine+' matched every field after opening the download, including the resolved release.'];
    get('save-in-browser-name').value='test fall';
    get('save-in-browser').click();
    await waitForExport(()=>!get('save-in-browser').disabled,'Named save still pending');
    if (local) {
        const named = SimulationStorageManager.savedResults;
        verify(named[0].name==='test fall' && same(named[1],old[0]),'Named save replaced the old entry');
        for (const entry of [named[0],SimulationStorageManager.autoSavedResults[0]]) {
            const opened = await readSimulationSource(entry);
            verify(await digest(await opened.recording.file())===checksum,'Stored file bytes differ');
        }
        checks.push(await verifyStorageLimit(file));
    } else {
        verify(localStorage.getItem(namedKey)===JSON.stringify(old) &&
            get('save-in-browser-hint').textContent.includes('failed'),'Browser quota failure damaged a save');
        checks.push('Browser quota rejected the long named save and left the existing list intact.');
    }
    return {checks,digest:checksum,outcome,frames:frames.length,times:frames.map(f=>f.time),end:replay.duration};
}

window.addEventListener('load',async () => {
    let report;
    try {report = await checkExport();} catch (e) {report = {error:e.stack};}
    const params = new URL(location.href).searchParams;
    await fetch('http://127.0.0.1:'+params.get('replyPort')+(params.get('replyPath') ?? '/result'),
        {method:'POST',mode:'no-cors',body:JSON.stringify(report)});
});
