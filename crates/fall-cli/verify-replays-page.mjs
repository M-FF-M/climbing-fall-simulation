// Test-only script inserted by verify-preview.cjs into a temporary site copy.
// Each visit gets a fresh page. Only the test browser profile holds any saves.
let replayLayout;
const initializeReplay = FallSimulationLayout.prototype.setupInitializationLayout;
FallSimulationLayout.prototype.setupInitializationLayout = function (...args) {
    replayLayout = this;
    return initializeReplay.apply(this,args);
};

function expectReplay(condition,message) {
    if (!condition) throw Error(message);
}

async function waitForReplay(test,message) {
    const deadline = performance.now()+15000;
    while (!test()) {
        if (performance.now()>deadline) throw Error(message);
        await new Promise(resolve=>setTimeout(resolve,15));
    }
}

function chooseFile(bytes,name) {
    const picker = document.getElementById('simulation-file-loader');
    const transfer = new DataTransfer();
    transfer.items.add(new File([bytes],name));
    picker.files = transfer.files;
    picker.dispatchEvent(new Event('change'));
}

function captureBytes(key) {
    return Uint8Array.from(atob(replayFiles[key]),c=>c.charCodeAt(0));
}

/** Match every vertex and each plotted force ordinate against the reference
 * reader. An averaged force belongs at the centre of its recorded window.
 */
function checkNative(layout,graph) {
    const {expected,run,planes} = replayFiles;
    expectReplay(layout.snapshots.length===expected.length && layout.snapshotFPS===run.nominalFps &&
        layout.simulationDuration===run.lastSolverTime_s && layout.progressInfoText.textContent.includes('stopped'),
        'Lost native sample count, frame rate or stop time');
    expectReplay(layout.barriers.length===planes.length,'Wrong number of scene planes');
    planes.forEach(({normal,point_m},i)=>{
        const barrier = layout.barriers[i];
        expectReplay(JSON.stringify(barrier.normal.arr)===JSON.stringify(normal) &&
            barrier.shift===normal.reduce((sum,n,j)=>sum+n*point_m[j],0),'Wrong plane geometry');
    });
    layout.snapshots.forEach(({time,bodies},i)=>{
        const [clock,points] = expected[i];
        expectReplay(clock===time && layout.findPlaybackFrame(time)===i && bodies.length===points.length,'Wrong frame '+i);
        bodies.forEach(({id,visibleState},j)=>{
            const [owner,geometry,current,average,window] = points[j];
            expectReplay(id===owner && JSON.stringify(visibleState.position ?? visibleState.segmentPositions)===
                JSON.stringify(geometry),'Geometry mismatch at '+i+' for '+owner);
            const series = graph.graphById.get(id);
            for (const [key,x,y] of [['current',time,current],['average',time-window/2,average]]) {
                if (y===null) continue;
                const point = series.coordinates[series.lines.indexOf(key)][i];
                expectReplay(point[0]===x && point[1]===y,'Force mismatch at '+i+' for '+id);
            }
        });
    });
    const rope = layout.snapshots[0].bodies.find(b=>b.name==='rope').visibleState;
    expectReplay(rope.color.r===241 && rope.color.g===160 && rope.color.b===45 &&
        rope.thickness===0.03 && rope.radius===0.03,'Missing native rope style');
}

