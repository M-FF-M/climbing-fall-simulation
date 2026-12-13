// Resolve the UI geometry once per setup. Reuse H1's full-precision fit so
// timing and force differences cannot come from a fresh calibration.
const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert/strict');
const E = require('../../../baselines/js-sls/engine.cjs');
const work = path.join(E.root,'target','split-refinement');
const h1 = require('../uiaa-damping/release.json');
const cases = [];
fs.mkdirSync(work,{recursive:true});

function write(id,scene,duration) {
    const {mesh,material,guides} = scene.rope;
    assert.equal(scene.run.step_s,1e-5);
    assert.equal(scene.run.force_average_s,.05);
    const count=Math.round(scene.rope.rest_length_m/mesh.nominal_piece_m);
    cases.push({id,duration,model:material.model,segments:count,
        guides:guides.length,damping:material.transverse_damping_N_s});
    fs.writeFileSync(path.join(work,id+'.json'),JSON.stringify(scene));
}

function power(scene) {
    return {...scene,version:4,source:h1.source,rope:{...scene.rope,
        material:{...h1.rope.material}, guide_contact_length_m:h1.rope.guide_contact_length_m}};
}

function uiaa(seed,n,damping) {
    const preview=new E.FallSetupPreview();
    // Geometry is built with the same SLS scaffold as the power-law UI.
    const settings=E.configuration({...E.UIAA_NORM_FALL_SETUP,
        'frame-rate':40,'rope-segments':n,'rope-bend-damping':damping});
    E.seededSetup(()=>preview.prepare(settings),seed);
    const scene=power(preview.spatialScenario());
    scene.rope.material.transverse_damping_N_s=damping;
    if (n===70 && damping===.02 && (seed===11 || seed===12))
        assert.deepEqual(JSON.parse(JSON.stringify(scene)),seed===11?h1:require('../uiaa-damping/control.json'));
    write('u'+seed+'-'+n+'-'+(damping===.02?'02':'04'),scene,1.22);
}

for (const seed of [11,12,3,4,1,7,18,61793]) {
    for (const damping of [.02,.04]) uiaa(seed,70,damping);
}
for (const n of [45,90,110]) {
    uiaa(11,n,.02);
    uiaa(12,n,.04);
}
write('ift4',require('../../ift-drop4.v4.json'),1.22);
write('uiaa-sls',require('../../uiaa-fall.v1.json'),1.22);
for (const [id,file] of [['default','default-fall.v1'],['slings','staggered.v2'],
        ['no-friction','staggered-frictionless.v2']]) {
    const original=require('../../'+file+'.json');
    write(id+'-sls',original,1.4);
    write(id+'-power',power(original),1.4);
}
// Additional releases for checking the candidate after choosing its threshold.
for (const seed of [21,22,23]) {
    for (const damping of [.02,.04]) uiaa(seed,70,damping);
}
uiaa(11,140,.02);
uiaa(12,140,.04);
fs.writeFileSync(path.join(work,'cases.json'),JSON.stringify(cases,null,2)+'\n');
console.log(cases.length+' matched releases');
