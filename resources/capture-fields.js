// The browser and the offline codec decode the same sampled columns and frame order.
const FallCaptureFields = (() => {
  const utf8 = new TextDecoder('utf-8', {fatal:true});
  const littleEndian = new Uint8Array(new Uint16Array([1]).buffer)[0] === 1;

  // The file is little endian. Unshuffle each float into a contiguous word
  // in the destination array. Reverse its byte order on a big-endian host.
  function typed(bytes, Type, shuffled) {
    const width = Type.BYTES_PER_ELEMENT;
    if (bytes.length % width) throw Error('incomplete numeric array');
    const values = new Type(bytes.length / width);
    const target = new Uint8Array(values.buffer);
    if (littleEndian && !shuffled) {
      target.set(bytes);
    } else {
      for (let lane = 0; lane < width; lane++) {
        const out = littleEndian ? lane : width-1-lane;
        const start = shuffled ? lane*values.length : lane;
        const stride = shuffled ? 1 : width;
        for (let i = 0; i < values.length; i++) target[width*i+out] = bytes[start+i*stride];
      }
    }
    return values;
  }

  function unbinary(meta, bytes, supported, frames) {
    const block = [];
    const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    let pos = 0;
    for (const desc of meta.columns) {
      if ('constant' in desc) continue;
      const length = view.getUint32(pos, true);
      pos += 4;
      const end = pos+length;
      if (end > bytes.length) throw Error('truncated column');
      if (!desc.feature || supported.has(desc.feature)) {
        const data = {};
        function integers() {
          if (pos+4 > end) throw Error('truncated index length');
          const n = view.getUint32(pos, true);
          pos += 4;
          if (pos+n > end) throw Error('truncated index');
          const value = typed(bytes.subarray(pos, pos+n), Uint32Array, false);
          pos += n;
          return value;
        }
        if (desc.sparse) data.at = integers();
        if (desc.kind === 'polyline') data.offsets = integers();
        const tail = bytes.subarray(pos, end);
        if (desc.kind === 'json') data.values = JSON.parse(utf8.decode(tail));
        else if (['scalar', 'xyz', 'polyline'].includes(desc.kind)) data.values = typed(tail, Float64Array, true);
        else throw Error('Unsupported binary column type: '+desc.kind);
        if (frames !== undefined) validateSamples(desc, data, frames);
        block[desc.slot] = data;
      }
      pos = end;
    }
    if (pos !== bytes.length) throw Error('trailing block data');
    return block;
  }

  // Check indices before using them to allocate polylines or address samples.
  function validateSamples(desc, data, frames) {
    const count = desc.sparse ? data.at.length : frames;
    if (desc.sparse && data.at.some((v, i, a) => v >= frames || (i > 0 && v <= a[i-1]))) {
      throw Error('invalid sparse sample indices');
    }
    let length = count;
    if (desc.kind === 'xyz') length *= 3;
    if (desc.kind === 'polyline') {
      const o = data.offsets;
      if (o.length !== count+1 || o[0] !== 0 || o.some((v, i) => i > 0 && v < o[i-1])) {
        throw Error('invalid vertex offsets');
      }
      length = 3*o[count];
    }
    if (desc.kind === 'json' && !Array.isArray(data.values)) throw Error('expected JSON sample array');
    if (desc.legacyString && !data.values.every(s => typeof s === 'string')) throw Error('invalid legacy body string');
    if (data.values.length !== length) throw Error('column length disagrees with sample count');
    if (desc.kind !== 'json' && !data.values.every(Number.isFinite)) throw Error('non-finite sample');
  }

  function valueAt(desc, column, local) {
    if ('constant' in desc) return desc.constant;
    const i = desc.sparse ? column.at.indexOf(local) : local;
    if (i < 0) return undefined;
    const {values} = column;
    const point = j => [values[3*j], values[3*j+1], values[3*j+2]];
    if (desc.kind === 'xyz') return point(i);
    if (desc.kind === 'polyline') {
      const points = [];
      for (let j = column.offsets[i]; j < column.offsets[i+1]; j++) points.push(point(j));
      return points;
    }
    return values[i];
  }

  function checkOperation(meta, operation, supported) {
    const missing = (meta.requires[operation] || []).filter(f => !supported.has(f));
    if (missing.length) throw Error(`Unsupported ${operation}: ${missing.join(', ')}`);
  }

  function orderAt(orders, index) {
    let lo = 0, hi = orders.length;
    while (lo+1 < hi) {
      const mid = Math.floor((lo+hi)/2);
      if (orders[mid][0] <= index) lo = mid;
      else hi = mid;
    }
    return orders[lo][1];
  }

  function frameAt(meta, block, index, supported, preserveStrings, local = index % meta.group) {
    const order = orderAt(meta.orders, index);
    const bodies = [];
    const originals = new Map();
    for (const owner of order) bodies[owner] = {id: meta.ids[owner]};
    const frame = {};
    for (const desc of meta.columns) {
      if (desc.feature && !supported.has(desc.feature)) continue;
      if (desc.legacyString) {
        if (preserveStrings) {
          const text = valueAt(desc, block[desc.slot], local);
          if (text !== undefined) originals.set(desc.owner, text);
        }
        continue;
      }
      let dest = desc.owner === -1 ? frame : bodies[desc.owner];
      if (!dest) continue;
      const value = valueAt(desc, block[desc.slot], local);
      if (value === undefined) continue;
      for (let i = 0; i < desc.path.length - 1; i++) {
        const key = desc.path[i];
        if (!Object.hasOwn(dest, key)) {
          if (key === '__proto__') Object.defineProperty(dest, key, {value: {}, enumerable: true, writable: true});
          else dest[key] = {};
        }
        dest = dest[key];
      }
      const key = desc.path.at(-1);
      const decoded = typeof value === 'object' && ('constant' in desc || desc.kind === 'json')
        ? structuredClone(value) : value;
      if (key === '__proto__') Object.defineProperty(dest, key, {value: decoded, enumerable: true, writable: true});
      else dest[key] = decoded;
    }
    if (preserveStrings) {
      for (const [owner, text] of originals) bodies[owner] = text;
      // The F2 experimental manifest kept these strings in its header.
      for (const [i, owner, text] of meta.strings ?? []) if (i === index) bodies[owner] = text;
    }
    frame.bodies = order.map(owner => bodies[owner]);
    return frame;
  }

  /** Check group boundaries before either host decompresses or seeks a frame. */
  function groupIndex(bytes, offset, frameCount, fileSize) {
    const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    const index = [];
    let first = 0, previousTime = -Infinity;
    for (let p = 0; p < bytes.length; p += 32) {
      const count = view.getUint32(p+4,true);
      const start = view.getFloat64(p+8,true), end = view.getFloat64(p+16,true);
      const length = view.getUint32(p+24,true), raw = view.getUint32(p+28,true);
      if (view.getUint32(p,true) !== first || count < 1 || count > 128) throw Error('Invalid frame range');
      if (!Number.isFinite(start) || !Number.isFinite(end) || start <= previousTime ||
          (count === 1 ? !Object.is(start,end) : end <= start)) throw Error('Invalid indexed time range');
      if (!length || !raw || Math.max(length,raw) > 256*1024*1024) throw Error('Invalid group byte length');
      index.push({first, count, start, end, offset, bytes:length, raw});
      first += count;
      offset += length;
      previousTime = end;
    }
    if (first !== frameCount || offset !== fileSize) throw Error('directory disagrees with file or frame count');
    return index;
  }

  /** Validate the sampled clock against the directory, even for sequential
   * playback. A correct index alone cannot establish the times inside a group.
   */
  function groupDecoder(meta, supported, checkLives) {
    const clock = meta.columns.find(d => d.owner === -1 && d.path[0] === 'time' && d.path.length === 1);
    function decodeGroup(group, bytes) {
      const block = unbinary(meta, bytes, supported, group.count);
      const times = block[clock.slot].values;
      if (!Object.is(times[0], group.start) || !Object.is(times.at(-1), group.end) ||
          !times.every((t,i) => i === 0 || times[i-1] < t))
        throw Error('Invalid capture: sample times disagree with directory');
      checkLives(group.first, times);
      return block;
    }
    return {decodeGroup, clock};
  }

  return {unbinary, frameAt, orderAt, checkOperation, groupIndex, groupDecoder};
})();

if (typeof module !== 'undefined' && module.exports) module.exports = FallCaptureFields;