window.openTestReplay = async function (key,list,index) {
    await waitForReplay(()=>replayLayout?.setupPreview,'Setup did not load');
    const layout = replayLayout;
    const status = document.getElementById('simulation-file-loader-text');
    const failed = () => status.textContent.startsWith('Could not open');
    if (key==='original' && !list) {
        // A failed import must leave the picker available for the next file.
        const corrupt = captureBytes('converted');
        corrupt[corrupt.length-8] ^= 1; // Damage the gzip checksum, keeping all lengths intact.
        for (const bytes of [captureBytes('unsupported'),captureBytes('converted').slice(0,-1),corrupt,'{"result":[]}']) {
            chooseFile(bytes,'bad.fallcap');
            await waitForReplay(failed,'Invalid capture accepted or no error shown');
            expectReplay(!layout.inSimResLayout,'Invalid file replaced setup');
        }
    }
    if (list) {
        const table = document.getElementById('load-'+list);
        table.rows[index+1].querySelector('button').click();
    } else chooseFile(captureBytes(key),key==='original' ? 'fall.json' : 'fall.fallcap');
    await waitForReplay(()=>failed() || layout.inSimResLayout,'Playback did not open');
    expectReplay(!failed(),status.textContent);
    layout.isPaused = true;
    const graph = layout.graphCanvases.find(g=>g.graphType==='forces');
    await waitForReplay(()=>graph?.width && layout.graphicsManagers[0]?.width,'Missing force or animation canvas');
    const exported = await layout.recording.file();
    if (key==='original') {
        const {manifest,frames} = await readFallCapture(exported);
        const source = JSON.parse(new TextDecoder().decode(captureBytes(key)));
        expectReplay(manifest.envelope.date===source.date && frames[1].bodies[0].visibleState.color==='#4080c080',
            'Legacy export lost the original metadata or appearance');
    } else {
        const bytes = captureBytes(key);
        const copy = new Uint8Array(await exported.arrayBuffer());
        expectReplay(bytes.length===copy.length && bytes.every((b,i)=>b===copy[i]),'Re-save changed compact bytes');
    }
    if (key==='reordered') {
        const trace = id => JSON.stringify(graph.graphById.get(id).coordinates[0]);
        expectReplay(trace('a')==='[[2,1],[2.1,4]]' && trace('b')==='[[2,2],[2.1,3],[2.4,5]]',
            'Traces crossed when drawing order changed');
        expectReplay(layout.findPlaybackFrame(2.2)===1 && layout.findPlaybackFrame(2.35)===2 &&
            layout.barriers.length===0 && document.getElementById('fall-factor').textContent==='—',
            'Wrong irregular clock or invented setup data');
        return;
    }
    const native = key==='native';
    const images = [];
    for (const i of native ? [0,127,128,layout.snapshots.length-1] : [0,1,2]) {
        layout.drawSnapshotAtIndex(i);
        for (const view of layout.graphicsManagers) {
            expectReplay(view.currentSnapshot===layout.snapshots[i].bodies,'Wrong animation frame');
            if (!native) images.push(view.can.canvas.toDataURL());
        }
        if (!native) images.push(graph.can.canvas.toDataURL());
    }
    if (native) {
        checkNative(layout,graph);
        return layout.snapshots.length;
    }
    const color = layout.snapshots[1].bodies[0].visibleState.color;
    expectReplay(new Set(images).size>1 && graph.graphs.length>0,'Missing legacy canvas output or traces');
    expectReplay(color.r===64 && color.g===128 && color.b===192 && color.a===128/255,'Lost legacy color override');
    expectReplay(layout.simulationDuration===0.024020000000000003 &&
        layout.snapshots.at(-1).time===0.02 && !layout.progressInfoText.textContent.includes('completed'),
        'Lost legacy time or invented a completion status');
    if (list) expectReplay(list==='auto-saved-results' ? layout.simResAutoSaved : layout.simResUserSaved===key,
        'Lost saved result name or list membership');
    return JSON.stringify([images,graph.graphs,layout.barriers]);
};

async function visitReplay(...args) {
    const page = document.createElement('iframe');
    page.style.cssText = 'position:fixed;inset:0;width:1200px;height:760px;';
    page.src = location.pathname+'?embedded';
    const loaded = new Promise(resolve=>page.onload=resolve);
    document.body.append(page);
    try {
        await loaded;
        return await page.contentWindow.openTestReplay(...args);
    } finally { page.remove(); }
}

async function compareReplays() {
    const original = JSON.parse(new TextDecoder().decode(captureBytes('original')));
    const entries = [original,{date:original.date,fallcap:replayFiles.converted}];
    const lists = {
        'saved-results': JSON.stringify(entries.map((entry,i)=>({...entry,name:i?'converted':'original'}))),
        'auto-saved-results': JSON.stringify(entries)
    };
    for (const [list,raw] of Object.entries(lists)) localStorage.setItem(list,raw);
    const before = await visitReplay('original');
    expectReplay(before===await visitReplay('converted'),'File replay canvases or force coordinates differ');
    for (const [list,raw] of Object.entries(lists)) {
        expectReplay(before===await visitReplay('original',list,0),'Stored JSON differs from disk');
        expectReplay(before===await visitReplay('converted',list,1),'Stored capture differs from disk');
        expectReplay(localStorage.getItem(list)===raw,'Opening a save changed '+list);
    }
    const count = await visitReplay('native');
    await visitReplay('reordered');
    return ['Original and converted animation and force canvases and graph coordinates matched at all three frames.',
        'Both formats loaded from both browser lists without rewriting them. Invalid imports left setup usable.',
        'Force traces followed object IDs across changes in order and membership on an irregular clock.',
        count+' native frames matched the reference geometry, current and averaged forces, planes and stop clock.'];
}

if (window===top) window.addEventListener('load',async () => {
    let report;
    try {
        if (location.protocol==='file:') {
            await window.openTestReplay('native');
            report = {filePlayback:'passed'};
        } else report = {checks:await compareReplays()};
    } catch (e) { report = {error:e.stack}; }
    const params = new URL(location.href).searchParams;
    await fetch('http://127.0.0.1:'+params.get('replyPort')+(params.get('replyPath') ?? '/result'),
        {method:'POST',mode:'no-cors',body:JSON.stringify(report)});
});
