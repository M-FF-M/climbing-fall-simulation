// Reproduce the release comparison in docs/physics/settling.tex from the
// actual setup mapper, Rust runner and published capture reader.
const E = require('../../baselines/js-sls/engine.cjs');
const {openCapture} = require('../../captures/codec/capture.cjs');
const {execFileSync} = require('node:child_process');
const {join,resolve} = require('node:path');
const fs = require('node:fs');
const assert = require('node:assert/strict');
const exe = resolve(E.root,'target/release',process.platform==='win32' ? 'fall.exe' : 'fall');

function route(traverse) {
    const settings = E.configuration({'simulation-duration':1.6,'frame-rate':200,'draw-slings':traverse});
    if (traverse) {
        Object.assign(settings,{'draw-0-sling-length':0.15,'draw-1-sling-length':0.36,
            'draw-2-sling-length':0.22,'draw-1-sideways':0.6});
    }
    const preview = new E.FallSetupPreview();
    E.seededSetup(()=>preview.prepare(settings));
    const scenario = preview.spatialScenario();
    scenario.version = 6;
    return {scenario,settings,input:preview.input};
}

// Distance to the nearest point of the original piecewise straight path.
function deflection(point,route) {
    let best = Infinity;
    for (let i=1;i<route.length;i++) {
        const a = route[i-1];
        const v = route[i].map((x,j)=>x-a[j]);
        const u = point.map((x,j)=>x-a[j]);
        const dot = w=>v.reduce((sum,x,j)=>sum+x*w[j],0);
        const t = Math.min(1,Math.max(0,dot(u)/dot(v)));
        best = Math.min(best,Math.hypot(...u.map((x,j)=>x-t*v[j])));
    }
    return best;
}

const body = (frame,name)=>frame.bodies.find(b=>b.name===name);

function ropeMotion(frame,scenario) {
    const rope = body(frame,'rope');
    const mass = scenario.rope.density_kg_m*scenario.rope.rest_length_m;
    const speed = Math.sqrt(2*rope.energy.kinetic/mass);
    const ropePath = [scenario.rope.ends[0],...scenario.rope.guides,scenario.rope.ends[1]];
    const initial = ropePath.map(({body})=>scenario.bodies.find(b=>b.id===body).position_m);
    const sag = Math.max(...rope.visibleState.segmentPositions.map(p=>deflection(p,initial)));
    return [sag,speed];
}

function measure(reader,scenario) {
    const first = reader.frame(0);
    const [sag,speed] = ropeMotion(first,scenario);
    assert.equal(first.time,0);
    for (const b of scenario.bodies) {
        const held = first.bodies.find(f=>f.id==='body:'+b.id) ??
            (b.id.startsWith('draw-') ? first.bodies.filter(f=>f.name==='quickdraw')[Number(b.id.slice(5))-1] :
                body(first,b.id));
        assert.ok(Math.hypot(...held.visibleState.position.map((x,j)=>x-b.position_m[j]))<1e-12);
    }
    // Detect the first minimum and subsequent apex in the 5 ms samples.
    // Peak tension is accumulated at solver cadence through the first low.
    let low = Infinity, peak = 0, high = -Infinity, rising = false;
    for (let i=0;i<reader.count;i++) {
        const frame = reader.frame(i);
        const y = body(frame,'climber').visibleState.position[1];
        if (!rising && y<=low) {
            peak = body(frame,'rope').runningMaxima.climberStretching;
            low = high = y;
        } else {
            rising = true;
            if (y<high) return [sag,speed,peak,low,high];
            high = y;
        }
    }
    throw Error('Run does not include the full first rebound');
}

// For the continuous graph, make the identical route points fixed for
// the whole interval. Removing their unloaded slings leaves the same rope
// problem and lets us observe the preparation on the ordinary capture clock.
const history = process.argv.includes('--history');
const javascript = process.argv.includes('--javascript');
const rows = [history ? 'route,time_s,deflection_m,rms_m_s' :
    'route,settle_s,deflection_m,rms_m_s,catch_N,low_m,rebound_m'];
const destination = join(E.root,'scenarios/comparisons/settling');
const dir = fs.mkdtempSync(join(E.root,'target','settling-'));
const input = join(dir,'input.json'), output = join(dir,'result.fallcap');
try {
    for (const traverse of [false,true]) {
        const {scenario,settings,input:resolved} = route(traverse);
        const label = traverse?'traverse':'straight';
        if (history) {
            for (const b of scenario.bodies) Object.assign(b,{motion:'fixed',bare_mass_kg:0});
            for (const guide of scenario.rope.guides) delete guide.sling;
            scenario.run.duration_s = 0.5;
        }
        for (const duration of history ? [0] : javascript ? [0,0.25] : [0,0.125,0.25,0.5]) {
            scenario.run.settle_s = duration;
            if (javascript) {
                const simulation = new E.JavaScriptFallSimulation({...resolved,settleSeconds:duration},
                    {stepSize:scenario.run.step_s,duration:scenario.run.duration_s,frameRate:settings['frame-rate']});
                const view = new E.FallSimulationView(settings,simulation);
                simulation.start();
                const {frames} = simulation.advanceBatch(()=>false,()=>{});
                const reader = {count:frames.length,frame:i=>view.displayFrame(frames[i])};
                rows.push([label,duration,...measure(reader,scenario).map(x=>x.toFixed(5))].join(','));
                continue;
            }
            fs.writeFileSync(input,JSON.stringify(scenario));
            execFileSync(exe,['run',input,'--output',output],{windowsHide:true,stdio:'pipe'});
            const reader = openCapture(output);
            try {
                assert.equal(reader.manifest.run.outcome,'completed',reader.manifest.run.reason);
                if (history) {
                    for (let i=0;i<reader.count;i++) {
                        const frame = reader.frame(i);
                        rows.push([label,frame.time,...ropeMotion(frame,scenario).map(x=>x.toFixed(5))].join(','));
                    }
                } else {
                    rows.push([label,duration,...measure(reader,scenario).map(x=>x.toFixed(5))].join(','));
                }
            } finally {reader.close();}
            fs.unlinkSync(output);
        }
    }
} finally {
    for (const file of [input,output]) if (fs.existsSync(file)) fs.unlinkSync(file);
    fs.rmdirSync(dir);
}
fs.mkdirSync(destination,{recursive:true});
const filename = javascript?'javascript.csv':history?'history.csv':'summary.csv';
fs.writeFileSync(join(destination,filename),rows.join('\n')+'\n');
console.log(rows.join('\n'));
