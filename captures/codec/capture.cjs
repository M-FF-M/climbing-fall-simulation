// Host-side reference reader and writer for the fall capture format.
// The binary layout is documented in docs/capture-format-v1.md. A file-backed
// reader fetches only the manifest, directory and the last requested group.
const fs = require('node:fs');
const {gzipSync, gunzipSync} = require('node:zlib');
const {frameAt, checkOperation, groupIndex, groupDecoder} = require('../../resources/capture-fields.js');
const {ensure, validateManifest, lifetimeCheck} = require('../../resources/capture-manifest.js');
const {header, recording} = require('../../resources/capture-writer.js');
const {GROUP} = require('./columns.cjs');
const {parse} = require('./block.cjs');

const MAGIC = Buffer.from('FALLCAP\0', 'ascii');
const PREFIX = 20;
const ENTRY = 32;
const LIMIT = 256 * 1024 * 1024; // Reference implementation's per-allocation limit.

function encodeCapture(saved, options = {}) {
  const {prefix, directory, groups} = recording(saved, options);
  const parts = [prefix, directory];
  for (const group of groups()) {
    const compressed = gzipSync(group.raw, {level: 6});
    group.compressedLength(compressed.length);
    parts.push(compressed);
  }
  return Buffer.concat(parts);
}

function sourceOf(input) {
  if (Buffer.isBuffer(input)) {
    return {size: input.length, read: (start, size) => input.subarray(start, start+size), close() {}};
  }
  if (typeof input !== 'string') return input; // Also accepts a synchronous range reader.
  const fd = fs.openSync(input, 'r');
  try {
    return {
      size: fs.fstatSync(fd).size,
      read(start, size) {
        const out = Buffer.allocUnsafe(size);
        for (let n = 0; n < size;) {
          const got = fs.readSync(fd, out, n, size-n, start+n);
          if (!got) throw Error('capture file ended during read');
          n += got;
        }
        return out;
      },
      close() { fs.closeSync(fd); }
    };
  } catch (error) {
    fs.closeSync(fd);
    throw error;
  }
}

// Find the last entry whose key is at most the query. Clamp to the first
// entry so a time before release selects the first picture.
function floorIndex(count, key, query) {
  let lo = 0, hi = count;
  while (lo < hi) {
    const mid = Math.floor((lo+hi)/2);
    if (key(mid) <= query) lo = mid+1;
    else hi = mid;
  }
  return Math.max(0, lo-1);
}

/** Open a path, Buffer or {size, read(offset,length), close?} source.
 * The feature list identifies extensions the caller knows how to interpret. */
function openCapture(input, features = []) {
  const source = sourceOf(input);
  let closed = false;
  function close() {
    if (!closed) source.close?.();
    closed = true;
  }
  function read(start, size) {
    ensure(!closed && Number.isSafeInteger(start+size) && start >= 0 && size >= 0 &&
      size <= LIMIT && start+size <= source.size, 'invalid byte range or closed reader');
    const bytes = source.read(start, size);
    ensure(Buffer.isBuffer(bytes) && bytes.length === size, 'short read');
    return bytes;
  }
  try {
    const prefix = read(0, PREFIX);
    ensure(MAGIC.equals(prefix.subarray(0,8)), 'unrecognized file signature');
    const major = prefix.readUInt16LE(8), minor = prefix.readUInt16LE(10);
    ensure(major === 1, 'unsupported container major version '+major);
    const size = prefix.readUInt32LE(12), groups = prefix.readUInt32LE(16);
    const meta = parse(read(PREFIX, size));
    validateManifest(meta);
    ensure(groups >= Math.ceil(meta.count/GROUP) && groups <= meta.count, 'group count');
    const dir = read(PREFIX+size, groups*ENTRY);
    const index = groupIndex(dir, PREFIX+size+dir.length, meta.count, source.size);
    const supported = new Set(features);
    const {decodeGroup, clock} = groupDecoder(meta, supported, lifetimeCheck(meta));
    let cached, block;
    function load(g) {
      ensure(!closed, 'closed reader');
      checkOperation(meta, 'playback', supported);
      if (cached === g) return block;
      const raw = gunzipSync(read(g.offset, g.bytes), {maxOutputLength: g.raw});
      ensure(raw.length === g.raw, 'inflated length');
      const decoded = decodeGroup(g, raw);
      cached = g;
      block = decoded;
      return block;
    }
    function frame(i, preserveStrings = false) {
      if (!Number.isInteger(i) || i < 0 || i >= meta.count) throw RangeError('frame index');
      const g = index[floorIndex(groups, j => index[j].first, i)];
      return frameAt(meta, load(g), i, supported, preserveStrings, i-g.first);
    }
    return {
      manifest: structuredClone(meta), count: meta.count, groupCount: groups, frame, close,
      require(operation) {
        if (!['playback','rerun'].includes(operation)) throw Error('unknown operation '+operation);
        checkOperation(meta, operation, supported);
        if (operation === 'rerun' && !meta.rerun) throw Error('No resolved rerun inputs recorded');
      },
      frameAtTime(time) {
        ensure(Number.isFinite(time), 'seek time');
        const g = index[floorIndex(groups, j => index[j].start, time)];
        const times = load(g)[clock.slot].values;
        return frame(g.first + floorIndex(times.length, i => times[i], time));
      },
      attachmentsAt(time) {
        ensure(Number.isFinite(time), 'attachment time');
        checkOperation(meta, 'playback', supported);
        return structuredClone(meta.scene.attachments.filter(a => (a.start ?? -Infinity) <= time && time < (a.end ?? Infinity)));
      },
      // A name edit copies the directory and all compressed bytes, including
      // payloads that this reader cannot interpret. No frame decode is needed.
      renamed(name) {
        ensure(typeof name === 'string', 'capture name');
        const renamed = {...meta, envelope: {...meta.envelope, name}};
        return Buffer.concat([header(renamed, groups, minor), dir, ...index.map(g => read(g.offset, g.bytes))]);
      }
    };
  } catch (error) {
    close();
    throw error;
  }
}

module.exports = {encodeCapture, openCapture};
