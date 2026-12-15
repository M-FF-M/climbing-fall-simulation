// Compare the ordinary setup preview with each engine's own release frame.
// A temporary site copy adds a test module. The app scripts are unchanged.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const http = require('node:http');
const os = require('node:os');
const path = require('node:path');
const {spawn,execFileSync} = require('node:child_process');
const {randomUUID,createHash} = require('node:crypto');
const {pathToFileURL} = require('node:url');
const {once} = require('node:events');
const {createInterface} = require('node:readline');
const {setTimeout: delay} = require('node:timers/promises');
const {openCapture,encodeCapture} = require('../../captures/codec/capture.cjs');

const host = require('./verify-host.cjs');
const root = host.root;
const replays = process.argv.includes('--replays');
const exportsTest = process.argv.includes('--exports');
const setups = process.argv.includes('--setups');
const boa = process.argv.includes('--boa-5us') ? '5' : process.argv.includes('--boa') ? '10' : '';
const controls = boa || setups || exportsTest || replays || process.argv.includes('--controls');
const fitted = boa || process.argv.includes('--fitted');
const immediate = process.argv.includes('--immediate');
const args = host.args.filter(arg => !['--controls','--fitted','--boa','--boa-5us','--replays','--exports','--setups','--immediate'].includes(arg));
const browser = args[0] ?? (process.platform === 'win32'
    ? path.join(process.env['ProgramFiles(x86)'], 'Microsoft/Edge/Application/msedge.exe') : 'chromium');
const executable = host.packaged ? host.executable : path.resolve(args[1] ?? host.executable);
const offline = host.packaged ? ['--no-proxy-server','--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1'] : [];

function points(bodies) {
    const roles = {};
    for (const {name, visibleState} of bodies) {
        const line = visibleState.segmentPositions;
        // The sling solvers draw different internal samples. The bolt and
        // both ends of each sling are physical attachment coordinates.
        const vertices = name === 'sling' ? [line[0],line.at(-1)] : line ?? [visibleState.position];
        (roles[name] ??= []).push(vertices);
    }
    return roles;
}

function compare(actual, expected) {
    assert.deepEqual(Object.keys(actual).sort(), Object.keys(expected).sort());
    let largest = 0;
    for (const [role, bodies] of Object.entries(expected)) {
        assert.equal(actual[role].length, bodies.length, role);
        for (const [i, vertices] of bodies.entries()) {
            assert.equal(actual[role][i].length, vertices.length, role);
            for (const [j, point] of vertices.entries()) {
                const other = actual[role][i][j];
                assert.equal(other.length, 3);
                const error = Math.hypot(...point.map((x, axis) => x - other[axis]));
                assert.ok(error < 1e-12, `${role} ${i} vertex ${j} differs by ${error} m`);
                largest = Math.max(largest, error);
            }
        }
    }
    return largest;
}

async function nativeFrame(base, scenario) {
    const reply = await fetch(base+'/api/v1/runs?stopAt_s=0', {
        method:'POST', headers:{'Content-Type':'application/json'}, body:JSON.stringify(scenario)
    });
    assert.equal(reply.status, 202, await reply.text());
    const job = base + reply.headers.get('location');
    for (let i=0; i<200; i++) {
        const status = await (await fetch(job)).json();
        assert.notEqual(status.state,'error',status.error);
        if (status.state === 'finished') {
            const data = await fetch(job+'/capture');
            assert.equal(data.status, 200);
            const capture = openCapture(Buffer.from(await data.arrayBuffer()));
            try {
                assert.equal(capture.count,1);
                assert.deepEqual(capture.manifest.rerun.input,scenario);
                return capture.frame(0);
            } finally { capture.close(); }
        }
        await delay(25);
    }
    throw Error('Timed out waiting for the native release');
}

