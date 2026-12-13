// Serve the real module worker under a repository subpath and check it in an
// installed Chromium browser. Only the files below are exposed on loopback.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const http = require('node:http');
const {spawn, spawnSync} = require('node:child_process');
const {once} = require('node:events');
const {openCapture} = require('../../captures/codec/capture.cjs');

const root = path.resolve(__dirname, '../..');
const base = '/fall-physics/';
const page = base + 'crates/fall-cli/';
const fitted = process.argv.includes('--fitted');
const args = process.argv.slice(2).filter(arg => arg !== '--fitted');
const browser = args[0] ?? (process.platform === 'win32'
    ? path.join(process.env['ProgramFiles(x86)'], 'Microsoft/Edge/Application/msedge.exe') : 'chromium');
const exe = path.resolve(args[1] ?? path.join(root,'target/release',process.platform === 'win32' ? 'fall.exe' : 'fall'));

function fixture(file, duration) {
    const scenario = JSON.parse(fs.readFileSync(path.join(root,'scenarios',file)));
    if (duration !== undefined) scenario.run.duration_s = duration;
    return scenario;
}

// Keep exact clocks, keys, IDs, vertex counts, types and scalar presence.
// Independently compiled math functions can differ slightly across targets.
function compare(actual, expected, key, errors) {
    if (typeof expected === 'number') {
        assert.ok(Number.isFinite(actual),key);
        const delta = Math.abs(actual - expected);
        const category = key.includes('visibleState') ? 'metres' :
            key.includes('forces') ? 'forceChannels' : 'other';
        errors[category] = Math.max(errors[category], delta);
        const tolerance = category === 'metres' ? 2e-8 : 1e-5;
        assert.ok(delta <= tolerance, `${key}: ${actual} vs ${expected}`);
    } else if (expected !== null && typeof expected === 'object') {
        assert.equal(Array.isArray(actual), Array.isArray(expected),key);
        assert.deepEqual(Object.keys(actual).sort(),Object.keys(expected).sort(),key);
        for (const k of Object.keys(expected)) compare(actual[k],expected[k],key+'.'+k,errors);
    } else {
        assert.equal(actual,expected,key);
    }
}

function verify(report, scenario, temp) {
    if (report.error) throw Error(report.error);
    const {full,trace,stopped} = report;
    assert.equal(full.frames.length,151);
    assert.equal(trace.length,4001);
    assert.equal(full.run.outcome,'completed');
    assert.equal(stopped.run.outcome,'stopped');
    assert.equal(stopped.frames.length,46);
    assert.ok(stopped.frames.at(-1).time < stopped.run.lastSolverTime_s);
    assert.deepEqual(stopped.frames, full.frames.slice(0,stopped.frames.length));
    const input = path.join(temp,'scenario.json');
    fs.writeFileSync(input, JSON.stringify(scenario));
    const errors = {metres:0,forceChannels:0,other:0};
    let heightError=0, forceError=0;
    for (const result of [full,stopped]) {
        const output = path.join(temp,result.run.outcome+'.fallcap');
        const args = ['run',input,'--output',output];
        if (result === stopped) args.push('--stop-at',String(stopped.run.lastSolverTime_s));
        const native = spawnSync(exe,args,{encoding:'utf8'});
        if (native.error) throw native.error;
        assert.equal(native.status,0,native.stderr);
        const reader = openCapture(output);
        try {
            assert.deepEqual(result.run,reader.manifest.run);
            assert.equal(result === full ? trace.length : result.frames.length,reader.count);
            if (result === stopped) compare(result.scene,reader.manifest.scene,'scene',errors);
            for (let i=0; i<result.frames.length; i++) {
                const expected = reader.frame(i);
                assert.equal(result.frames[i].time,expected.time);
                compare(result.frames[i],expected,'frame',errors);
            }
            if (result === full) {
                for (let i=0; i<trace.length; i++) {
                    const frame=reader.frame(i);
                    const [time,y,force]=trace[i];
                    assert.equal(time,frame.time);
                    const climber=frame.bodies.find(b=>b.id==='body:climber');
                    const rope=frame.bodies.find(b=>b.id==='rope:0');
                    heightError=Math.max(heightError,Math.abs(y-climber.visibleState.position[1]));
                    forceError=Math.max(forceError,Math.abs(force-rope.forces.climberStretching));
                }
            }
        } finally {reader.close();}
    }
    console.log(`Verified ${trace.length} completed samples and ${stopped.frames.length} identical browser prefix frames; stopped at ${stopped.run.lastSolverTime_s} s. Fourth eye cleared at ${report.clearance} s.`);
    console.log('Largest browser/native differences over four seconds:',heightError,'m and',forceError,'N');
    console.log('Largest differences in the dense prefix:',errors);
    // Later contact and remeshing choices can amplify cross-target rounding.
    // Millimetre and newton scales suffice for this integration check.
    assert.ok(heightError < 0.005 && forceError < 10, 'default fall diverged');
}

