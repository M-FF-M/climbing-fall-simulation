// Stage the actual static project path and the local service, without
// publishing, modifying the live site or reusing an existing browser profile.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const http = require('node:http');
const os = require('node:os');
const path = require('node:path');
const {spawn,execFileSync} = require('node:child_process');
const {once} = require('node:events');
const {createInterface} = require('node:readline');
const {createHash,randomUUID} = require('node:crypto');

const root = path.resolve(__dirname,'../..');
const prefix = '/climbing-fall-simulation/';
const browser = process.argv[2] ?? (process.platform==='win32' ?
    path.join(process.env['ProgramFiles(x86)'],'Microsoft/Edge/Application/msedge.exe') : 'chromium');
const exe = name => path.join(root,'target/release',name+(process.platform==='win32'?'.exe':''));
const temp = fs.mkdtempSync(path.join(os.tmpdir(),'fall-benchmark-'));
const site = path.join(temp,'site');
const mime = {'.js':'text/javascript','.mjs':'text/javascript','.css':'text/css',
    '.wasm':'application/wasm','.html':'text/html','.svg':'image/svg+xml','.png':'image/png'};

// A timestamp before assembling the worker message separates JSON decoding
// and worker-local computation from round-trip delivery and scheduling.
function stage() {
    fs.mkdirSync(site);
    fs.cpSync(path.join(root,'resources'),path.join(site,'resources'),{recursive:true});
    fs.copyFileSync(path.join(root,'main.js'),path.join(site,'main.js'));
    fs.copyFileSync(path.join(__dirname,'verify-performance-page.mjs'),path.join(site,'resources/verify-performance-page.mjs'));
    fs.copyFileSync(path.join(root,'target/wasm32-unknown-unknown/release/examples/bench_steps.wasm'),
        path.join(site,'resources/bench_steps.wasm'));
    const html = fs.readFileSync(path.join(root,'index.html'),'utf8');
    assert.doesNotMatch(html,/<(?:script|link|img)[^>]*(?:src|href)="(?:https?:)?\/\//i);
    fs.writeFileSync(path.join(site,'index.html'),html.replace('</head>',
        '<script type="module" src="resources/verify-performance-page.mjs"></script></head>'));
    const worker = path.join(site,'resources/wasm/spatial-worker.mjs');
    const code = fs.readFileSync(worker,'utf8')
        .replace('let length;', 'const started = performance.now(); let length;')
        .replace('const bytes = new Uint8Array(wasm.memory.buffer, wasm.fall_reply_ptr()',
            'const decode = performance.now(); const bytes = new Uint8Array(wasm.memory.buffer, wasm.fall_reply_ptr()')
        .replace('self.postMessage(reply);',
            'reply.decodeMs = performance.now()-decode; reply.workerMs = performance.now()-started; self.postMessage(reply);');
    assert.match(code,/const decode = performance.now/);
    fs.writeFileSync(worker,code);
}

let reply;
const misses = [];
const server = http.createServer(async (req,res) => {
    if (req.method==='POST' && req.url===reply?.path && req.headers.origin===reply.origin) {
        try {
            const chunks = [];
            for await (const chunk of req) chunks.push(chunk);
            reply.accept(JSON.parse(Buffer.concat(chunks).toString()));
            res.end();
        } catch (e) { reply.reject(e); res.writeHead(400).end(); }
        return;
    }
    const url = new URL(req.url,'http://localhost').pathname;
    const relative = url.slice(prefix.length) || 'index.html';
    const file = path.resolve(site,relative);
    const type = mime[path.extname(file)];
    if (req.method==='GET' && url.startsWith(prefix) && file.startsWith(site+path.sep) &&
            type && fs.existsSync(file) && fs.statSync(file).isFile()) {
        res.writeHead(200,{'Content-Type':type});
        fs.createReadStream(file).pipe(res);
    } else {
        misses.push(url);
        res.writeHead(404).end();
    }
});

async function stop(child) {
    if (!child?.pid || child.exitCode!==null || child.signalCode!==null) return;
    const exit = once(child,'exit');
    child.kill();
    await exit;
}

async function visit(engine,url) {
    const report = new Promise((accept,reject)=>{
        reply = {accept,reject,path:'/result/'+randomUUID(),origin:new URL(url).origin};
    });
    const target = new URL(url);
    target.searchParams.set('engine',engine);
    target.searchParams.set('reply','http://127.0.0.1:'+server.address().port+reply.path);
    // Only loopback addresses resolve. A separate local hostname exercises
    // the static branch without advertising or probing the native service.
    const child = spawn(browser,['--headless','--disable-gpu','--disable-extensions','--disable-background-networking',
        '--no-first-run','--no-default-browser-check','--no-proxy-server','--window-size=1440,1000',
        '--host-resolver-rules=MAP pages.localhost 127.0.0.1, MAP * ~NOTFOUND, EXCLUDE 127.0.0.1',
        '--user-data-dir='+path.join(temp,randomUUID()),target.href],{stdio:'ignore',windowsHide:true});
    const timer = setTimeout(()=>reply.reject(Error(engine+' timeout, missing assets '+misses)),240000);
    try {
        const data = await Promise.race([report,once(child,'exit').then(()=>{throw Error('Browser exited early');})]);
        if (data.error) throw Error(data.error);
        assert.equal(data.engine,engine);
        assert.deepEqual(misses,[]);
        if (engine==='wasm') assert.ok(data.batches>0);
        if (engine!=='javascript') assert.ok(data.decodeMs>=0 && data.deliveryMs>=0);
        return data;
    } finally {
        clearTimeout(timer);
        await stop(child);
    }
}

function timeNative(data) {
    const lines = execFileSync(exe('examples/bench_steps'),[],{
        input:JSON.stringify(data.scenario),encoding:'utf8',timeout:240000,windowsHide:true
    }).trim().split(/\r?\n/);
    assert.equal(lines.length,5);
    const [batchMs,frames] = lines.pop().split(' ').map(Number);
    assert.equal(frames,data.frames);
    data.batchMs = batchMs;
    data.stepsMs = lines.map(line=>{
        const [ms,y] = line.split(' ').map(Number);
        assert.ok(Math.abs(y-data.height)<1e-8,'Native benchmark and recorded solver heights differ');
        return ms;
    });
}

const median = values => values.sort((a,b)=>a-b)[Math.floor(values.length/2)];
const engines = ['javascript','wasm','native'];
function summarize(runs) {
    const rows = engines.map(engine=>{
        const group = runs.filter(r=>r.engine===engine);
        const row = {engine,solverMs:median(group.flatMap(r=>r.stepsMs.slice(1)))};
        for (const key of ['batchMs','toPlaybackMs','deliveryMs','decodeMs','setupMs'])
            if (key in group[0]) row[key] = median(group.map(r=>r[key]));
        row.drawMs = median(group.flatMap(r=>r.drawMs.slice(1)));
        return row;
    });
    for (const row of rows) row.relativeToJS = rows[0].solverMs/row.solverMs;
    return rows;
}

async function main() {
    let service;
    try {
        stage();
        server.listen(0,'127.0.0.1');
        await once(server,'listening');
        const pages = 'http://pages.localhost:'+server.address().port+prefix;
        service = spawn(exe('fall'),['serve','--port','0','--site-dir',site],
            {stdio:['ignore','pipe','inherit'],windowsHide:true});
        const [line] = await once(createInterface({input:service.stdout}),'line');
        const native = /^Serving (http:\/\/127\.0\.0\.1:\d+\/)$/.exec(line)?.[1];
        assert.ok(native);
        const runs = [];
        const source = 'scenarios/default-fall.v1.json';
        const reference = JSON.parse(fs.readFileSync(path.join(root,source)));
        delete reference.source;
        reference.id = 'ui-fall';
        reference.run.duration_s = 1.4;
        reference.run.capture_interval_s = 0.005;
        // Rotate which engine goes first. Use a new profile for every UI
        // trial, and time the direct solver only after the UI has finished.
        for (let round=0;round<3;round++) {
            for (let index=0;index<3;index++) {
                const engine = engines[(round+index)%3];
                console.log('Round '+(round+1)+' checking '+engine);
                const data = await visit(engine,engine==='native'?native:pages);
                assert.deepEqual(data.scenario,reference,'Release differs from the original SLS archive');
                if (engine==='native') timeNative(data);
                delete data.scenario;
                console.log(JSON.stringify(data));
                runs.push(data);
            }
        }
        const medians = summarize(runs);
        const report = {cpu:os.cpus()[0].model,os:os.platform()+' '+os.release()+' '+os.arch(),
            node:process.version,source,id:reference.id,run:reference.run,
            scenarioSHA256:createHash('sha256').update(JSON.stringify(reference)).digest('hex'),
            medians,runs};
        const output = path.join(root,'target/benchmark.json');
        fs.writeFileSync(output,JSON.stringify(report,null,2)+'\n');
        console.table(medians);
        console.log('Saved input reference and timing samples to '+output);
    } finally {
        await stop(service);
        server.close();
        server.closeAllConnections();
        fs.rmSync(temp,{recursive:true,force:true,maxRetries:8,retryDelay:200});
    }
}
main().catch(e=>{console.error(e);process.exitCode=1;});
