/** Controls the setup forms and requests a preview or run from the layout. */
class SimulationSetupWorkflow {
  /**
   * @param {FallSimulationLayout} layout
   * @param {Partial<ClimbingFallSetup>} defaultSettings initial form values
   */
  constructor(layout, defaultSettings) {
    this.layout = layout;
    layout.setupPreview = new FallSetupPreview();
    const {version, versionDate, ...formDefaults} = defaultSettings;
    this.browserRust = BrowserRust.available;
    // The HTML starts in direct SLS mode for JavaScript-only hosts. Change
    // the reset value as well as the selection, preserving imported models.
    if (this.browserRust && !formDefaults['rope-model']) {
      formDefaults['rope-model'] = 'power-law';
      formDefaults['simulation-engine'] ??= 'wasm';
    }
    this.defaults = formDefaults;
    changeSetupDefaults(this.defaults);
    layout.setupMaskSettings = {version: GLOBALS.version, versionDate: GLOBALS.versionDate};
    document.getElementById('version-info').textContent = `(v${GLOBALS.version} from ${GLOBALS.versionDate})`;
    this.currentStep = 0;
    this.replayRequest = 0;
    this.engine = document.getElementById('simulation-engine');
    this.engineChoices = new Map();
    this.rope = new RopeSetup(document.querySelector('#rope-setup form'), this.browserRust,
      () => this.updateEngines());
    if (this.defaults['simulation-engine']) this.engineChoices.set(this.rope.active, this.engine.value);
    this.engine.addEventListener('input', () => this.engineChoices.set(this.rope.active, this.engine.value));
    this.updateEngines();
    this.nativeReady = this.detectNativeEngine();
    this.steps = Array.from(layout.setupMask.querySelectorAll('.setup-step'), element => ({
      id: element.id,
      form: element.querySelector('form'),
      heading: element.querySelector('.step-header'),
      number: element.querySelector('.step-header-num'),
      done: element.querySelector('.step-done'),
      body: element.querySelector('.step-body')
    }));

    this.steps.forEach((step, index) => {
      step.number.textContent = `${index + 1}.`;
      step.form.addEventListener('submit', event => {
        event.preventDefault();
        if (index === this.currentStep) this.advance();
      });
      for (const button of step.form.querySelectorAll('.back-button')) {
        button.addEventListener('click', event => {
          if (index === this.currentStep) this.goBack();
          else event.preventDefault();
        });
      }
      step.form.addEventListener('input', event => this.drawPreview(index, event.target.id));
      // Read the fields after the browser has restored their defaults.
      step.form.addEventListener('reset', () => setTimeout(() => {
        if (step.id === 'basic-setup') this.clearDrawRows();
        if (step.id === 'rope-setup') this.rope.reset();
        if (step.id === 'simulation-start') {
          if (this.rope.active === this.defaults['rope-model'])
            this.engineChoices.set(this.rope.active, this.defaults['simulation-engine']);
          else this.engineChoices.delete(this.rope.active);
        }
        this.updateEngines();
        this.drawPreview(index);
      }, 0));
      step.done.style.opacity = '0';
      if (index > 0) step.body.style.display = 'none';

      if (step.id === 'saved-configs') this.bindSavedResults();
    });
    this.bindSetupDownload();
    this.drawPreview(0);
  }

  /** Static HTTP hosting can run the worker. Only fall serve identifies
   * itself as a native solver. Opening the HTML file needs neither host.
   */
  async detectNativeEngine() {
    if (!['localhost','127.0.0.1'].includes(location.hostname) || typeof DecompressionStream !== 'function') return;
    try {
      const reply = await fetch('/api/v1', {cache:'no-store', headers:{Accept:'application/json'}, signal:AbortSignal.timeout(3000)});
      const api = reply.ok && await reply.json();
      if (api.service !== 'fall' || api.version !== 1 || api.runs !== '/api/v1/runs') return;
      this.nativeVersions = api.scenarioVersions ?? [1,2,3];
      if (!this.browserRust && api.fit === '/api/v1/fit' && this.nativeVersions.includes(6)) {
        this.rope.enableNativeFit();
        // The probe can finish after the user edits or imports a setup.
        // Never replace an active draft or a model already submitted.
        if (!this.defaults['rope-model'] && !this.rope.edited &&
            this.currentStep <= SETUP_MASK_STEPS.order.indexOf('rope-setup')) {
          changeSetupDefaults({'rope-model': 'power-law'});
          this.rope.reset();
          this.drawPreview(this.currentStep);
        }
      }
      this.updateEngines();
      if (this.engine.isConnected && this.steps[this.currentStep].id === 'simulation-start') this.validateEngine();
    } catch {
      // An ordinary local static server also serves the browser engine.
    }
  }