function verifyFitted({trace,run,error}, scenario, temp) {
    if (error) throw Error(error);
    assert.equal(run.outcome, 'completed');
    const input = path.join(root,'scenarios/ift-drop4.v4.json');
    const output = path.join(temp,'specimen.fallcap');
    const execute = (command, args) => {
        const result = spawnSync(command, args, {cwd:root, encoding:'utf8'});
        if (result.error) throw result.error;
        assert.equal(result.status, 0, result.stderr);
        return result.stdout;
    };
    execute(exe, ['run',input,'--output',output]);
    const reference = JSON.parse(execute('python', ['-B','crates/fall-cli/verify-ift-reference.py']));
    const reader = openCapture(output, ['fall-scenario-v4']);
    try {
        reader.require('rerun');
        assert.deepEqual(reader.manifest.rerun.input, scenario);
        assert.deepEqual(reader.manifest.run, run);
        assert.equal(reader.count, 4001);
        assert.equal(trace.length, reader.count);
        assert.equal(reference.length, reader.count);
        const stats = () => ({maxHeightM:0,maxForceN:0,worstForceTimeS:0,forceRmsN:0,peakN:0,peakTimeS:0});
        const differences = {native:stats(),browser:stats()};
        const peak = reference.reduce((highest,row) => row[2] > highest[2] ? row : highest);
        for (let i=0; i<reader.count; i++) {
            const [time,y,force] = reference[i];
            const frame = reader.frame(i);
            const native = [frame.time, frame.bodies.find(b=>b.id === 'body:climber').visibleState.position[1],
                frame.bodies.find(b=>b.id === 'rope:0').forces.climberStretching];
            for (const [name, sample] of [['native',native], ['browser',trace[i]]]) {
                assert.equal(sample[0],time);
                const d = differences[name];
                d.maxHeightM = Math.max(d.maxHeightM,Math.abs(sample[1]-y));
                const forceDelta = Math.abs(sample[2]-force);
                d.forceRmsN += forceDelta**2;
                if (forceDelta > d.maxForceN) {
                    d.maxForceN = forceDelta;
                    d.worstForceTimeS = time;
                }
                if (sample[2] > d.peakN) {
                    d.peakN = sample[2];
                    d.peakTimeS = time;
                }
            }
        }
        for (const d of Object.values(differences)) d.forceRmsN = Math.sqrt(d.forceRmsN / reader.count);
        console.log('E9 peak signed tension:',peak[2],'N at',peak[0],'s. Differences over 4,001 samples:',differences);
        for (const d of Object.values(differences)) {
            // Compare peak amplitude and time separately: even a small timing
            // shift on a steep catch can give a larger same-frame difference.
            assert.ok(d.maxHeightM < 0.005, 'height differs by more than 5 mm');
            assert.ok(d.maxForceN < 0.01 * peak[2], 'same-frame tension differs by more than 1% of peak');
            assert.ok(d.forceRmsN < 0.001 * peak[2], 'RMS tension difference exceeds 0.1% of peak');
            assert.ok(Math.abs(d.peakN - peak[2]) < 0.001 * peak[2], 'peak tension differs by more than 0.1%');
            assert.ok(Math.abs(d.peakTimeS - peak[0]) <= 0.001000001, 'peak shifted by more than one sample');
        }
    } finally {reader.close();}
}

async function main() {
    const scenario = fixture(fitted ? 'ift-drop4.v4.json' : 'default-fall.v1.json');
    const bare = fixture('free-ends.v3.json',0.35);
    const files = new Map([
        ['crates/fall-cli/verify-worker-page.mjs','text/javascript'],
        ['resources/wasm/spatial-run.mjs','text/javascript'],
        ['resources/wasm/spatial-worker.mjs','text/javascript'],
        ['resources/wasm/fall_runner.wasm','application/wasm'],
    ]);
    const temp = fs.mkdtempSync(path.join(os.tmpdir(),'fall-worker-'));
    let accept, reject;
    const received = new Promise((ok,fail) => {accept=ok;reject=fail;});
    const server = http.createServer(async (req,res) => {
        const send = (type,data) => {res.writeHead(200,{'Content-Type':type});res.end(data);};
        try {
            if (req.method === 'GET') {
                if (req.url === page) return send('text/html','<!doctype html><meta charset="utf-8"><script type="module" src="./verify-worker-page.mjs"></script>');
                if (req.url === page+'scenario.json') return send('application/json',JSON.stringify(scenario));
                if (req.url === page+'free-ends.json') return send('application/json',JSON.stringify(bare));
                const file = req.url.slice(base.length);
                if (req.url.startsWith(base) && files.has(file)) return send(files.get(file),fs.readFileSync(path.join(root,file)));
            } else if (req.method === 'POST' && req.url === page+'result' &&
                req.headers.origin === 'http://127.0.0.1:'+server.address().port) {
                const chunks = [];
                let size=0;
                for await (const chunk of req) {
                    size+=chunk.length;
                    if (size>16*1024*1024) throw Error('Oversized test result');
                    chunks.push(chunk);
                }
                const result=JSON.parse(Buffer.concat(chunks).toString());
                send('text/plain','OK');
                accept(result);
                return;
            }
            res.writeHead(404).end();
        } catch (e) {res.writeHead(500).end();reject(e);}
    });
    let child, exited, timeout;
    try {
        server.listen(0,'127.0.0.1');
        await once(server,'listening');
        const url='http://127.0.0.1:'+server.address().port+page;
        child=spawn(browser,['--headless','--disable-gpu','--disable-extensions','--disable-background-networking',
            '--no-first-run','--no-default-browser-check','--user-data-dir='+path.join(temp,'profile'),url],
            {stdio:'ignore',windowsHide:true});
        exited=once(child,'exit');
        timeout=setTimeout(()=>reject(Error('Browser verification timed out')),300000);
        const report=await Promise.race([received,exited.then(([code])=>{throw Error('Browser exited early: '+code);})]);
        if (fitted) verifyFitted(report,scenario,temp);
        else verify(report,scenario,temp);
    } finally {
        clearTimeout(timeout);
        if (child?.pid && child.exitCode === null && child.signalCode === null) {
            child.kill();
            await exited;
        }
        server.close();
        server.closeAllConnections();
        fs.rmSync(temp,{recursive:true,force:true,maxRetries:8,retryDelay:200});
    }
}

main().catch(e=>{console.error(e); process.exitCode=1;});
