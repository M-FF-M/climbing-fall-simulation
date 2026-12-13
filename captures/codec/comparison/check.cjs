// Compare one converted file with its independent legacy source. Run each
// recording in its own Node process so large trajectories can be reclaimed.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const {createHash} = require('node:crypto');
const {gzipSync} = require('node:zlib');
const {openCapture} = require('../capture.cjs');

// Use the site's classic scripts in their normal order. Only the DOM, canvas
// context and text metrics are stand-ins. Body projection, drawing, graph
// definitions, coordinate generation, colors and legend grouping come from the UI.
class Element {
  constructor() {
    this.style = {};
    this.children = [];
    this.classes = [];
  }
  get classList() { return {add: (...names) => this.classes.push(...names)}; }
  append(...children) { this.children.push(...children); }
  appendChild(child) { this.append(child); }
  replaceChildren(...children) { this.children = children; }
  addEventListener() {}
}

function loadViews() {
  const root = path.resolve(__dirname, '../../..');
  const html = fs.readFileSync(path.join(root, 'index.html'), 'utf8');
  const scripts = [...html.matchAll(/<script src="(resources\/[^"]+)"/g)];
  const source = scripts.map(([,file]) => fs.readFileSync(path.join(root, file), 'utf8')).join('\n');
  const load = Function('window', 'document', 'ResizeObserver', 'getComputedStyle', 'Math',
    source+'\nreturn {parseLegacyReplay, restoreResultColors, FallSimulationView, prepareReplay, WorldGraphics, GraphCanvas, GRAPH_PROPERTIES};');
  // The original site's loader rebuilt a preview. Freeze that reference
  // independently of the new playback code, which needs no release jitter.
  const math = Object.create(Math);
  math.random = () => 0.5;
  return load({addEventListener() {}}, {body: new Element(), createElement: () => new Element()},
    class { observe() {} }, () => ({fontFamily: 'sans-serif'}), math);
}

function drawing(view, frame) {
  const commands = [];
  const context = new Proxy({}, {
    get(target, key) {
      if (key === 'measureText') return text => ({width: 8*text.length, actualBoundingBoxAscent: 8, actualBoundingBoxDescent: 2});
      if (Object.hasOwn(target, key)) return target[key];
      return (...args) => { commands.push([key, ...args]); };
    },
    set(target, key, value) {
      target[key] = value;
      commands.push([key, value]);
      return true;
    }
  });
  view.can.canvas.getContext = () => context;
  view.can.width = 800;
  view.can.height = 600;
  if (!view.width) view.canvasChange();
  view.drawSnapshot(frame.bodies, frame.time);
  const arcs = commands.filter(cmd => cmd[0] === 'arc');
  assert.ok(arcs.length > 0 && arcs.every(([,x,y,r]) => [x,y,r].every(Number.isFinite)),
    'expected finite projected positions and drawing radii');
  return commands;
}

function checkGraphs(ui, original, converted) {
  const counts = {};
  for (const type of Object.keys(ui.GRAPH_PROPERTIES)) {
    const before = new ui.GraphCanvas(new Element(), original, type);
    const after = new ui.GraphCanvas(new Element(), converted, type);
    assert.deepStrictEqual(after.graphs, before.graphs, type+' lines, coordinates or colors');
    assert.deepStrictEqual(after.legendContainer, before.legendContainer, type+' legend');
    for (const key of ['minX','maxX','minY','maxY','minT','maxT','forceAvgWindow']) {
      assert.strictEqual(after[key], before[key], type+' '+key);
    }
    counts[type] = before.graphs.reduce((sum, graph) =>
      sum + graph.coordinates.reduce((points, line) => points+line.length, 0), 0);
  }
  return counts;
}

function check(ui, result, envelope, replay) {
  assert.strictEqual(replay.count, result.length);
  assert.deepStrictEqual(replay.manifest.envelope, envelope);
  const decoded = [];
  const selected = new Set([0, Math.floor(result.length/2), result.length-1]);
  let prevVertices, meshChanges = 0, bodySamples = 0;
  let peak = -Infinity, peakFrame;
  for (const [i, frame] of result.entries()) {
    const sample = replay.frame(i);
    if (frame.bodies.some(b => typeof b === 'string')) {
      assert.deepStrictEqual(replay.frame(i, true), frame, 'original body strings at frame '+i);
      const bodies = frame.bodies.map(b => typeof b === 'string' ? JSON.parse(b) : b);
      assert.deepStrictEqual(sample, {...frame, bodies}, 'playback frame '+i);
    } else {
      assert.deepStrictEqual(sample, frame, 'frame '+i);
    }
    decoded.push(sample);
    bodySamples += sample.bodies.length;
    const rope = sample.bodies.find(b => b.name === 'rope');
    const vertices = rope?.visibleState.segmentPositions.length;
    if (i > 0 && vertices !== prevVertices) {
      if (meshChanges === 0) { selected.add(i-1); selected.add(i); }
      meshChanges++;
    }
    prevVertices = vertices;
    if (rope?.forces?.climberStretching > peak) {
      peak = rope.forces.climberStretching;
      peakFrame = i;
    }
  }
  if (peakFrame !== undefined) selected.add(peakFrame);
  const frames = [...selected].sort((a,b) => a-b);

  ui.restoreResultColors(result);
  const converted = ui.prepareReplay(decoded, replay.manifest.envelope.configuration, replay.manifest);
  const counts = checkGraphs(ui, result, decoded);
  const savedBarriers = new ui.FallSimulationView(envelope.configuration).barriers;
  for (const side of [true, false]) {
    const before = new ui.WorldGraphics(new Element(), side, savedBarriers);
    const after = new ui.WorldGraphics(new Element(), side, converted.barriers);
    for (const i of frames) {
      assert.deepStrictEqual(drawing(after, decoded[i]), drawing(before, result[i]), 'drawing at frame '+i);
    }
  }
  return {frames: result.length, body_samples: bodySamples, rope_vertex_count_changes: meshChanges,
    ...counts, drawing_frames: frames.join(' ')};
}

const [input, output] = process.argv.slice(2);
const bytes = fs.readFileSync(input);
const ui = loadViews();
const {result, ...envelope} = ui.parseLegacyReplay(new TextDecoder().decode(bytes));
const replay = openCapture(output);
try {
  const report = check(ui, result, envelope, replay);
  console.log(JSON.stringify({...report, json_bytes: bytes.length, gzip_json_bytes: gzipSync(bytes, {level: 6}).length,
    fallcap_bytes: fs.statSync(output).size, source_sha256: createHash('sha256').update(bytes).digest('hex')}));
} finally {
  replay.close();
}