  /** Remember explicit engine choices by model. The first compatible option
   * gives JavaScript for linear/SLS and browser Rust for a new power-law fit.
   */
  updateEngines() {
    const model = this.rope.active;
    const options = [...this.engine.options];
    const compatible = compatibleEngines(model);
    const settle = document.getElementById('settle-rope').checked && document.getElementById('slack').valueAsNumber > 0;
    const requiredVersion = settle ? 6 : document.getElementById('belayer-fixed').checked ? 5 :
      model === 'power-law' ? 4 : document.getElementById('draw-slings').checked ? 2 : 1;
    const hosts = {
      javascript: true,
      wasm: this.browserRust,
      native: this.nativeVersions?.includes(requiredVersion)
    };
    for (const option of options) option.disabled = !compatible.includes(option.value) || !hosts[option.value];
    const preferred = this.engineChoices.get(model);
    const enabled = options.filter(option => !option.disabled);
    this.engine.value = enabled.find(option => option.value === preferred)?.value ?? enabled[0]?.value ?? '';
  }

  /** Never substitute a different rope model to accommodate another host. */
  engineFallback() {
    const preferred = this.engineChoices.get(this.rope.active);
    if (!preferred || preferred === this.engine.value || !this.engine.value) return '';
    const saved = [...this.engine.options].find(option => option.value === preferred);
    return `${saved.textContent} is unavailable here. Selected ${this.engine.selectedOptions[0].textContent} for this rope.`;
  }

  /** Explain the options available for this model on the current page. */
  engineHint() {
    if (this.rope.active === 'linear') return 'The linear spring runs in JavaScript.';
    if (this.rope.nativeFit && this.rope.active === 'power-law')
      return 'The local Rust service fits the rope and runs the fall on this computer.';
    if (!this.browserRust) return 'Browser Rust needs WebAssembly, workers and the simulator’s worker files.';
    if (!this.engine.querySelector('option[value="native"]').disabled)
      return 'Rust in browser uses WebAssembly. Rust on this computer runs the local executable.';
    if (this.nativeVersions) return 'Update fall serve to run this setup on this computer.';
    return 'Rust in browser uses WebAssembly. For native Rust, start fall serve and open the address it prints.';
  }

  validateEngine() {
    const select = this.engine;
    let problem = '';
    if (!select.value || select.selectedOptions[0].disabled) {
      problem = 'Choose an engine available on this host.';
    } else if (select.value !== 'javascript') {
      try { this.layout.setupPreview.spatialScenario(); } catch (error) { problem = error.message; }
    }
    if (this.layout.setupPreview.tetherProblem) problem = this.layout.setupPreview.tetherProblem;
    select.setCustomValidity(problem);
    document.getElementById('engine-status').textContent = problem || this.engineFallback() || this.engineHint();
    return !problem;
  }

  /** Preview with defaults for the remaining forms while retaining submitted settings. */
  drawPreview(index, changedId) {
    if (index !== this.currentStep) return;
    const fixed = document.getElementById('fixed-anchor');
    const tether = document.getElementById('belayer-fixed');
    // Keep a valid draft for switching back. The setup file always stores
    // a level, so discard an invalid edit before hiding its validation.
    const ground = document.getElementById('ground-present').checked;
    const level = document.getElementById('ground-level');
    if (!ground && !level.disabled && !level.validity.valid) level.value = level.defaultValue;
    level.disabled = !ground;
    for (const row of document.querySelectorAll('.ground-setting')) row.hidden = !ground;
    if (changedId === fixed.id && fixed.checked) tether.checked = false;
    if (changedId === tether.id && tether.checked) fixed.checked = false;
    if (['basic-setup', 'draw-setup'].includes(this.steps[index].id)) this.updateEngines();
    if (this.steps[index].id === 'draw-setup') this.updateSlingRows();
    if (['draw-number', 'last-draw-height', 'climber-sideways'].includes(changedId)) this.clearDrawRows();
    const settings = fillWithRemainingSteps(index, this.layout.setupMaskSettings, this.defaults);
    // The preview clamps incomplete edits to a feasible height. Require
    // an explicit correction before accepting a bolt below the floor.
    const belowFloor = input => ground && input.valueAsNumber < settings['ground-level'];
    const last = document.getElementById('last-draw-height');
    last.setCustomValidity(settings['draw-number'] && belowFloor(last) ?
      'Place the last draw at or above the ground.' : '');
    for (const input of document.querySelectorAll('#draw-setup input[id$="-height"]'))
      input.setCustomValidity(belowFloor(input) ? 'Place this draw at or above the ground.' : '');
    this.layout.prepareAndStartSimulation(false, settings);
    const {tetherSpan, tetherProblem} = this.layout.setupPreview;
    for (const row of document.querySelectorAll('.belayer-mount')) {
      row.hidden = !tether.checked;
      const input = row.querySelector('input');
      if (input) input.disabled = row.hidden;
    }
    const height = document.getElementById('belayer-bolt-height');
    const lowBolt = tether.checked && belowFloor(height);
    height.setCustomValidity(lowBolt ? tetherProblem : '');
    document.getElementById('belayer-sling-length').setCustomValidity(lowBolt ? '' : tetherProblem);
    document.getElementById('belayer-span').textContent = tetherSpan === null ? '' :
      'Initial distance to the harness is ' + tetherSpan.toFixed(3) + ' m. ' + tetherProblem;
    if (this.steps[index].id === 'simulation-start') this.validateEngine();
    const preview = this.layout.fallSimulation.preview();
    for (const manager of this.layout.previewManagers)
      manager.drawSnapshot(preview, 0);
    if (this.steps[index].id === 'physics-setup') this.updatePhysicsStepHint();
  }

