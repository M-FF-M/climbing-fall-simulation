// Run from any directory with Node 18.18+. --write-fixture refreshes only the
// small checked-in reference file, using its untouched JSON source.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const {gunzipSync, gzipSync} = require('node:zlib');
const {openCapture, encodeCapture} = require('./capture.cjs');

// A local HTML file cannot fetch the Rust writer's JSON dictionary. Keep
// the classic script it loads synchronized with that single source.
const script = path.join(__dirname, '../../resources/capture-quantities.js');
const dictionary = fs.readFileSync(path.join(__dirname, 'quantities.json'), 'utf8').trim().replaceAll('\r\n','\n');
const generated = '// Generated from captures/codec/quantities.json by verify.cjs --write-quantities.\n' +
  'const FallCaptureQuantities = ' + dictionary + ';\n';
if (process.argv.includes('--write-quantities')) fs.writeFileSync(script, generated);
assert.equal(fs.readFileSync(script, 'utf8').replaceAll('\r\n','\n'), generated,
  'Refresh the site dictionary with node captures/codec/verify.cjs --write-quantities');

const original = JSON.parse(fs.readFileSync(path.join(__dirname, '../legacy-fixtures/stopped-mixed-bodies.json')));
const reference = path.join(__dirname, 'fixtures/stopped-mixed-bodies.fallcap');
const {result, ...envelope} = original;
const fresh = encodeCapture(original);
if (process.argv[2] === '--write-fixture') {
  fs.mkdirSync(path.dirname(reference), {recursive: true});
  fs.writeFileSync(reference, fresh);
}
for (const source of [reference, fresh]) {
  const reader = openCapture(source);
  try {
    assert.deepEqual(reader.manifest.envelope, envelope);
    assert.equal(reader.count, 3);
    assert.equal(reader.groupCount, 1);
    assert.throws(() => reader.require('rerun'), /No resolved rerun/);
    assert.deepEqual(reader.manifest.scene.events, []);
    for (const [i, frame] of result.entries()) {
      assert.deepEqual(reader.frame(i, true), frame);
      const bodies = frame.bodies.map(b => typeof b === 'string' ? JSON.parse(b) : b);
      assert.deepEqual(reader.frameAtTime(frame.time), {...frame, bodies});
    }
    const middle = reader.frame(1);
    assert.equal(middle.bodies[0].visibleState.color, '#4080c080');
    assert.equal(Object.hasOwn(middle.bodies[0],'speed'), false);
    assert.equal(middle.bodies.at(-1).visibleState.thickness, 0.045);
    assert.equal(reader.frameAtTime(0.019).time, 0.010);
    assert.equal(reader.frameAtTime(100).time, 0.020);
    assert.throws(() => reader.frame(3), RangeError);
  } finally { reader.close(); }
}

// Exact event timestamps, a changing mesh and two attachments across a break.
// The two events deliberately share one solver timestamp between saved frames.
const line = (id, xs) => ({id, type:'rope', name:id, visibleState:{segmentPositions: xs.map(x => [x,0,0])}});
const point = id => ({id, type:'point mass', name:id, visibleState:{position:[0,0,0]}});
const sample = (time, lines) => ({time, bodies:[point('bolt'),point('eye'),...lines]});
const saved = {result:[
  sample(-0,[line('sling',[0,0.5,1])]), sample(0.01,[line('sling',[0,0.3,0.7,1])]),
  sample(0.02,[line('left',[0,0.4]),line('right',[0.6,1])]),
  sample(0.031,[line('right',[0.7,1]),line('left',[0,0.3])]),
  sample(0.05,[line('right',[0.8,1]),line('left',[0,0.2])])
]};
saved.result[0].bodies[0].torque = -0;
saved.result[1].bodies[0].torque = 0.375;
const at = 0.015;
const events = [{time:at,type:'sling.break',id:'sling'}, {time:at,type:'load.release',id:'bolt'}];
const scene = {events, lifetimes:[{id:'sling',end:at},{id:'left',start:at},{id:'right',start:at}],
  attachments:[
    {id:'bolt-tie',from:['bolt','pin'],to:['sling','start'],end:at},
    {id:'bolt-tie',from:['bolt','pin'],to:['left','start'],start:at},
    {id:'eye-tie',from:['eye','pin'],to:['sling','end'],end:at},
    {id:'eye-tie',from:['eye','pin'],to:['right','end'],start:at}
  ]};
// A transient marker exists only between frames. Its solver history still
// has an identity, without adding a fake body to either adjacent picture.
scene.lifetimes.push({id:'marker',start:0.012,end:0.013});
const feature = 'test.torque.v1';
const options = {groupFrames:2, scene, channels:[{owner:'bolt',path:['torque'],quantity:feature,feature,
  definition:{unit:'N m', shape:'scalar', meaning:'Torque around bolt axis', clock:'frame'}}],
  requires:{playback:[],rerun:['test.failure.v1']}, extensions:{[feature]:{axis:'bolt'}}};
