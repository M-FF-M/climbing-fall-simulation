/** One recording can be auto-saved, named and downloaded. Share one encoding
 * across those operations. A failed attempt can be retried from playback.
 */
class ReplayExport {
  constructor(build) {
    this.build = build;
  }

  file() {
    this.pending ??= Promise.resolve().then(this.build).catch(error => {
      this.pending = null;
      throw error;
    });
    return this.pending;
  }

  /** Existing compact recordings may contain extensions the view does not
   * understand. Preserve even their compressed bytes and container version.
   */
  static original(file) {
    return new ReplayExport(() => file);
  }

  /** A new browser run uses the versioned default appearance. Remove only
   * the style fields added by the view, without changing any live snapshot.
   * Legacy imports have their own conversion path that keeps all overrides.
   */
  static fromRun(configuration, frames, {run, scene, file, rerun}) {
    if (file) return this.original(file);
    const date = new Date().toISOString();
    return new ReplayExport(() => {
      const result = frames.map(({time,bodies}) => ({
        time,
        bodies: bodies.map(({visibleState, ...body}) => {
          const {color, radius, thickness, ...geometry} = visibleState;
          return {...body, visibleState: geometry};
        })
      }));
      const producer = {engine: rerun.input.format === 'fall-scenario' ? 'fall-core' : 'javascript',
        host: 'browser', version: GLOBALS.version};
      const requires = {playback: [], rerun: [rerun.feature]};
      return FallCaptureWriter.encode({date, configuration, result}, {producer, run, scene, requires, rerun});
    });
  }
}

/** JavaScript has no separate scenario file. Keep the actual randomized
 * input and integration settings needed by JavaScriptFallSimulation.
 */
function javascriptRecording(setup, frames, time, completed) {
  const {runner, fall, preparationSteps} = setup.view.simulation;
  const frameRate = setup.view.frameRate;
  const roles = Object.fromEntries(frames[0].bodies.map(b => [b.id, b.name]));
  const planes = fall.physicsWorld.barriers.map(({name, normal, shift}) => ({
    id: name, normal: normal.arr, point_m: normal.times(shift).arr
  }));
  const attachments = [];
  if (fall.belayerTether) {
    const harness = frames[0].bodies.find(b => b.name === 'belayer').id;
    attachments.push(
      {id:'bolt-pin:belayer', from:['bolt:belayer','centre'], to:['sling:belayer','start']},
      {id:'harness-pin:belayer', from:[harness,'centre'], to:['sling:belayer','finish']});
  }
  const extended = preparationSteps || fall.belayerTether || setup.input.slingLengths;
  return {
    run: {nominalFps: frameRate, requestedDuration_s: setup.duration, lastSolverTime_s: time,
      ...(preparationSteps ? {settledBeforeRelease_s:preparationSteps * runner.stepSize} : {}),
      sourceTimeOrigin_s: 0, outcome: completed ? 'completed' : 'stopped'},
    scene: {roles, planes, attachments},
    rerun: {feature: extended ? 'javascript-fall-v2' : 'javascript-fall-v1', input: {
      release: setup.input, run: {stepSize: runner.stepSize, duration: setup.duration, frameRate},
      forceAverage_s: runner.statistics.forceWindow
    }}
  };
}

/** Open a local file or a single entry from either browser save list.
 * The signature determines the format even if a download was renamed.
 * Browser storage holds strings, so binary entries wrap the file in base64.
 */
async function readSimulationSource(source) {
  if (!Array.isArray(source?.result) && typeof source?.fallcap === 'string') {
    const bytes = Uint8Array.from(atob(source.fallcap), c => c.charCodeAt(0));
    source = new Blob([bytes]);
  }
  let saved, recording;
  if (source instanceof Blob) {
    if (await hasCaptureSignature(source)) {
      const {manifest, frames} = await readFallCapture(source);
      const replay = prepareReplay(frames, manifest.envelope.configuration ?? {}, manifest);
      return {...replay, recording: ReplayExport.original(source)};
    }
    // Re-read the unmodified legacy file only on export. Keeping two
    // decoded copies of a large trajectory in memory would be expensive.
    const data = JSON.parse(await source.text());
    if (data?.format === FallSetupFile.format) return {setup: FallSetupFile.read(data)};
    saved = validateLegacyReplay(data);
    recording = new ReplayExport(async () => FallCaptureWriter.encode(parseLegacyReplay(await source.text())));
  } else {
    // A browser save is small. Preserve raw body strings and producer extras
    // while the viewer restores colors and defaults in a separate copy.
    saved = structuredClone(source);
    recording = new ReplayExport(() => FallCaptureWriter.encode(source));
  }
  return {...prepareReplay(saved?.result, saved?.configuration ?? {}), recording};
}

function replayVector(point) {
  return Array.isArray(point) && point.length === 3 && point.every(Number.isFinite);
}

