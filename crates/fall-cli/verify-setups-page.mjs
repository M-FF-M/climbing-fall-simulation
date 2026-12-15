// Test-only script loaded in a temporary site and directly from a local file.
// Exercise the real Back, Reset, Download and file picker paths on one page.
let setupLayout;
const initializeSetupTest = FallSimulationLayout.prototype.setupInitializationLayout;
FallSimulationLayout.prototype.setupInitializationLayout = function (...args) {
    setupLayout = this;
    return initializeSetupTest.apply(this,args);
};

const fieldById = id => document.getElementById(id);
const formFor = id => fieldById(id).querySelector('form');
const stepOrder = SETUP_MASK_STEPS.order;
function requireSetup(ok,message) { if (!ok) throw Error(message); }
async function waitForSetup(test,message) {
    const deadline = performance.now()+20000;
    while (!test()) {
        if (performance.now()>deadline) throw Error(message);
        await new Promise(resolve=>setTimeout(resolve,15));
    }
}
function setField(id,value) {
    const input = fieldById(id);
    if (typeof value==='boolean') input.checked = value;
    else input.value = value;
    input.dispatchEvent(new Event('input',{bubbles:true}));
}
function nextStep(id) {
    formFor(id).requestSubmit();
    requireSetup(fieldById(id).querySelector('.step-body').style.display==='none','Blocked at '+id);
}
function backToStart() {
    for (const id of stepOrder.slice(1).reverse()) formFor(id).querySelector('.back-button').click();
}

// Keep one real download per temporary profile to avoid the multiple-download
// prompt. Inspect the remaining files just before their download links are made.
let latestSetup, actualDownload;
const originalDownload = SimulationStorageManager.download;
SimulationStorageManager.download = function (file,extension) {
    requireSetup(extension==='setup.json','Wrong file type');
    latestSetup = file;
    if (!actualDownload) {
        actualDownload = file;
        originalDownload.call(this,file,extension);
    }
};
async function saveSetup(id='download-setup') {
    latestSetup = null;
    fieldById(id).click();
    requireSetup(latestSetup,'Missing setup download. '+fieldById('setup-export-status')?.textContent);
    return JSON.parse(await latestSetup.text());
}

async function chooseSetup(value,invalid=false) {
    const picker = fieldById('simulation-file-loader');
    const transfer = new DataTransfer();
    transfer.items.add(new File([JSON.stringify(value)],'test.setup.json',{type:'application/json'}));
    picker.files = transfer.files;
    picker.dispatchEvent(new Event('change'));
    const error = () => fieldById('simulation-file-loader-text').textContent.startsWith('Could not open');
    const opened = () => fieldById('basic-setup').querySelector('.step-body').style.display==='block';
    await waitForSetup(()=>error() || opened(),'Picker did not finish');
    requireSetup(invalid ? error() && !opened() : opened(),fieldById('simulation-file-loader-text').textContent);
}

async function readyToFit() {
    await waitForSetup(()=>!fieldById('fit-ratings').hidden,'Manufacturer ratings did not produce a fit');
}

// A local <use> can resolve to an empty image even when the SVG has a size.
// Check the rendered symbol and the help row while its setup step is open.
function checkHelp(...ids) {
    for (const id of ids) {
        const row = fieldById(id).closest('tr').nextElementSibling;
        const icon = row.querySelector('td.small-info > svg.info-icon:first-child');
        requireSetup(row.classList.contains('additional-input-info') && row.textContent.trim() &&
            icon?.getClientRects().length && icon.getBBox().width>0,'Missing help or icon for '+id);
    }
}