  /** Inform the user how far a segment could move in one integration step. */
  updatePhysicsStepHint() {
    const hint = document.getElementById('physics-step-size-info');
    const fall = this.layout.fallSimulation;
    if (!hint || !fall) return;
    const {ropeSegments, ropeMass, segmentLength, minSegmentLength} = fall.summary;
    const percentage = numToStr(100 * minSegmentLength / segmentLength) + ' %';
    const segmentMass = ropeMass / ropeSegments;
    const speedChange = fall.stepSize * 5000 / segmentMass; // Assumes 5 kN.
    const movement = fall.stepSize * 50 / 3.6; // Assumes 50 km/h.
    hint.textContent = `If you assume that the attained speeds of the objects in the simulation do not exceed 50 km/h, then one rope segment may move by at most ${
      numToUnitStr(movement, 'm', 1)} during one simulation step of length ${
      numToUnitStr(fall.stepSize, 's', 1)}. If this value exceeds ${percentage} of the rope segment length, that is, ${
      numToUnitStr(minSegmentLength, 'm', 1)}, instabilities in the simulation may occur. If the attained forces do not exceed 5 kN, then one rope segment's speed may increase by at most ${
      numToUnitStr(speedChange, 'm', 1)}/s during one simulation step. This value should also be of a reasonable size.`;
  }

  /** Validate the active step and either reveal the next form or start the fall. */
  advance() {
    const ropeStep = this.steps[this.currentStep].id === 'rope-setup';
    if (ropeStep && this.rope.active === 'power-law' && !this.rope.fit) return;
    verifySetupMaskStep(this.currentStep, this.layout.setupMaskSettings);
    if (ropeStep && this.rope.fit) this.layout.setupMaskSettings['rope-fit'] = this.rope.fit;
    if (this.currentStep === this.steps.length - 1) {
      if (!this.validateEngine()) return;
      this.layout.runSetup = FallSetupFile.fromForm(this.layout.setupMaskSettings, this.rope);
      this.layout.prepareAndStartSimulation();
      return;
    }
    const previous = this.steps[this.currentStep++];
    if (previous.id === 'saved-configs') {
      this.replayRequest++;
      this.replayStatus.textContent = this.replayHint;
    }
    previous.heading.style.color = '#4d884e';
    previous.done.style.opacity = '1';
    previous.body.style.display = 'none';

    const next = this.steps[this.currentStep];
    if (next.id === 'simulation-start') document.getElementById('setup-export-status').textContent = '';
    if (next.id === 'draw-setup' || next.id === 'distance-setup') this.populateDrawRows(next);
    if (['draw-setup', 'distance-setup', 'physics-setup', 'simulation-start'].includes(next.id))
      this.drawPreview(this.currentStep);
    next.body.style.display = 'block';
    next.heading.scrollIntoView();
  }

  /** Discard the current step's settings before returning to the preceding form. */
  goBack() {
    if (this.currentStep === 0) return;
    deleteSetupMaskStepSettings(this.currentStep, this.layout.setupMaskSettings);
    this.steps[this.currentStep--].body.style.display = 'none';
    const previous = this.steps[this.currentStep];
    previous.heading.style.color = 'black';
    previous.done.style.opacity = '0';
    previous.body.style.display = 'block';
    previous.heading.scrollIntoView();
  }