const future = encodeCapture(saved, options);
const reads = [];
const older = openCapture({size:future.length, read(start,size) {
  reads.push(start);
  return future.subarray(start,start+size);
}});
assert.equal(older.groupCount, 3);
const directoryStart = data => 20 + data.readUInt32LE(12);
const firstPayload = directoryStart(future)+3*32;
const secondPayload = firstPayload+future.readUInt32LE(directoryStart(future)+24);
assert.deepEqual(older.frameAtTime(0.025), saved.result[2]);
assert.deepEqual(reads.filter(start => start >= firstPayload), [secondPayload]);
assert.deepEqual(older.frame(3), saved.result[3]); // reordered bodies in same cached group
assert.deepEqual(older.manifest.scene.events, events);
assert.ok(older.manifest.ids.includes('marker'));
assert.deepEqual(older.attachmentsAt(at).map(link => link.to[0]), ['left','right']);
assert.deepEqual(older.attachmentsAt(0.014).map(link => link.to[0]), ['sling','sling']);
assert.equal(Object.hasOwn(older.frame(0).bodies[0],'torque'), false);
assert.throws(() => older.require('rerun'), /test.failure.v1/);
const renamed = older.renamed('review');
older.close();
assert.deepEqual(renamed.subarray(directoryStart(renamed)), future.subarray(directoryStart(future)));
const aware = openCapture(renamed,[feature]);
assert.deepEqual(aware.manifest.extensions, options.extensions);
assert.equal(aware.manifest.envelope.name,'review');
for (const [i, frame] of saved.result.entries()) assert.deepEqual(aware.frame(i),frame);
aware.close();
const required = encodeCapture(saved,{...options,requires:{playback:['test.geometry.v2'],rerun:[]}});
assert.throws(() => openCapture(required).frame(0), /Unsupported playback: test.geometry.v2/);

// A newer minor version may use an opaque encoding for an optional channel.
// The old reader must skip it without trying to interpret its field bytes.
const nextMeta = JSON.parse(future.subarray(20,directoryStart(future)));
nextMeta.columns.find(d => d.feature === feature).kind = 'future-encoding';
nextMeta.extensions[feature].instrument = 'later producer';
const nextJson = Buffer.from(JSON.stringify(nextMeta));
const prefix = Buffer.from(future.subarray(0,20));
prefix.writeUInt16LE(1,10);
prefix.writeUInt32LE(nextJson.length,12);
const newerMinor = Buffer.concat([prefix,nextJson,future.subarray(directoryStart(future))]);
const oldReader = openCapture(newerMinor);
assert.deepEqual(oldReader.frame(2), saved.result[2]);
assert.equal(Object.hasOwn(oldReader.frame(1).bodies[0],'torque'), false);
const renamedMinor = oldReader.renamed('new name');
oldReader.close();
assert.equal(renamedMinor.readUInt16LE(10),1);
assert.deepEqual(renamedMinor.subarray(directoryStart(renamedMinor)), newerMinor.subarray(directoryStart(newerMinor)));

const onlyRelease = {result:[{time:-0,bodies:[]}]};
const one = openCapture(encodeCapture(onlyRelease));
assert.deepEqual(one.frameAtTime(2), onlyRelease.result[0]);
one.close();
assert.throws(() => encodeCapture(saved,{scene:{lifetimes:[{id:'sling',end:0.01}]}}), /outside lifetime/);
const model = 'test.resolved-scenario.v1';
const rerunnable = encodeCapture(onlyRelease, {requires:{playback:[],rerun:[model]},
  rerun:{feature:model,input:{bodies:[],gravity_m_s2:[0,-9.81,0]}}});
const rerunReader = openCapture(rerunnable,[model]);
rerunReader.require('rerun');
rerunReader.close();

// Independently inspect the bytes for a two-sample polyline. Hand-read the
// directory, lengths, offsets and exponent lanes to catch symmetric codec bugs.
const tiny = encodeCapture({result:[{time:0,bodies:[line('r',[0,1])]},
  {time:0.25,bodies:[line('r',[-0,0.5,1])]}]});
const di = directoryStart(tiny), groupStart = di+32;
const manifest = JSON.parse(tiny.subarray(20,di));
assert.equal(tiny.subarray(0,8).toString('ascii'),'FALLCAP\0');
assert.equal(tiny.readUInt16LE(8),1);
assert.equal(tiny.readUInt16LE(10),0);
assert.equal(tiny.readUInt32LE(di+4),2);
assert.equal(tiny.readDoubleLE(di+16),0.25);
const raw = gunzipSync(tiny.subarray(groupStart));
let p = 0, offsetsPosition;
for (const d of manifest.columns.filter(d => !Object.hasOwn(d,'constant'))) {
  const bytes = raw.readUInt32LE(p);
  if (d.kind === 'polyline') {
    offsetsPosition = p+8;
    assert.equal(raw.readUInt32LE(p+4),12);
    assert.deepEqual([0,1,2].map(i => raw.readUInt32LE(offsetsPosition+4*i)),[0,2,5]);
    const numbers = [0,0,0,1,0,0,-0,0,0,0.5,0,0,1,0,0];
    for (const [i, x] of numbers.entries()) {
      const word = Buffer.alloc(8);
      for (let lane=0; lane<8; lane++) word[lane] = raw[p+20 + lane*numbers.length+i];
      assert.equal(word.readDoubleLE(), x);
    }
  }
  p += 4+bytes;
}
assert.ok(offsetsPosition);
assert.equal(p,raw.length);
assert.throws(() => openCapture(tiny.subarray(0,-1)), /directory disagrees/);
const badVersion = Buffer.from(tiny);
badVersion.writeUInt16LE(2,8);
assert.throws(() => openCapture(badVersion), /major version 2/);
const badTime = Buffer.from(tiny);
badTime.writeDoubleLE(0.3,di+16);
assert.throws(() => openCapture(badTime).frame(1), /sample times disagree/);
raw.writeUInt32LE(500,offsetsPosition+8);
const wrongOffsets = gzipSync(raw);
const corrupted = Buffer.concat([tiny.subarray(0,groupStart),wrongOffsets]);
corrupted.writeUInt32LE(wrongOffsets.length,di+24);
assert.throws(() => openCapture(corrupted).frame(0), /column length/);
console.log('PASS: stopped replay (3 exact frames), group seeking, remesh, tied events, attachments, feature gates, opaque re-save and wire checks.');
console.log('Stopped fixture:', fs.statSync(reference).size, 'bytes on disk;', fresh.length, 'bytes encoded here.');