async function roundTrip(model,estimate,engine,count) {
    nextStep('saved-configs');
    const ground = model!=='power-law';
    if (!ground) {
        setField('ground-level',-0.123); // Not an allowed whole-centimetre value.
        setField('ground-present',false);
        setField('ground-present',true);
        requireSetup(fieldById('ground-level').checkValidity(),'Hidden invalid level survived switching off');
    }
    setField('ground-level',-0.45);
    setField('ground-present',ground);
    requireSetup(fieldById('ground-level').disabled===!ground &&
        [...document.querySelectorAll('.ground-setting')].every(row=>row.hidden===!ground),
        'Inactive ground controls or help still visible');
    setField('draw-number',count);
    setField('climber-height',6.75);
    setField('last-draw-height',5.35);
    setField('fixed-anchor',count===0);
    if (count) {
        setField('last-draw-height',-0.55);
        requireSetup(fieldById('last-draw-height').checkValidity()===!ground,'Unexpected last draw limit');
        setField('last-draw-height',5.35);
        setField('belayer-fixed',true);
        setField('fixed-anchor',true);
        requireSetup(!fieldById('belayer-fixed').checked,'Fixed rope retained a tether');
        setField('belayer-fixed',true);
        requireSetup(!fieldById('fixed-anchor').checked,'Tether retained a fixed rope');
    }
    nextStep('basic-setup');
    setField('draw-slings',count>0);
    if (count) {
        setField('draw-0-height',-0.55);
        requireSetup(fieldById('draw-0-height').checkValidity()===!ground,'Unexpected quickdraw bolt limit');
        if (ground) {
            const {fall} = setupLayout.setupPreview.view.simulation;
            const low = fall.route[1].pos;
            const length = fieldById('draw-0-sling-length').valueAsNumber;
            const bolt = fall.physicsWorld.capturedBodies.find(b=>b.name==='bolt').pos;
            requireSetup(Math.abs(low.y+0.45)<1e-12 && Math.abs(bolt.minus(low).norm()-length)<1e-10,
                'Invalid low draw preview');
        }
        setField('draw-0-height',1.73);
        setField('draw-1-sideways',-0.64);
        setField('draw-0-sling-length',0.15);
        setField('draw-1-sling-length',0.36);
        setField('draw-slings',false);
        requireSetup(fieldById('draw-0-sling-length').disabled,'Inactive length still enabled');
        setField('draw-slings',true);
    }
    nextStep('draw-setup');
    if (count) setField('draw-0-wall-distance',0.26);
    if (count) {
        checkHelp('belayer-bolt-height','belayer-bolt-sideways','belayer-sling-length');
        setField('belayer-bolt-height',-0.55);
        requireSetup(fieldById('belayer-bolt-height').checkValidity()===!ground,'Unexpected belayer bolt limit');
        if (ground) requireSetup(!setupLayout.setupPreview.input.belayerSling,'Preview retained a buried tether');
        setField('belayer-bolt-height',0.07);
        setField('belayer-bolt-sideways',0.18);
        setField('belayer-sling-length',0.25);
        requireSetup(!formFor('distance-setup').checkValidity() &&
            fieldById('belayer-span').textContent.includes('at least'),'Unreachable bolt allowed');
        setField('belayer-sling-length',0.67);
    }
    nextStep('distance-setup');
    setField('rope-model',model);
    checkHelp('rope-model');
    if (model==='sls') checkHelp('change-elasticity-setup');
    else requireSetup(fieldById('sls-estimate-help').hidden,'SLS help on another model');
    if (model==='sls' && (fieldById('change-elasticity-setup').ariaExpanded==='true')!==estimate)
        fieldById('change-elasticity-setup').click();
    const rated = model==='power-law' || estimate;
    if (rated) {
        setField('impact-force',estimate ? 8.4 : 8.8);
        setField('dynamic-elongation',estimate ? 34 : 32);
        setField('static-elongation',estimate ? 6.3 : 9.3);
    } else setField('elasticity-constant',0.092);
    if (model==='power-law') await readyToFit();
    const compliance = fieldById('elasticity-constant').value;
    nextStep('rope-setup');
    setField('rope-segments',91);
    nextStep('physics-setup');
    await waitForSetup(()=>!fieldById('simulation-engine').querySelector('[value="'+engine+'"]').disabled,
        'Unavailable test engine '+engine);
    setField('simulation-engine',engine);
    setField('frame-rate',127);
    setField('simulation-duration',1.3);
    checkHelp('simulation-engine','download-setup');
    const before = await saveSetup();
    const settings = before.settings;
    requireSetup(before.format==='fall-setup' && before.version===2 && !before.result &&
        !('rope-fit' in settings) && !before.rerun,'Leaked simulation data');
    requireSetup(settings['rope-model']===model && settings['simulation-engine']===engine &&
        settings['frame-rate']===127 && settings['simulation-duration']===1.3,'Lost unsubmitted controls');
    requireSetup(('impact-force' in settings)===rated && ('elasticity-constant' in settings)!==rated,'Wrong rope fields');
    requireSetup(settings['ground-present']===ground && settings['ground-level']===-0.45,'Lost ground settings');
    const release = setupLayout.setupPreview.input.climberPosition;
    const fit = setupLayout.setupMaskSettings['rope-fit'];
    backToStart();
    // Leave conflicting values and stale rows behind for the loader to replace.
    setField('climber-height',4);
    setField('ground-present',!ground);
    setField('ground-level',0);
    setField('rope-model',model==='linear' ? 'sls' : 'linear');
    await chooseSetup(before);
    requireSetup(fieldById('ground-present').checked===ground &&
        fieldById('ground-level').valueAsNumber===-0.45 && fieldById('ground-level').disabled===!ground &&
        setupLayout.setupPreview.input.groundLevel===(ground ? -0.45 : null),'Wrong ground after import');
    requireSetup(!setupLayout.inSimResLayout && fieldById('climber-height').valueAsNumber===6.75 &&
        setupLayout.setupPreview.input.climberPosition[0]!==release[0],'Wrong preview or reused offsets');
    nextStep('basic-setup');
    if (count) requireSetup(fieldById('draw-0-height').valueAsNumber===1.73 &&
        fieldById('draw-1-sideways').valueAsNumber===-0.64,'Lost draw geometry');
    else requireSetup(!fieldById('draw-0-height'),'Stale draw row');
    if (count) {
        setField('draw-0-sling-length',0.44);
        formFor('draw-setup').reset();
        await waitForSetup(()=>fieldById('draw-0-sling-length').valueAsNumber===0.15,'Wrong reset length');
        requireSetup(fieldById('draw-1-sling-length').valueAsNumber===0.36,'Lost second sling length');
        const old = {...settings,'belayer-fixed':false};
        for (const id of BELAYER_MOUNT_INPUTS) delete old[id];
        for (const key of Object.keys(old)) if (key.endsWith('-sling-length')) delete old[key];
        delete old['settle-rope'];
        const migrated = FallSetupFile.read({...before,version:1,settings:old});
        requireSetup(migrated['draw-1-sling-length']===0.2 && !migrated['settle-rope'],
            'Old sling length or immediate release missing');
    }
    nextStep('draw-setup');
    if (count) {
        const mount = setupLayout.setupPreview.input.belayerSling;
        requireSetup(mount.length===0.67 && mount.boltPosition[2]===0.18,'Lost tether controls');
    }
    nextStep('distance-setup');
    if (model==='power-law') await readyToFit();
    else requireSetup(fieldById('elasticity-constant').value===compliance,'Wrong direct or estimated SLS value');
    requireSetup(fieldById('impact-force').disabled!==rated,'Wrong rating controls');
    nextStep('rope-setup');
    if (fit) {
        const fresh = setupLayout.setupMaskSettings['rope-fit'];
        requireSetup(fresh!==fit && JSON.stringify(fresh.material)===JSON.stringify(fit.material),'Stale or changed fit');
        if (fit.calibrationVersion==='ift-two-catch-v2')
            requireSetup(fresh.material.exponent===1.40 && fresh.status==='Matched','Lost alternative power on import');
    }
    nextStep('physics-setup');
    requireSetup(JSON.stringify(await saveSetup())===JSON.stringify(before),'Round trip changed '+model);
    backToStart();
    return before;
}