  /** Only the generated rows depend on the draw count. */
  resetDrawRows(step) {
    const table = step.form.querySelector('.step-form-table');
    table.querySelectorAll('.generated-draw').forEach(row => row.remove());
    return table;
  }

  clearDrawRows() {
    for (const step of this.steps)
      if (step.id === 'draw-setup' || step.id === 'distance-setup') this.resetDrawRows(step);
  }

  /** Build the position and wall-distance forms from the same row template. */
  populateDrawRows(step) {
    // On Back followed by Next the current rows still contain the edits.
    // Clear them only when their source geometry or the loaded setup changes.
    if (step.form.querySelector('input[id^="draw-0-"]')) return;
    const settings = this.layout.setupMaskSettings;
    const count = settings['draw-number'];
    const table = this.resetDrawRows(step);
    table.style.marginBottom = '1em';
    if (count === 0) {
      appendEmptyTableRow(table, 2, 'No quickdraws are clipped.').classList.add('generated-draw');
      return;
    }
    for (let index = 0; index < count; index++) {
      const number = index + 1;
      const {height, sideways, wallDistance, slingLength} = quickdrawDefaults(index, settings, this.defaults);
      if (step.id === 'draw-setup') {
        this.appendDrawField(table, index, 'height', `Height of draw ${number}:`, height, number === count);
        this.appendDrawField(table, index, 'sideways', `Sideways shift of draw ${number}:`, sideways);
        this.appendDrawField(table, index, 'sling-length', `Sling length of draw ${number}:`, slingLength);
      } else {
        this.appendDrawField(table, index, 'wall-distance', `Wall distance of draw ${number}:`, wallDistance);
      }
    }
    this.updateSlingRows();
  }

  /** Keep inactive lengths in the form for switching back. Disable them
   * while hidden so an incomplete edit cannot block a fixed-draw run.
   */
  updateSlingRows() {
    const enabled = document.getElementById('draw-slings').checked;
    for (const input of document.querySelectorAll('#draw-setup input[id$="-sling-length"]')) {
      input.disabled = !enabled;
      input.closest('tr').hidden = !enabled;
    }
  }

  /** Create a labeled numeric field with matching initial and reset values. */
  appendDrawField(table, index, field, text, value, disabled = false) {
    const id = `draw-${index}-${field}`;
    const row = document.createElement('tr');
    row.className = 'generated-draw';
    const label = document.createElement('label');
    label.htmlFor = id;
    label.textContent = text;
    const labelCell = document.createElement('td');
    labelCell.append(label);
    const input = document.getElementById(DRAW_INPUT_TEMPLATES[field]).cloneNode();
    input.hidden = false;
    input.id = id;
    if (disabled) input.setAttribute('disabled', 'disabled');
    input.value = value;
    input.defaultValue = value;
    const units = document.createElement('span');
    units.textContent = ' meters';
    const inputCell = document.createElement('td');
    inputCell.append(input, units);
    row.append(labelCell, inputCell);
    table.append(row);
  }

  /** Download before running, even if a particular host cannot simulate
   * the selected mesh. Only the editable controls belong in this file.
   */
  bindSetupDownload() {
    const button = document.getElementById('download-setup');
    const status = document.getElementById('setup-export-status');
    button.addEventListener('click', () => {
      status.textContent = '';
      for (const input of button.form.querySelectorAll('input[type="number"]'))
        if (!input.reportValidity()) return;
      try {
        const setup = FallSetupFile.fromForm(this.layout.setupMaskSettings, this.rope);
        FallSetupFile.read(setup);
        SimulationStorageManager.saveSetup(setup);
      } catch (error) {
        status.textContent = 'Could not save setup. ' + error.message;
      }
    });
  }

