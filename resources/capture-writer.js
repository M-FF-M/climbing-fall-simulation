// Shared v1 wire representation. Only gzip and the final storage medium
// differ between the browser and the Node converter.
const FallCaptureWriter = (() => {
  const node = typeof module !== 'undefined' && module.exports;
  const {prepare, blockOf} = node ? require('./capture-columns.js') : FallCaptureColumns;
  const {ensure, lifetimeCheck} = node ? require('./capture-manifest.js') : FallCaptureManifest;
  const utf8 = new TextEncoder();
  const littleEndian = new Uint8Array(new Uint16Array([1]).buffer)[0] === 1;
  const LIMIT = 256 * 1024 * 1024;

  // JSON accepts -0, although V8's ordinary writer emits 0 for it. Preserve
  // the sign for a subsequent exact numeric comparison. Substitute a token
  // only when it occurs nowhere in any original string or property name.
  function json(value) {
    let token = '__F2_signed_zero__';
    for (;;) {
      let hasNegativeZero = false, collision = false;
      const text = JSON.stringify(value, (key, v) => {
        if (typeof v === 'number' && !Number.isFinite(v)) throw Error('non-finite capture value');
        if (key.includes(token) || (typeof v === 'string' && v.includes(token))) collision = true;
        if (Object.is(v, -0)) {
          hasNegativeZero = true;
          return token;
        }
        return v;
      });
      if (!hasNegativeZero) return utf8.encode(text);
      if (!collision) return utf8.encode(text.replaceAll(JSON.stringify(token), '-0'));
      token += '_';
    }
  }
  function u32(n) {
    const bytes = new Uint8Array(4);
    new DataView(bytes.buffer).setUint32(0, n, true);
    return bytes;
  }

  function concat(parts) {
    const bytes = new Uint8Array(parts.reduce((size,p) => size + p.length, 0));
    let offset = 0;
    for (const part of parts) {
      bytes.set(part, offset);
      offset += part.length;
    }
    return bytes;
  }

  // Pack each byte position of the IEEE-754 words together for better
  // compression. Integer indices are simply written little endian.
  function numeric(values, Type, shuffle) {
    const bytes = new Uint8Array(Type.from(values).buffer);
    if (littleEndian && !shuffle) return bytes;
    const width = Type.BYTES_PER_ELEMENT;
    const out = new Uint8Array(bytes.length);
    for (let lane = 0; lane < width; lane++) {
      const source = littleEndian ? lane : width-1-lane;
      for (let i = 0; i < values.length; i++)
        out[shuffle ? lane*values.length+i : width*i+lane] = bytes[width*i+source];
    }
    return out;
  }

  function binaryBlock(dynamic, block) {
    const fields = [];
    for (const {desc} of dynamic) {
      const data = block[desc.slot], parts = [];
      if (desc.sparse) {
        const b = numeric(data.at, Uint32Array, false);
        parts.push(u32(b.length), b);
      }
      if (desc.kind === 'polyline') {
        const b = numeric(data.offsets, Uint32Array, false);
        parts.push(u32(b.length), b);
      }
      parts.push(desc.kind === 'json' ? json(data.values) : numeric(data.values, Float64Array, true));
      const field = concat(parts);
      fields.push(u32(field.length), field);
    }
    return concat(fields);
  }

  function header(meta, groups, minor) {
    const data = json(meta);
    ensure(data.length <= LIMIT && groups*32 <= LIMIT, 'header exceeds reader limit');
    const prefix = new Uint8Array(20);
    const view = new DataView(prefix.buffer);
    prefix.set(utf8.encode('FALLCAP'));
    view.setUint16(8, 1, true);
    view.setUint16(10, minor, true);
    view.setUint32(12, data.length, true);
    view.setUint32(16, groups, true);
    return concat([prefix, data]);
  }

  /** Encode one group at a time. The caller compresses each raw group and
   * supplies its actual length for the directory before moving on.
   */
  function recording(saved, options) {
    const {meta, dynamic, groupFrames} = prepare(saved, options);
    const frames = saved.result;
    const checkLives = lifetimeCheck(meta);
    const count = Math.ceil(frames.length / groupFrames);
    const prefix = header(meta, count, 0);
    const directory = new Uint8Array(32 * count);
    const view = new DataView(directory.buffer);

    function* groups() {
      for (let i = 0; i < count; i++) {
        const first = i*groupFrames;
        const end = Math.min(first + groupFrames, frames.length);
        if (meta.scene.lifetimes.length) checkLives(first, frames.slice(first,end).map(f => f.time));
        const raw = binaryBlock(dynamic, blockOf(dynamic, first, end));
        ensure(raw.length <= LIMIT, 'group exceeds reader limit');
        const pos = 32*i;
        view.setUint32(pos, first, true);
        view.setUint32(pos+4, end-first, true);
        view.setFloat64(pos+8, frames[first].time, true);
        view.setFloat64(pos+16, frames[end-1].time, true);
        view.setUint32(pos+28, raw.length, true);
        yield {raw, compressedLength(bytes) {
          ensure(bytes > 0 && bytes <= LIMIT, 'compressed group exceeds reader limit');
          view.setUint32(pos+24, bytes, true);
        }};
      }
    }
    return {prefix, directory, groups};
  }

  /** CompressionStream is available without a server or a build step. */
  async function encode(saved, options) {
    if (typeof CompressionStream !== 'function')
      throw Error('This browser lacks gzip compression for .fallcap files.');
    const {prefix, directory, groups} = recording(saved, options);
    const parts = [prefix, directory];
    for (const group of groups()) {
      const stream = new Blob([group.raw]).stream().pipeThrough(new CompressionStream('gzip'));
      const compressed = await new Response(stream).blob();
      group.compressedLength(compressed.size);
      parts.push(compressed);
    }
    return new Blob(parts, {type: 'application/octet-stream'});
  }

  return {json, u32, numeric, binaryBlock, header, recording, encode};
})();

if (typeof module !== 'undefined' && module.exports) module.exports = FallCaptureWriter;