function checkBoltDisplay() {
    const snapshot = setupLayout.snapshots.at(-1);
    const bolts = snapshot.bodies.filter(b => b.name==='bolt');
    const graph = setupLayout.graphCanvases.find(g => g.graphType==='forces');
    const rows = [...document.querySelectorAll('.bolt-statistic')];
    requireSetup(rows.length===4 && bolts.length===4,'Missing bolt rows');
    for (const [i,bolt] of bolts.entries()) {
        const trace = graph.graphById.get(bolt.id);
        const label = i===3 ? 'belayer bolt' : 'bolt '+(i+1);
        requireSetup(trace.name.startsWith(label) && trace.lines.join()==='average' &&
            rows[i].textContent.includes(label) && rows[i].textContent.includes('ms'),'Wrong bolt label or mean');
        requireSetup(trace.coordinates[0].at(-1)[1]===bolt.forces.average,'Wrong bolt force');
    }
    // Native captures pair a sling ID with a bolt ID. Older files may
    // supply only the sling load, or have no slings at all.
    const bolt = {...bolts[0],id:'bolt:0'};
    const sling = {...bolt,name:'sling',id:'sling:0',forces:{current:12}};
    const container = document.createElement('div');
    for (const [bodies,id] of [[[bolt,sling],bolt.id],[[{...bolt,forces:undefined},sling],sling.id]]) {
        const plot = new GraphCanvas(container,[{time:0,bodies}]);
        requireSetup(plot.graphs.length===1 && plot.graphById.has(id),'Duplicate or missing legacy sling');
        plot.destroy();
    }
    updateResultStatistics({bodies:[]});
    requireSetup(!document.querySelector('.bolt-statistic'),'Stale bolt rows');
    updateResultStatistics(snapshot);
}

