// One fresh Node process per measurement so high-water memory from encoding,
// correctness checks or an earlier format does not contaminate the decode test.
const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert/strict');
const {GROUP, collect} = require('./columns.cjs');
const {open, gzip, writeCandidates} = require('./formats.cjs');

const candidates = ['columns', 'indexedJson', 'binary'];
const [action, directory, format] = process.argv.slice(2);
const source = () => JSON.parse(fs.readFileSync(path.join(directory, 'source.json'), 'utf8'));
const now = () => process.hrtime.bigint();
const elapsed = start => Number(now()-start)/1e6;

function prepare() {
  const bytes = fs.readFileSync(path.join(directory, 'source.json'));
  fs.writeFileSync(path.join(directory, 'legacy'), gzip(bytes));
  const saved = JSON.parse(bytes.toString('utf8'));
  const table = collect(saved);
  const raw = writeCandidates(directory, table);
  raw.legacy = bytes.length;
  const sizes = {};
  for (const [name, rawBytes] of Object.entries(raw)) {
    sizes[name] = {raw_bytes: rawBytes, compressed_bytes: fs.statSync(path.join(directory, name)).size};
  }
  return {frames: saved.result.length, constant_fields: table.meta.columns.length-table.dynamic.length,
    varying_fields: table.dynamic.length, sizes};
}

function verify() {
  const {result, ...envelope} = source();
  for (const name of ['legacy', ...candidates]) {
    const r = open(path.join(directory, name), name);
    assert.deepStrictEqual(r.envelope, envelope);
    assert.equal(r.count, result.length);
    for (let i=0; i<result.length; i++) {
      // Check the whole frame: every scalar, array boundary, optional key and
      // object order, including the exact contents of any quoted legacy body.
      assert.deepStrictEqual(r.frame(i, true), result[i], name+' frame '+i);
      if (result[i].bodies.some(body => typeof body === 'string') && name !== 'legacy') {
        const normalized = result[i].bodies.map(b => typeof b === 'string' ? JSON.parse(b) : b);
        assert.deepStrictEqual(r.frame(i).bodies, normalized);
      }
    }
    r.close();
  }
  return {verified_frames_per_format: result.length};
}

function use(frame) {
  const xyz = frame.bodies.at(-1).visibleState.segmentPositions;
  return frame.time + xyz.length + xyz.at(-1)[1];
}

function measure() {
  const filename = path.join(directory, format);
  const start = now();
  const r = open(filename, format);
  if (action === 'full') {
    const frames = Array.from({length: r.count}, (_, i) => r.frame(i));
    const full_ms = elapsed(start);
    const rss_KiB = process.resourceUsage().maxRSS;
    const checksum = use(frames[0])+use(frames.at(-1));
    r.close();
    return {full_ms, rss_KiB, checksum};
  }
  let index = Math.floor(r.count/2);
  let checksum = use(r.frame(index));
  const open_midpoint_ms = elapsed(start);
  const seek = [];
  let seed = 1937;
  for (let i=0; i<64; i++) {
    seed = (Math.imul(1664525, seed)+1013904223) >>> 0;
    let next = Math.floor((seed/2**32)*r.count);
    if (Math.floor(next/GROUP) === Math.floor(index/GROUP)) next = (next+GROUP)%r.count;
    const clock = now();
    checksum += use(r.frame(next));
    seek.push(elapsed(clock));
    index = next;
  }
  const rss_KiB = process.resourceUsage().maxRSS;
  r.close();
  seek.sort((a,b) => a-b);
  return {open_midpoint_ms, seek_median_ms: (seek[31]+seek[32])/2,
    seek_p95_ms: seek[Math.ceil(.95*seek.length)-1], rss_KiB, checksum};
}

function compatibility() {
  const original = source(), future = structuredClone(original);
  const torque = 'future.rope-torque.v1', failure = 'future.sling-failure.v1', law = 'future.axial-law.v1';
  // Two samples, including measured zero; the last sample is absent.
  future.result[0].bodies.at(-1).forces.torque = .375;
  future.result[1].bodies.at(-1).forces.torque = -0;
  const table = collect(future);
  const d = table.meta.columns.find(c => c.path.join('.') === 'forces.torque');
  Object.assign(d, {feature: torque, unit: 'N m'});
  table.meta.extensions = {[torque]: {axis: 'local tangent'}};
  table.meta.requires.rerun.push(law);
  const out = path.join(directory, 'future');
  fs.mkdirSync(out, {recursive: true});
  writeCandidates(out, table);
  for (const name of candidates) {
    const file = path.join(out, name);
    const old = open(file, name);
    assert.throws(() => old.require('rerun'), /Unsupported rerun: future.axial-law/);
    for (let i=0; i<original.result.length; i++) assert.deepStrictEqual(old.frame(i, true), original.result[i]);
    old.meta.envelope.name = 'Edited by a reader without the torque feature';
    old.saveAs(file+'.resaved');
    old.close();
    if (name !== 'columns') {
      // The rename changes the manifest length. Directory entries and all
      // compressed blocks, including the unknown column, must survive verbatim.
      const afterManifest = f => {
        const bytes = fs.readFileSync(f);
        return bytes.subarray(8+bytes.readUInt32LE(4));
      };
      assert.deepStrictEqual(afterManifest(file+'.resaved'), afterManifest(file));
    }

    const aware = open(file+'.resaved', name, new Set([torque, law]));
    aware.require('rerun'); // capability gate only; the fixture supplies no resolved release
    assert.equal(aware.envelope.name, 'Edited by a reader without the torque feature');
    assert.deepStrictEqual(aware.meta.extensions, table.meta.extensions);
    assert.deepStrictEqual(aware.meta.columns.find(c=>c.feature===torque), d);
    for (let i=0; i<future.result.length; i++) assert.deepStrictEqual(aware.frame(i, true), future.result[i]);
    aware.meta.requires.playback.push(failure);
    aware.saveAs(file+'.required');
    aware.close();
    const unaware = open(file+'.required', name);
    assert.throws(() => unaware.frame(0), /Unsupported playback: future.sling-failure/);
    unaware.close();
    const updated = open(file+'.required', name, new Set([failure, torque]));
    assert.deepStrictEqual(updated.frame(0), future.result[0]);
    updated.close();
  }
  return {cases: ['optional sparse torque retained through rename', 'unknown required playback feature reported',
                  'unknown rerun model allows playback and blocks rerun'], passed: candidates};
}

const tasks = {prepare, verify, full: measure, seek: measure, compatibility};
console.log(JSON.stringify(tasks[action]()));