  /** Stage a fresh preview before changing the current forms. The restored
   * manufacturer fields then go through the ordinary estimator or worker.
   */
  applySetup(settings) {
    const model = settings['rope-model'];
    if (model === 'power-law' && !this.browserRust && !this.rope.nativeFit)
      throw Error('This setup needs the WebAssembly fitter or a local Rust service with fitting support.');
    const preview = new FallSetupPreview();
    const inputs = {...settings};
    if (settings['sls-estimate']) {
      const estimate = RopeSetup.estimateValues(...this.rope.fields.map(field => settings[field.id]));
      inputs['elasticity-constant'] = ensureLimitsMet(this.rope.compliance, estimate.weighted);
    }
    preview.prepare(inputs);

    this.clearDrawRows();
    this.defaults = settings;
    changeSetupDefaults(settings);
    this.layout.setupMaskSettings = {version: GLOBALS.version, versionDate: GLOBALS.versionDate};
    this.layout.setupPreview = preview;
    this.rope.loadSetup(settings);
    this.engineChoices.clear();
    this.engineChoices.set(model, settings['simulation-engine']);
    this.updateEngines();
    const status = document.getElementById('setup-import-status');
    status.hidden = false;
    status.textContent = ('Setup loaded. Review or edit the inputs before starting. ' + this.engineFallback()).trim();
    this.advance();
    this.drawPreview(this.currentStep);
  }

  bindSavedResults() {
    document.getElementById('uiaa-norm-fall-setup').addEventListener('click', () => {
      this.clearDrawRows();
      document.getElementById('setup-import-status').hidden = true;
      this.defaults = UIAA_NORM_FALL_SETUP;
      changeSetupDefaults(this.defaults);
      const ropeStep = SETUP_MASK_STEPS.order.indexOf('rope-setup');
      while (this.currentStep < ropeStep) this.advance();
      this.drawPreview(this.currentStep);
    });
    this.renderSavedResults(true);
    this.renderSavedResults(false);
    this.replayStatus = document.getElementById('simulation-file-loader-text');
    this.replayHint = this.replayStatus.textContent;
    document.getElementById('simulation-file-loader').addEventListener('change', event => {
      const file = event.target.files?.[0];
      if (!file) return;
      event.target.value = ''; // Allow selecting the same file after an error.
      this.openSource(file);
    });
  }

  /** A large capture may still be inflating when another file or setup is chosen. */
  async openSource(source, options) {
    const request = ++this.replayRequest;
    this.replayStatus.textContent = 'Loading…';
    try {
      const loaded = await readSimulationSource(source);
      if (loaded.setup?.['simulation-engine'] === 'native' ||
          (!this.browserRust && loaded.setup?.['rope-model'] === 'power-law')) await this.nativeReady;
      if (request !== this.replayRequest) return;
      if (loaded.setup) this.applySetup(loaded.setup);
      else this.layout.displaySavedResult(loaded, options);
    } catch (error) {
      if (request === this.replayRequest)
        this.replayStatus.textContent = 'Could not open file or saved result. ' + error.message;
    }
  }

  /** Render one storage list and refresh it after a deletion. */
  renderSavedResults(automatic) {
    const table = document.getElementById(automatic ? 'load-auto-saved-results' : 'load-saved-results');
    const results = automatic ? SimulationStorageManager.autoSavedResults : SimulationStorageManager.savedResults;
    table.replaceChildren(table.rows[0]);
    table.style.marginBottom = '1em';
    if (results.length === 0) {
      appendEmptyTableRow(table, 3, `No ${automatic ? 'automatically ' : ''}saved simulation results are available.`);
      return;
    }
    results.forEach((saved, index) => {
      const date = new Date(saved?.date).toLocaleString(undefined, {
        year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit'
      });
      const size = numToUnitStr(JSON.stringify(saved).length, 'Byte', 1);
      const prefix = typeof saved?.name === 'string' ? `${saved.name}, s` : 'S';
      const description = `${prefix}aved on ${date} (${size})`;

      const row = document.createElement('tr');
      const descriptionCell = row.insertCell();
      descriptionCell.textContent = description;
      const load = document.createElement('button');
      load.type = 'button';
      load.textContent = 'Load';
      load.addEventListener('click', () => {
        const userName = automatic ? null : saved?.name ?? null;
        this.openSource(saved, {automatic, userName});
      });
      row.insertCell().append(load);
      const remove = createIconButton('delete', 'Delete forever (cannot be undone)');
      remove.addEventListener('click', () => {
        if (!confirm(`The simulation result\n${description}\nwill be deleted permanently.`)) return;
        if (automatic) SimulationStorageManager.deleteAutoSavedResult(index);
        else SimulationStorageManager.deleteSavedResult(index);
        this.renderSavedResults(automatic);
      });
      row.insertCell().append(remove);
      table.append(row);
    });
  }
}

/** Append a message spanning all columns of a setup table. */
function appendEmptyTableRow(table, columns, text) {
  const row = document.createElement('tr');
  const cell = row.insertCell();
  cell.colSpan = columns;
  cell.classList.add('fullwidth-text');
  cell.textContent = text;
  table.append(row);
  return row;
}
