// The browser and the reference codec enforce the same v1 profile before
// interpreting any sampled fields. Rerun capabilities are checked separately.
const FallCaptureManifest = (() => {
  const {orderAt} = typeof FallCaptureFields === 'undefined' ? require('./capture-fields.js') : FallCaptureFields;
  const coordinates = {axes: ['away from wall', 'up', 'sideways along route'], unit: 'm'};

  function ensure(condition, message) {
    if (!condition) throw Error('Invalid capture: '+message);
  }
  const strings = a => Array.isArray(a) && a.every(s => typeof s === 'string');
  const indexOf = (n, limit) => Number.isInteger(n) && n >= 0 && n < limit;
  const record = value => value !== null && typeof value === 'object' && !Array.isArray(value);

  function validateScene(scene, ids) {
    ensure(Array.isArray(scene.events) && Array.isArray(scene.lifetimes) && Array.isArray(scene.attachments), 'scene tables');
    if (scene.roles !== undefined) {
      ensure(record(scene.roles) && Object.entries(scene.roles).every(([id, role]) => ids.has(id) && typeof role === 'string'), 'scene roles');
    }
    let time = -Infinity;
    for (const event of scene.events) {
      ensure(Number.isFinite(event.time) && event.time >= time && typeof event.type === 'string', 'event time/order or type');
      time = event.time;
    }
    function interval(row) {
      ensure((row.start === undefined || Number.isFinite(row.start)) &&
        (row.end === undefined || Number.isFinite(row.end)) &&
        (row.start ?? -Infinity) < (row.end ?? Infinity), 'empty or invalid scene interval');
    }
    const lifetimes = new Map();
    for (const life of scene.lifetimes) {
      interval(life);
      ensure(ids.has(life.id) && !lifetimes.has(life.id), 'unknown or duplicate object lifetime');
      lifetimes.set(life.id, life);
    }
    const until = new Map();
    for (const link of scene.attachments) {
      interval(link);
      ensure(typeof link.id === 'string' && [link.from, link.to].every(end =>
        strings(end) && end.length === 2 && ids.has(end[0])), 'attachment identity or endpoint');
      for (const [id] of [link.from, link.to]) {
        const life = lifetimes.get(id);
        if (life) ensure((life.start ?? -Infinity) <= (link.start ?? -Infinity) &&
          (link.end ?? Infinity) <= (life.end ?? Infinity), 'attachment outside endpoint lifetime');
      }
      ensure(!until.has(link.id) || until.get(link.id) <= (link.start ?? -Infinity), 'overlapping attachment intervals');
      until.set(link.id, link.end ?? Infinity);
    }
  }

  // Sample membership comes from the order table. An exact lifetime, when
  // supplied, also constrains every sample that displays the object.
  function lifetimeCheck(meta) {
    const lives = new Map(meta.scene.lifetimes.map(life => [life.id,life]));
    return (first, times) => {
      if (!lives.size) return;
      for (let i=0; i<times.length; i++) {
        for (const owner of orderAt(meta.orders, first+i)) {
          const life = lives.get(meta.ids[owner]);
          if (life) ensure((life.start ?? -Infinity) <= times[i] && times[i] < (life.end ?? Infinity), 'visible object outside lifetime');
        }
      }
    };
  }

  function validateManifest(m) {
    ensure(record(m), 'manifest must be an object');
    ensure(m.profile === 'fall-replay-1', 'unsupported replay profile '+m.profile);
    ensure(record(m.envelope) && !Object.hasOwn(m.envelope,'result') && record(m.producer), 'envelope or producer');
    ensure(record(m.coordinates) && Array.isArray(m.coordinates.axes) &&
      m.coordinates.axes.length === coordinates.axes.length &&
      coordinates.axes.every((axis, i) => axis === m.coordinates.axes[i]) &&
      m.coordinates.unit === coordinates.unit, 'coordinate system');
    ensure(record(m.presentation) && typeof m.presentation.defaults === 'string', 'presentation defaults');
    ensure(Number.isSafeInteger(m.count) && m.count > 0 && m.count <= 0xffffffff, 'frame count');
    ensure(strings(m.ids) && new Set(m.ids).size === m.ids.length, 'object IDs');
    ensure(Array.isArray(m.orders) && m.orders[0]?.[0] === 0, 'missing initial drawing order');
    let previous = -1;
    for (const [first, owners] of m.orders) {
      ensure(indexOf(first, m.count) && first > previous && Array.isArray(owners) &&
        owners.every(i => indexOf(i, m.ids.length)) && new Set(owners).size === owners.length, 'invalid drawing order');
      previous = first;
    }
    ensure(strings(m.requires?.playback) && strings(m.requires?.rerun), 'required feature lists');
    if (m.rerun !== undefined) {
      ensure(record(m.rerun) && typeof m.rerun.feature === 'string' && m.requires.rerun.includes(m.rerun.feature) &&
        record(m.rerun.input), 'rerun needs a declared feature and its resolved input');
    }
    if (m.run !== undefined) {
      ensure(record(m.run), 'run metadata');
      for (const key of ['requestedDuration_s','lastSolverTime_s','sourceTimeOrigin_s','nominalFps']) {
        if (m.run[key] !== undefined) ensure(Number.isFinite(m.run[key]), 'invalid '+key);
      }
      if (m.run.nominalFps !== undefined) ensure(m.run.nominalFps > 0, 'non-positive frame rate');
      if (m.run.outcome !== undefined) ensure(typeof m.run.outcome === 'string', 'run outcome');
    }
    ensure(record(m.quantities), 'quantity dictionary');
    for (const q of Object.values(m.quantities)) {
      ensure(['unit','shape','clock','meaning'].every(key => typeof q[key] === 'string'), 'quantity definition');
    }
    let slot = 0, clocks = 0;
    const paths = new Set();
    ensure(Array.isArray(m.columns), 'columns');
    for (const d of m.columns) {
      ensure(d.owner === -1 || indexOf(d.owner, m.ids.length), 'column owner');
      if (d.legacyString) {
        ensure(d.owner >= 0 && d.path === undefined && d.kind === 'json' && !Object.hasOwn(d,'constant'), 'legacy string column');
      } else {
        ensure(strings(d.path) && d.path.length && d.path[0] !== (d.owner === -1 ? 'bodies' : 'id'), 'reserved or invalid column address');
      }
      const address = JSON.stringify([d.owner, d.path]);
      ensure(!paths.has(address), 'duplicate column address');
      paths.add(address);
      if (d.feature !== undefined) ensure(typeof d.feature === 'string' && d.feature.length, 'feature name');
      if (d.quantity !== undefined) ensure(Object.hasOwn(m.quantities, d.quantity), 'unknown quantity');
      if (!Object.hasOwn(d, 'constant')) {
        ensure(d.slot === slot++ && typeof d.kind === 'string' && (d.sparse === undefined || typeof d.sparse === 'boolean'), 'column encoding or slot');
      }
      if (d.owner === -1 && d.path.length === 1 && d.path[0] === 'time') {
        ensure(d.kind === 'scalar' && !Object.hasOwn(d,'constant') && !d.feature && !d.sparse, 'sample clock');
        clocks++;
      }
    }
    ensure(clocks === 1, 'missing sample clock');
    ensure(record(m.scene), 'missing scene');
    validateScene(m.scene, new Set(m.ids));
  }

  return {coordinates, ensure, validateManifest, lifetimeCheck};
})();

if (typeof module !== 'undefined' && module.exports) module.exports = FallCaptureManifest;