// A classic script gives both file:// and the local service the same bytes,
// without relying on fetch permissions for local recordings.
function replayFixtures(temp, site) {
    const original = fs.readFileSync(path.join(host.repo,'captures/legacy-fixtures/stopped-mixed-bodies.json'));
    const legacy = JSON.parse(original);
    const output = path.join(temp,'fresh.fallcap');
    execFileSync(executable,['run',path.join(root,'scenarios/default-fall.v1.json'),
        '--output',output,'--stop-at','0.63745'],host.hostOptions(temp));
    const native = fs.readFileSync(output);
    const reference = openCapture(native);
    assert.ok(reference.groupCount>1 && reference.manifest.run.outcome==='stopped');
    const expected = Array.from({length:reference.count},(_,i) => {
        const {time,bodies} = reference.frame(i);
        return [time,bodies.map(b=>[b.id,b.visibleState.position ?? b.visibleState.segmentPositions,
            b.forces?.current,b.forces?.average,b.forces?.averageWindow])];
    });
    reference.close();
    // Same role, different IDs, changing membership and a nonzero time origin.
    const point = (id,x) => ({id,type:'point mass',name:'quickdraw',
        visibleState:{position:[x,1,0]},forces:{current:x}});
    const reordered = {result:[
        {time:2,bodies:[point('a',1),point('b',2)]},
        {time:2.1,bodies:[point('b',3),point('a',4)]},
        {time:2.4,bodies:[point('b',5)]}
    ]};
    const fixtures = {
        original:original.toString('base64'),
        converted:encodeCapture(legacy).toString('base64'),
        unsupported:encodeCapture(legacy,{requires:{playback:['future-renderer'],rerun:[]}}).toString('base64'),
        reordered:encodeCapture(reordered,{requires:{playback:[],rerun:['future-law']}}).toString('base64'),
        native:native.toString('base64'), expected,
        run:reference.manifest.run, planes:reference.manifest.scene.planes
    };
    fs.writeFileSync(path.join(site,'resources/replay-fixtures.js'),'const replayFiles = '+JSON.stringify(fixtures)+';');
}

// Give each temporary browser profile a private download folder. Read the
// actual file written by the browser through the independent Node reader.
function downloadFolder(temp,profile) {
    const folder = path.join(temp,profile,'downloads');
    const settings = path.join(temp,profile,'Default');
    fs.mkdirSync(folder,{recursive:true});
    fs.mkdirSync(settings,{recursive:true});
    fs.writeFileSync(path.join(settings,'Preferences'),JSON.stringify({
        download:{default_directory:folder,prompt_for_download:false,directory_upgrade:true}
    }));
    return folder;
}

async function checkDownload(folder,report) {
    let name;
    const suffix = setups ? '.setup.json' : '.fallcap';
    for (let i=0;i<100 && !name;i++) {
        await delay(100);
        name = fs.readdirSync(folder).find(f=>f.startsWith('climbing-fall-') && f.endsWith(suffix));
    }
    assert.ok(name,'No '+suffix+' download in the temporary browser profile');
    const bytes = fs.readFileSync(path.join(folder,name));
    if (setups) {
        assert.deepEqual(JSON.parse(bytes),report.download);
        console.log('Setup download matched the reopened JSON ('+bytes.length+' bytes).');
        return;
    }
    assert.equal(createHash('sha256').update(bytes).digest('hex'),report.digest);
    const reader = openCapture(bytes);
    try {
        assert.equal(reader.count,report.frames);
        assert.equal(reader.manifest.run.outcome,report.outcome);
        assert.equal(reader.manifest.run.lastSolverTime_s,report.end);
        for (let i=0;i<reader.count;i++) assert.equal(reader.frame(i).time,report.times[i]);
        console.log(report.outcome+' download: '+reader.count+' frames in '+reader.groupCount+
            ' groups, '+bytes.length+' bytes. SHA-256 and every sample time matched.');
    } finally {reader.close();}
}