/** Reconstruct just the planes drawn by the viewer. Starting a simulation
 * here would randomize the release again and require a runnable rope law.
 */
function replayBarriers(settings, planes) {
  if (planes !== undefined) {
    if (!Array.isArray(planes)) throw Error('Invalid scene planes.');
    return planes.map(({id, normal, point_m}) => {
      if (!replayVector(normal) || !replayVector(point_m) || Math.abs(Math.hypot(...normal) - 1) > 1e-6)
        throw Error('Invalid plane geometry.');
      const n = new V(normal);
      return {name: id, normal: n, shift: n.dot(new V(point_m))};
    });
  }
  const barriers = [];
  if (Number.isFinite(settings['wall-angle'])) {
    const angle = Math.PI * settings['wall-angle'] / 180;
    const normal = new V(Math.cos(angle), -Math.sin(angle), 0);
    const distance = settings['belayer-wall-distance'] ?? 0.5;
    barriers.push({name: 'wall', normal, shift: -normal.x * distance});
  }
  if (settings['ground-present'])
    barriers.push({name: 'floor', normal: new V(0, 1, 0), shift: settings['ground-level'] ?? 0});
  return barriers;
}

/** Derive setup statistics only where the recording supplies the inputs.
 * Legacy elongation is the absolute change in contour length, in metres.
 */
function replaySummary(bodies, settings, input) {
  const scenario = input?.format === 'fall-scenario' ? input : undefined;
  const gravity = replayVector(scenario?.gravity_m_s2) ? Math.hypot(...scenario.gravity_m_s2) : GRAVITY_OF_EARTH;
  function weight(name) {
    const point = Array.isArray(scenario?.bodies) && scenario.bodies.find(b => b?.id === name);
    const mass = point?.bare_mass_kg ?? (name === 'belayer' && settings['fixed-anchor'] ? 0 : settings[name+'-weight']);
    if (Number.isFinite(mass)) return mass * gravity;
  }
  const summary = {gravityOnClimber: weight('climber'), gravityOnBelayer: weight('belayer')};
  const climber = bodies.find(b => b.name === 'climber')?.visibleState.position;
  const draw = bodies.findLast(b => b.name === 'quickdraw')?.visibleState.position;
  const rope = bodies.find(b => b.name === 'rope')?.visibleState;
  let length = scenario?.rope?.rest_length_m;
  if (length === undefined && rope?.segmentPositions && Number.isFinite(rope.elongation)) {
    const line = rope.segmentPositions;
    length = -rope.elongation;
    for (let i = 1; i < line.length; i++)
      length += new V(line[i]).minus(new V(line[i-1])).norm();
  }
  if (climber && Number.isFinite(length) && length > 0)
    summary.fallFactor = 2 * Math.max(0, climber[1] - (draw?.[1] ?? 0)) / length;
  return summary;
}

/** Validate the entire display input before replacing the setup screen.
 * Clocks need not start at zero or be uniformly spaced. A stop can fall
 * between samples, so keep its time separate from the last frame's time.
 */
function prepareReplay(frames, configuration = {}, manifest = {}) {
  if (!Array.isArray(frames) || !frames.length) throw Error('No recorded frames.');
  const {scene, run} = manifest;
  let previous = -Infinity;
  for (const frame of frames) {
    if (!Number.isFinite(frame?.time) || frame.time <= previous || !Array.isArray(frame.bodies))
      throw Error('Invalid replay frame or timestamp.');
    previous = frame.time;
    for (const [i, raw] of frame.bodies.entries()) {
      const body = frame.bodies[i] = deserializeObjectSnapshot(raw);
      const state = body.visibleState;
      const valid = body.type === 'point mass' ? replayVector(state?.position) :
        body.type === 'rope' && Array.isArray(state?.segmentPositions) &&
          state.segmentPositions.length && state.segmentPositions.every(replayVector);
      if (!valid) throw Error('Invalid geometry for ' + (body.id ?? 'a recorded object') + '.');
      const role = scene?.roles?.[body.id];
      body.name ??= role ?? body.type;
      FallSimulationView.styleBody(body, role);
      if (![state.radius, state.thickness ?? 0].every(x => Number.isFinite(x) && x >= 0))
        throw Error('Invalid drawing dimensions.');
    }
  }
  const first = frames[0];
  const last = frames.at(-1);
  const fps = run?.nominalFps ?? configuration['frame-rate'];
  const end = run?.lastSolverTime_s ?? configuration['simulation-duration'];
  return {
    result: frames, configuration,
    barriers: replayBarriers(configuration, scene?.planes),
    summary: replaySummary(first.bodies, configuration, manifest.rerun?.input),
    fps: Number.isFinite(fps) && fps > 0 ? fps : frames.length === 1 ? 1 : (frames.length - 1) / (last.time - first.time),
    duration: Number.isFinite(end) ? Math.max(last.time, end) : last.time,
    outcome: run?.outcome, reason: run?.reason
  };
}
