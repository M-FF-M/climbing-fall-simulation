// The browser and the offline converter collect the same columns. No DOM,
// compression or file access is needed to describe a recording.
const FallCaptureColumns = (() => {
  const node = typeof module !== 'undefined' && module.exports;
  const {decodeLegacyBody: decode} = node ? require('./legacy-replay.js') : {decodeLegacyBody};
  const {ensure, coordinates, validateManifest} = node ? require('./capture-manifest.js') : FallCaptureManifest;
  const definitions = node ? require('../captures/codec/quantities.json') : FallCaptureQuantities;

  // Only JSON values occur in a capture. In particular, keep the distinction
  // between +0 and -0 when deciding whether a column can be stored once.
  function equal(a, b) {
    if (Object.is(a, b)) return true;
    if (!a || !b || typeof a !== 'object' || typeof b !== 'object' ||
        Array.isArray(a) !== Array.isArray(b)) return false;
    const keys = Object.keys(a);
    return keys.length === Object.keys(b).length &&
      keys.every(key => Object.hasOwn(b,key) && equal(a[key],b[key]));
  }

  const GROUP = 128;
  const triple = v => Array.isArray(v) && v.length === 3 && v.every(Number.isFinite);
  const record = v => v !== null && typeof v === 'object' && !Array.isArray(v);

  function kind(values) {
    if (values.every(Number.isFinite)) return 'scalar';
    if (values.every(triple)) return 'xyz';
    if (values.every(v => Array.isArray(v) && v.every(triple))) return 'polyline';
    return 'json';
  }

  function collect(saved, {explicitTime = false, constantsWhilePresent = false} = {}) {
    const {result, ...envelope} = saved;
    const meta = {envelope, count: result.length, group: GROUP, ids: [], orders: [],
      strings: [], columns: [], requires: {playback: [], rerun: []}};
    const ids = new Map(), fields = new Map();
    const appearances = [];
    // Cache a tree of field names so millions of samples can share one path.
    const roots = new Map();
    function visit(owner, obj, path, tree, frame) {
      for (const [key, value] of Object.entries(obj)) {
        if (path.length === 0 && key === (owner === -1 ? 'bodies' : 'id')) continue;
        if (!tree.has(key)) tree.set(key, {path: [...path, key], children: new Map()});
        const leaf = tree.get(key);
        if (record(value) && Object.keys(value).length) {
          visit(owner, value, leaf.path, leaf.children, frame);
        } else {
          if (!fields.has(leaf)) fields.set(leaf, {owner, path: leaf.path, values: new Array(result.length)});
          fields.get(leaf).values[frame] = value;
        }
      }
    }
    roots.set(-1, new Map());
    result.forEach((frame, i) => {
      visit(-1, frame, [], roots.get(-1), i);
      const order = [];
      const seen = new Set();
      if (!Array.isArray(frame.bodies)) throw new TypeError('Expected a bodies array in frame '+i);
      for (const [index, entry] of frame.bodies.entries()) {
        const quoted = typeof entry === 'string';
        let body;
        try {
          body = decode(entry);
        } catch (error) {
          throw new TypeError('Invalid body '+index+' in frame '+i+'. '+error.message);
        }
        if (typeof body.id !== 'string') throw new TypeError('Missing string ID on body '+index+' in frame '+i);
        if (seen.has(body.id)) throw new TypeError('Duplicate body ID '+body.id+' in frame '+i);
        seen.add(body.id);
        if (!ids.has(body.id)) {
          ids.set(body.id, meta.ids.length);
          roots.set(meta.ids.length, new Map());
          meta.ids.push(body.id);
          appearances.push(0);
        }
        const owner = ids.get(body.id);
        appearances[owner]++;
        order.push(owner);
        if (quoted) meta.strings.push([i, owner, entry]);
        visit(owner, body, [], roots.get(owner), i);
      }
      if (!equal(meta.orders.at(-1)?.[1], order)) meta.orders.push([i, order]);
    });
    const dynamic = [];
    for (const {owner, path, values} of fields.values()) {
      const present = values.filter(v => v !== undefined);
      const sparse = present.length !== result.length;
      const desc = {owner, path};
      const isClock = explicitTime && owner === -1 && path.length === 1 && path[0] === 'time';
      const alwaysPresent = !sparse || (constantsWhilePresent && owner >= 0 && present.length === appearances[owner]);
      if (!isClock && alwaysPresent && present.every(v => equal(v, present[0]))) {
        desc.constant = present[0];
      } else {
        Object.assign(desc, {kind: kind(present), slot: dynamic.length});
        if (sparse) desc.sparse = true;
        dynamic.push({desc, values});
      }
      meta.columns.push(desc);
    }
    return {meta, dynamic};
  }

  // Each block carries sampled indices for fields that can be absent, and
  // vertex offsets for varying-length polylines. All numeric payloads are f64.
  function blockOf(dynamic, start, end) {
    return dynamic.map(({desc, values}) => {
      const block = {values: []};
      if (desc.sparse) block.at = [];
      if (desc.kind === 'polyline') block.offsets = [0];
      for (let i = start; i < end; i++) {
        const v = values[i];
        if (v === undefined) continue;
        if (desc.sparse) block.at.push(i - start);
        if (desc.kind === 'polyline') {
          for (const xyz of v) block.values.push(...xyz);
          block.offsets.push(block.values.length / 3);
        } else if (desc.kind === 'xyz') block.values.push(...v);
        else block.values.push(v);
      }
      return block;
    });
  }

  // Exact original spellings of old string-valued snapshots are useful for export.
  // Place them in the compressed group with the sample so a string-heavy import
  // does not put a second copy of the complete trajectory in the JSON manifest.
  function storeLegacyStrings({meta, dynamic}) {
    const byOwner = new Map();
    for (const [frame, owner, text] of meta.strings) {
      if (!byOwner.has(owner)) byOwner.set(owner, new Array(meta.count));
      byOwner.get(owner)[frame] = text;
    }
    for (const [owner, values] of byOwner) {
      const desc = {owner, legacyString: true, kind: 'json', slot: dynamic.length};
      if (values.filter(v => v !== undefined).length !== meta.count) desc.sparse = true;
      meta.columns.push(desc);
      dynamic.push({desc, values});
    }
    delete meta.strings;
  }

  function describeChannels(meta, frames, overrides) {
    const types = new Map();
    for (const frame of frames) {
      for (const raw of frame.bodies) {
        const body = decode(raw);
        if (!types.has(body.id)) types.set(body.id, {type: body.type, name: body.name});
      }
      if (types.size === meta.ids.length) break;
    }
    meta.quantities = Object.create(null);
    for (const column of meta.columns) {
      if (column.legacyString) continue;
      const body = types.get(meta.ids[column.owner]);
      // Literal keys containing dots belong to the producer. Only exact nested
      // paths from the replay profile carry these built-in definitions.
      if (column.path.some(k => k.includes('.'))) continue;
      let key = column.path.join('.');
      if ((column.owner === -1) !== (key === 'time')) continue;
      if (key === 'forces.current' || key === 'runningMaxima.force') {
        if (body?.type === 'rope') key += /^sling(?: |$)/.test(body.name) ? '.sling' : '.rope';
        else if (body?.type === 'point mass') key += '.point';
        else continue;
      }
      if (!Object.hasOwn(definitions, key)) continue;
      const [unit, shape, meaning] = definitions[key];
      column.quantity = 'ui.v1.'+key;
      meta.quantities[column.quantity] = {unit, shape, meaning, clock: 'frame'};
    }
    for (const {owner, path, quantity, definition, feature} of overrides) {
      ensure(typeof quantity === 'string' && quantity.length, 'quantity identifier');
      const index = owner === null ? -1 : meta.ids.indexOf(owner);
      const column = meta.columns.find(d => d.owner === index && JSON.stringify(d.path) === JSON.stringify(path));
      if (!column || (owner !== null && index < 0)) throw Error('unknown channel owner or path');
      if (Object.hasOwn(meta.quantities, quantity) && !equal(meta.quantities[quantity], definition)) {
        throw Error('conflicting definitions for quantity '+quantity);
      }
      meta.quantities[quantity] = definition;
      column.quantity = quantity;
      if (feature) column.feature = feature;
    }
  }

  /** Encode finite JSON-compatible replay snapshots. Supplemental metadata comes
   * from the recorder. A legacy envelope alone cannot establish a resolved rerun. */
  function prepare(saved, options = {}) {
    const frames = saved.result;
    const groupFrames = options.groupFrames ?? GROUP;
    ensure(Number.isInteger(groupFrames) && groupFrames >= 1 && groupFrames <= GROUP, 'group size');
    ensure(Array.isArray(frames) && frames.length > 0, 'at least one frame required');
    for (let i = 0; i < frames.length; i++) {
      ensure(Number.isFinite(frames[i].time) && (i === 0 || frames[i-1].time < frames[i].time), 'sample times must increase');
    }
    const {meta, dynamic} = collect(saved, {explicitTime: true, constantsWhilePresent: true});
    storeLegacyStrings({meta, dynamic});
    delete meta.group; // Index entries give each group's actual start and count.
    meta.profile = 'fall-replay-1';
    meta.producer = options.producer ?? {encoder: 'fall-physics'};
    meta.coordinates = coordinates;
    meta.presentation = options.presentation ?? {defaults: 'fall-ui-1'};
    meta.scene = {events: [], lifetimes: [], attachments: [], ...options.scene};
    // A transient object may start and end between pictures. Its lifetime can
    // declare it even when the recorder never produced a polyline for it.
    const ids = new Set(meta.ids);
    for (const life of meta.scene.lifetimes) ids.add(life.id);
    meta.ids = [...ids];
    meta.requires = options.requires ?? {playback: [], rerun: []};
    for (const key of ['run', 'rerun', 'extensions']) {
      if (options[key] !== undefined) meta[key] = options[key];
    }
    describeChannels(meta, frames, options.channels ?? []);
    validateManifest(meta);
    return {meta, dynamic, groupFrames};
  }

  return {GROUP, collect, blockOf, describeChannels, storeLegacyStrings, prepare};
})();

if (typeof module !== 'undefined' && module.exports) module.exports = FallCaptureColumns;