async function exerciseSetups() {
    await waitForSetup(()=>setupLayout?.setupPreview,'No setup screen');
    const local = location.protocol==='file:';
    requireSetup(!!globalThis.fallFileModules===local,'File workers should only load on direct launch');
    const checks = [];
    await roundTrip('power-law',false,'wasm',3);
    await roundTrip('linear',false,'javascript',0);
    if (!local) await roundTrip('sls',false,'native',3);
    checks.push('Power-law refit without ground, linear rope with zero draws and ground controls round-tripped.');
    const estimated = await roundTrip('sls',true,'javascript',3);
    const old = setupLayout.setupPreview;
    setField('climber-height',7.23);
    for (const invalid of [{version:99}, {settings:{...estimated.settings,'draw-number':1000000}},
        {settings:{...estimated.settings,'fixed-anchor':true}},
        {settings:{...estimated.settings,'draw-1-sling-length':0}},
        {settings:{...estimated.settings,'draw-1-sideways':27}}, {settings:{...estimated.settings,'rope-fit':{}}}]) {
        await chooseSetup({...estimated,...invalid},true);
        requireSetup(fieldById('climber-height').valueAsNumber===7.23 && setupLayout.setupPreview===old,
            'Invalid setup overwrote edits');
    }
    if (local) estimated.settings['simulation-engine']='native';
    await chooseSetup(estimated);
    if (local) requireSetup(fieldById('setup-import-status').textContent.includes('JavaScript'),
        'Missing engine fallback notice');
    setField('last-draw-height',5.47);
    nextStep('basic-setup');
    requireSetup(fieldById('draw-2-height').valueAsNumber===5.47,'Last height still taken from file');
    setField('draw-0-height',1.93);
    nextStep('draw-setup');
    formFor('distance-setup').querySelector('.back-button').click();
    nextStep('draw-setup');
    requireSetup(fieldById('draw-0-height').valueAsNumber===1.93,'Back erased an edit');
    nextStep('distance-setup');
    fieldById('change-elasticity-setup').click();
    formFor('rope-setup').reset();
    await waitForSetup(()=>!fieldById('impact-force').disabled,'Reset lost SLS estimate mode');
    nextStep('rope-setup');
    nextStep('physics-setup');
    const edited = await saveSetup();
    requireSetup(edited.settings['simulation-engine']==='javascript' && edited.settings['impact-force']===8.4,
        'Wrong engine or ratings after Reset');
    formFor('simulation-start').requestSubmit();
    await waitForSetup(()=>setupLayout.inSimResLayout,'Loaded setup could not run');
    checkBoltDisplay();
    requireSetup(JSON.stringify(await saveSetup('download-run-setup'))===JSON.stringify(edited),
        'Post-run setup differs from original inputs');
    checks.push('Estimated SLS, rejected imports, editing, Reset, Back and post-run export passed'+
        (local ? ' with unavailable-engine handling on file://.' : '.'));
    return {checks,download:JSON.parse(await actualDownload.text())};
}

window.addEventListener('load',async () => {
    let report;
    try {report=await exerciseSetups();} catch (error) {report={error:error.stack};}
    const params = new URL(location.href).searchParams;
    await fetch('http://127.0.0.1:'+params.get('replyPort')+(params.get('replyPath') ?? '/result'),
        {method:'POST',mode:'no-cors',body:JSON.stringify(report)});
});
