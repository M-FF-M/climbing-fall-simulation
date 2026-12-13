// Optional --package DIR makes the existing checks exercise a freshly
// extracted distribution. Only the test driver needs Node or the checkout.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const args = process.argv.slice(2);
const index = args.indexOf('--package');
const packaged = index !== -1;
const repo = path.resolve(__dirname,'../..');
let root = repo;
if (packaged) {
    assert.ok(args[index+1], 'Supply the directory containing the extracted executable');
    root = path.resolve(args[index+1]);
    args.splice(index,2);
    for (const name of ['index.html','main.js','resources/globals.js','resources/wasm/browser.js',
        'resources/wasm/file-modules.js','licenses/material-symbols/README.md',
        'licenses/material-symbols/LICENSE.txt','resources/wasm/fall_runner.wasm',
        'resources/wasm/fall_wasm.wasm','scenarios/default-fall.v1.json']) {
        assert.ok(fs.statSync(path.join(root,name)).isFile(),name);
    }
}
const binary = process.platform==='win32'?'fall.exe':'fall';
const executable = path.join(packaged?root:path.join(repo,'target/release'),binary);

function hostOptions(cwd) {
    const options = {cwd,windowsHide:true};
    if (!packaged) return options;
    // Keep the installed toolchain, package cache and user profile out of
    // both fall processes. A separate machine is still needed for a clean
    // OS check, as every system DLL installed on this host remains present.
    if (process.platform==='win32') {
        const {SystemRoot, SystemDrive, ComSpec} = process.env;
        options.env = {SystemRoot,SystemDrive,ComSpec,WINDIR:SystemRoot,
            TEMP:cwd,TMP:cwd,PATH:path.join(SystemRoot,'System32')};
    } else {
        options.env = {PATH:'/usr/bin:/bin',TMPDIR:cwd};
    }
    return options;
}

module.exports = {repo,root,packaged,args,executable,hostOptions};
