// Start an actual loopback server and compare its downloads with files from
// the independent CLI invocation. Only the ephemeral port printed by this
// child process is used. Each fixture and output belongs to this test.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const {execFile, spawn} = require('node:child_process');
const {once} = require('node:events');
const {createInterface} = require('node:readline');
const {setTimeout: delay} = require('node:timers/promises');
const {promisify} = require('node:util');
const {openCapture} = require('../../captures/codec/capture.cjs');

const {root,packaged,args,executable,hostOptions} = require('./verify-host.cjs');
const exe = packaged ? executable : path.resolve(args[0] ?? executable);
const source = path.join(root,'scenarios/default-fall.v1.json');
const scenario = fs.readFileSync(source);
const command = promisify(execFile);

async function check(base, temp) {
    const request = (url,options={}) => fetch(base+url,{signal:AbortSignal.timeout(30000),...options});
    const post = (body=scenario,extra={}) => ({
        method:'POST', headers:{'Content-Type':'application/json',Origin:base,...extra}, body
    });
    const start = async (query='') => {
        const reply = await request('/api/v1/runs'+query,post());
        assert.equal(reply.status,202,await reply.text());
        return reply.headers.get('location');
    };
    async function until(url,predicate) {
        const deadline = Date.now()+180000;
        let last = 0, frames = 0;
        while (Date.now()<deadline) {
            const reply = await request(url);
            assert.equal(reply.status,200);
            const status=await reply.json();
            assert.notEqual(status.state,'error',status.error);
            assert.ok(status.run.lastSolverTime_s>=last && status.frameCount>=frames,'progress must be monotone');
            if (predicate(status)) return status;
            assert.equal(status.state,'running','job finished before the requested progress was observed');
            last=status.run.lastSolverTime_s;
            frames=status.frameCount;
            await delay(25);
        }
        throw Error('Timed out waiting for '+url);
    }

    // Load the unmodified page, every local script and stylesheet it names,
    // and the G2 worker asset from the same origin as the run API.
    const page=await (await request('/')).text();
    assert.equal(page,fs.readFileSync(path.join(root,'index.html'),'utf8'));
    const urls=[...page.matchAll(/(?:src|href)="((?:resources\/[^"]+|main\.js))"/g)].map(m=>m[1]);
    for (const asset of [...urls,'resources/wasm/fall_runner.wasm','resources/wasm/fall_wasm.wasm',
        'resources/wasm/spatial-worker.mjs','resources/wasm/fit-worker.mjs','scenarios/default-fall.v1.json']) {
        const reply=await request('/'+asset);
        assert.equal(reply.status,200);
        assert.ok(Buffer.from(await reply.arrayBuffer()).equals(fs.readFileSync(path.join(root,asset))),asset);
        if (asset.endsWith('.wasm')) assert.equal(reply.headers.get('content-type'),'application/wasm');
    }
    const info = await (await request('/api/v1')).json();
    assert.equal(info.service,'fall');
    assert.deepEqual(info.scenarioVersions,[1,2,3,4,5,6]);
    // Older packaged servers supply only the spatial solver.
    if (!packaged || info.fit) {
        assert.equal(info.fit,'/api/v1/fit');
        const ratings = {impactForceKN:8.8,dynamicPercent:32,staticPercent:9.3};
        const fit = await (await request(info.fit,post(JSON.stringify(ratings)))).json();
        assert.equal(fit.status,'Matched');
        assert.equal(fit.material.exponent,1.4);
        assert.ok(Math.abs(fit.predicted.staticPercent-9.3)<1e-4);
        assert.equal((await request(info.fit,post('{}'))).status,400);
    }
    assert.equal((await request('/Cargo.toml')).status,404);
    assert.equal((await request('/fall.exe')).status,404);
    assert.equal((await request('/api/v1/runs',post('{}'))).status,400);
    assert.equal((await request('/api/v1/runs',post(scenario,{Origin:'https://example.org'}))).status,403);

    async function compare(url,status,label,stop) {
        const output=path.join(temp,label+'.fallcap');
        const args=['run',source,'--output',output];
        if (stop !== undefined) args.push('--stop-at',String(stop));
        const reply=await request(url+'/capture');
        assert.equal(reply.status,200);
        const bytes=Buffer.from(await reply.arrayBuffer());
        await command(exe,args,{...hostOptions(temp),timeout:180000});
        assert.ok(bytes.equals(fs.readFileSync(output)),label+' capture differs from fall run');
        const reader=openCapture(bytes,['fall-scenario-v1']);
        try {
            reader.require('rerun');
            assert.deepEqual(reader.manifest.rerun.input,JSON.parse(scenario));
            assert.deepEqual(reader.manifest.run,status.run);
            assert.equal(reader.count,status.frameCount);
            const last=reader.frame(reader.count-1).time;
            assert.ok(last<=status.run.lastSolverTime_s);
            console.log(`${label}: ${reader.count} identical frames, last frame ${last} s, solver ${status.run.lastSolverTime_s} s, ${bytes.length} identical bytes`);
        } finally {reader.close();}
    }

    const full=await start();
    assert.equal((await request(full+'/capture')).status,409);
    assert.equal((await request('/api/v1/runs',post())).status,409);
    const completed=await until(full,s=>s.state==='finished');
    assert.equal(completed.run.outcome,'completed');
    assert.equal(completed.frameCount,4001);
    await compare(full,completed,'completed');

    const live=await start();
    await until(live,s=>s.run.lastSolverTime_s>=0.04);
    const stop=await request(live+'/stop',{method:'POST',headers:{Origin:base}});
    assert.equal(stop.status,200);
    const stopped=await until(live,s=>s.state==='finished');
    assert.equal(stopped.run.outcome,'stopped');
    await compare(live,stopped,'live-stop',stopped.run.lastSolverTime_s);

    const fixed=await start('?stopAt_s=0.13745');
    const partial=await until(fixed,s=>s.state==='finished');
    assert.equal(partial.frameCount,138);
    await compare(fixed,partial,'specified-stop',0.13745);
    assert.equal((await request(full+'/capture',{method:'HEAD'})).status,200);
    for (let i=0; i<2; i++) {
        const release=await start('?stopAt_s=0');
        const status=await until(release,s=>s.state==='finished');
        assert.equal(status.frameCount,1);
    }
    assert.equal((await request(full)).status,404);
    assert.equal((await request(live+'/capture',{method:'HEAD'})).status,200);
}

async function main() {
    const temp=fs.mkdtempSync(path.join(os.tmpdir(),'fall-serve-'));
    // A package must find the real site even if the working directory
    // contains an unrelated index page. No --site-dir hint in that case.
    const flags=['serve','--port','0'];
    if (packaged) fs.writeFileSync(path.join(temp,'index.html'),'wrong site');
    else flags.push('--site-dir',root);
    const child=spawn(exe,flags,{...hostOptions(temp),stdio:['ignore','pipe','inherit']});
    const exited=once(child,'exit');
    const lines=createInterface({input:child.stdout});
    try {
        const [line]=await Promise.race([once(lines,'line'),exited.then(([code])=>{throw Error('Server exited: '+code);})]);
        const base=/^Serving (http:\/\/127\.0\.0\.1:\d+)\/$/.exec(line)?.[1];
        assert.ok(base,'server should report its bound loopback URL');
        await check(base,temp);
    } finally {
        lines.close();
        if (child.pid && child.exitCode===null && child.signalCode===null) {child.kill();await exited;}
        fs.rmSync(temp,{recursive:true,force:true});
    }
}

main().catch(e=>{console.error(e);process.exitCode=1;});