async function main() {
    const temp = fs.mkdtempSync(path.join(os.tmpdir(),'fall-preview-'));
    const site = path.join(temp,'site');
    fs.mkdirSync(site);
    let service, edge, base, timeout;
    let accept, reject;
    let replyPath = '/result', fileRun = false;
    const nextReport = () => new Promise((ok,fail) => {accept=ok; reject=fail;});
    const receiver = http.createServer(async (req,res) => {
        if (req.method !== 'POST' || req.url !== replyPath || req.headers.origin !== (fileRun ? 'null' : base))
            return res.writeHead(403).end();
        try {
            const chunks = [];
            for await (const chunk of req) chunks.push(chunk);
            accept(JSON.parse(Buffer.concat(chunks).toString()));
            res.end();
        } catch (e) {reject(e); res.writeHead(400).end();}
    });
    try {
        receiver.listen(0,'127.0.0.1');
        await once(receiver,'listening');
        fs.cpSync(path.join(root,'resources'),path.join(site,'resources'),{recursive:true});
        const test = setups ? 'verify-setups-page.mjs' : exportsTest ? 'verify-exports-page.mjs' : replays ? 'verify-replays-page.mjs' :
            controls ? 'verify-controls-page.mjs' : 'verify-preview-page.mjs';
        fs.copyFileSync(path.join(__dirname,test),path.join(site,'resources',test));
        let html = fs.readFileSync(path.join(root,'index.html'),'utf8');
        if (replays) {
            replayFixtures(temp,site);
            html = html.replace('</head>','<script src="resources/replay-fixtures.js"></script></head>');
        }
        fs.writeFileSync(path.join(site,'index.html'),html.replace('</head>',`<script type="module" src="resources/${test}"></script></head>`));
        fs.copyFileSync(path.join(root,'main.js'),path.join(site,'main.js'));
        service = spawn(executable,['serve','--port','0','--site-dir',site],{...host.hostOptions(temp),stdio:['ignore','pipe','inherit']});
        const lines = createInterface({input:service.stdout});
        const [line] = await Promise.race([once(lines,'line'), once(service,'exit').then(() => { throw Error('Service exited early'); })]);
        base = /^Serving (http:\/\/127\.0\.0\.1:\d+)\/$/.exec(line)?.[1];
        assert.ok(base,'missing native service URL');
        const report = nextReport();
        const downloads = (exportsTest || setups) && downloadFolder(temp,'profile');
        edge = spawn(browser,['--headless','--disable-gpu','--disable-extensions','--disable-background-networking',...offline,
            '--no-first-run','--no-default-browser-check','--user-data-dir='+path.join(temp,'profile'),
            base+'/?replyPort='+receiver.address().port+(fitted ? '&fitted' : '')+(immediate ? '&immediate' : '')+(boa ? '&boa='+boa : '')],
            {stdio:'ignore',windowsHide:true});
        // The preview suite also follows the slings through two catches
        // in each engine, with native and WebAssembly runs in sequence.
        timeout = setTimeout(()=>reject(Error('Browser verification timed out')),150000);
        const result = await Promise.race([report, once(edge,'exit').then(()=>{throw Error('Browser exited early');})]);
        if (result.error) throw Error(result.error);
        if (downloads) await checkDownload(downloads,result);
        if (controls) {
            for (const line of result.checks) console.log(line);
            if (fitted && !host.packaged && !setups && !exportsTest && !replays)
                assert.deepEqual(result.fitVersions,['ift-two-catch-v2','ift-two-catch-v2']);
            // Start the test itself as a classic script. The application
            // loads its local worker bundle without a server.
            const file = path.join(site,'file-test.html');
            fs.copyFileSync(path.join(__dirname,test),path.join(site,'resources/file-test.js'));
            fs.writeFileSync(file,html.replace('</body>','<script src="resources/file-test.js"></script></body>'));
            const exited = once(edge,'exit');
            edge.kill();
            await exited;
            clearTimeout(timeout);
            fileRun = true;
            replyPath = '/result/'+randomUUID();
            const url = pathToFileURL(file);
            if (fitted) url.searchParams.set('fitted','');
            if (boa) url.searchParams.set('boa',boa);
            if (immediate) url.searchParams.set('immediate','');
            url.searchParams.set('replyPort',receiver.address().port);
            url.searchParams.set('replyPath',replyPath);
            const fileResult = nextReport();
            const fileDownloads = (exportsTest || setups) && downloadFolder(temp,'file-profile');
            edge = spawn(browser,['--headless','--disable-gpu','--disable-extensions','--disable-background-networking',...offline,
                '--no-first-run','--no-default-browser-check','--user-data-dir='+path.join(temp,'file-profile'),url.href],
                {stdio:'ignore',windowsHide:true});
            timeout = setTimeout(()=>reject(Error('Direct file playback timed out')),60000);
            const direct = await Promise.race([fileResult,once(edge,'exit').then(()=>{throw Error('File browser exited early');})]);
            if (direct.error) throw Error(direct.error);
            if (fileDownloads) {
                await checkDownload(fileDownloads,direct);
                for (const line of direct.checks) console.log(line);
                return;
            }
            assert.equal(direct.filePlayback,'passed');
            if (!host.packaged && !replays) assert.equal(direct.powerDefault,true);
            if (fitted && !host.packaged && !replays) assert.equal(direct.fitVersion,'ift-two-catch-v2');
            console.log(replays ? 'Direct file launch played the Rust capture with animation and force graphs.' :
                'Direct file launch completed '+direct.engine+' with '+direct.frames+' frames, animation and graphs.');
            return;
        }
        for (const {label,scenario,before,release,wasm} of result.cases) {
            const expected = points(before);
            let largest = 0;
            for (const frame of [release, wasm, await nativeFrame(base,scenario)]) {
                assert.equal(frame.time,0);
                largest = Math.max(largest,compare(points(frame.bodies),expected));
            }
            console.log(`${label}: ${expected.rope[0].length} rope vertices, ${scenario.rope.guides.length} draws, maximum displacement ${largest} m`);
        }
    } finally {
        clearTimeout(timeout);
        for (const child of [edge,service]) {
            if (child?.pid && child.exitCode === null && child.signalCode === null) {
                const exited = once(child,'exit');
                child.kill();
                await exited;
            }
        }
        receiver.close();
        receiver.closeAllConnections();
        fs.rmSync(temp,{recursive:true,force:true,maxRetries:8,retryDelay:200});
    }
}
main().catch(e=>{console.error(e);process.exitCode=1;});
