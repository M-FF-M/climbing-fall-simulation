// Offline comparison only. The indexed layout puts a manifest and one u32
// compressed byte length per group in front of independently gzipped blocks.
const fs = require('node:fs');
const {gzipSync, gunzipSync} = require('node:zlib');
const {GROUP, blockOf, frameAt, checkOperation} = require('./columns.cjs');

const {json, parse, u32, numeric, binaryBlock, unbinary} = require('../codec/block.cjs');
const gzip = x => gzipSync(x, {level: 6});

function indexedHeader(meta, lengths, format) {
  const manifest = json(meta);
  return Buffer.concat([Buffer.from(format === 'binary' ? 'F2B1' : 'F2J1'), u32(manifest.length),
    manifest, numeric(lengths, Uint32Array, false)]);
}

function writeCandidates(directory, table) {
  const {meta, dynamic} = table;
  const blocks = [], compressed = {binary: [], indexedJson: []};
  const raw = {binary: 0, indexedJson: 0};
  for (let start = 0; start < meta.count; start += GROUP) {
    const group = blockOf(dynamic, start, Math.min(start+GROUP, meta.count));
    blocks.push(group);
    for (const [format, bytes] of [['binary', binaryBlock(dynamic, group)], ['indexedJson', json(group)]]) {
      raw[format] += bytes.length;
      compressed[format].push(gzip(bytes));
    }
  }
  const whole = json({meta, blocks});
  fs.writeFileSync(directory+'/columns', gzip(whole));
  raw.columns = whole.length;
  for (const [format, parts] of Object.entries(compressed)) {
    const header = indexedHeader(meta, parts.map(p => p.length), format);
    raw[format] += header.length;
    fs.writeFileSync(directory+'/'+format, Buffer.concat([header, ...parts]));
  }
  return raw;
}

function readAt(fd, size, offset) {
  const bytes = Buffer.allocUnsafe(size);
  let n = 0;
  while (n < size) {
    const got = fs.readSync(fd, bytes, n, size-n, offset+n);
    if (!got) throw Error('unexpected end of file');
    n += got;
  }
  return bytes;
}

function open(path, format, supported = new Set()) {
  if (format === 'legacy') {
    const {result, ...envelope} = parse(gunzipSync(fs.readFileSync(path)));
    return {count: result.length, envelope, frame: i => result[i], close() {}};
  }
  let fd, packet, meta, starts;
  if (format === 'columns') {
    packet = parse(gunzipSync(fs.readFileSync(path)));
    meta = packet.meta;
  } else {
    fd = fs.openSync(path, 'r');
    const prefix = readAt(fd, 8, 0), size = prefix.readUInt32LE(4);
    if (prefix.toString('ascii', 0, 4) !== (format === 'binary' ? 'F2B1' : 'F2J1')) throw Error('wrong prototype');
    meta = parse(readAt(fd, size, 8));
    const n = Math.ceil(meta.count/meta.group);
    const lengths = readAt(fd, 4*n, 8+size);
    starts = [8+size+4*n];
    for (let i = 0; i < n; i++) starts.push(starts[i]+lengths.readUInt32LE(4*i));
    if (starts[n] !== fs.fstatSync(fd).size) throw Error('bad directory');
  }
  const compressedBlock = i => readAt(fd, starts[i+1]-starts[i], starts[i]);
  let cached = -1, block;
  return {
    meta, count: meta.count, envelope: meta.envelope,
    require(operation) { checkOperation(meta, operation, supported); },
    frame(i, preserveStrings = false) {
      checkOperation(meta, 'playback', supported);
      if (!Number.isInteger(i) || i < 0 || i >= meta.count) throw RangeError('frame index');
      const g = Math.floor(i/meta.group);
      if (g !== cached) {
        if (packet) block = packet.blocks[g];
        else {
          const bytes = gunzipSync(compressedBlock(g));
          block = format === 'binary' ? unbinary(meta, bytes, supported) : parse(bytes);
        }
        cached = g;
      }
      return frameAt(meta, block, i, supported, preserveStrings);
    },
    // Re-serialize the manifest after a metadata edit. Keep the unrecognized
    // columns and their indices intact, even if this reader skipped them.
    saveAs(destination) {
      if (packet) return fs.writeFileSync(destination, gzip(json(packet)));
      const parts = starts.slice(1).map((_, i) => compressedBlock(i));
      fs.writeFileSync(destination, Buffer.concat([indexedHeader(meta, parts.map(p=>p.length), format), ...parts]));
    },
    close() { if (fd !== undefined) fs.closeSync(fd); }
  };
}

module.exports = {open, gzip, writeCandidates};
