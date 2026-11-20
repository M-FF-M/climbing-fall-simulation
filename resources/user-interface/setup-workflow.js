/** Controls the setup forms and requests a preview or run from the layout. */
class SimulationSetupWorkflow {
  /**
   * @param {FallSimulationLayout} layout
   * @param {Partial<ClimbingFallSetup>} defaultSettings initial form values
   */
  constructor(layout, defaultSettings) {
    this.layout = layout;
    const {version, versionDate, ...formDefaults} = defaultSettings;
    this.defaults = formDefaults;
    changeSetupDefaults(this.defaults);
    layout.setupMaskSettings = {version: GLOBALS.version, versionDate: GLOBALS.versionDate};
    document.getElementById('version-info').textContent = `(v${GLOBALS.version} from ${GLOBALS.versionDate})`;
    this.currentStep = 0;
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
      step.form.addEventListener('reset', event => setTimeout(() => this.drawPreview(index, event.target.id), 0));
      this.drawPreview(0);
      step.done.style.opacity = '0';
      if (index > 0) step.body.style.display = 'none';

      if (step.id === 'saved-configs') this.bindSavedResults();
      if (step.id === 'rope-setup') this.bindRopeManufacturerFields(index);
    });
  }

  /** Preview with defaults for the remaining forms while retaining submitted settings. */
  drawPreview(index, changedId) {
    if (index !== this.currentStep) return;
    if (['draw-number', 'last-draw-height', 'climber-sideways'].includes(changedId)) {
      const drawStep = this.steps.findIndex(step => step.id === 'draw-setup');
      if (drawStep > index) this.resetDrawRows(this.steps[drawStep]);
    }
    const settings = fillWithRemainingSteps(index, this.layout.setupMaskSettings, this.defaults);
    this.layout.prepareAndStartSimulation(false, settings);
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
    verifySetupMaskStep(this.currentStep, this.layout.setupMaskSettings);
    if (this.currentStep === this.steps.length - 1) {
      this.layout.prepareAndStartSimulation();
      return;
    }
    const previous = this.steps[this.currentStep++];
    previous.heading.style.color = '#4d884e';
    previous.done.style.opacity = '1';
    previous.body.style.display = 'none';

    const next = this.steps[this.currentStep];
    if (next.id === 'draw-setup' || next.id === 'distance-setup') this.populateDrawRows(next);
    if (next.id === 'physics-setup') this.drawPreview(this.currentStep);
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

  /** Keep the five static rows above the generated quickdraw inputs. */
  resetDrawRows(step) {
    const table = step.form.querySelector('.step-form-table');
    table.replaceChildren(...Array.from(table.rows).slice(0, 5));
    return table;
  }

  /** Build the position and wall-distance forms from the same row template. */
  populateDrawRows(step) {
    const settings = this.layout.setupMaskSettings;
    const count = settings['draw-number'];
    const table = this.resetDrawRows(step);
    table.style.marginBottom = '1em';
    if (count === 0) {
      appendEmptyTableRow(table, 2, 'There is nothing to do here, as you specified that no draws have been clipped.');
      return;
    }
    for (let index = 0; index < count; index++) {
      const number = index + 1;
      const {height, sideways, wallDistance} = quickdrawDefaults(index, settings, this.defaults);
      if (step.id === 'draw-setup') {
        this.appendDrawField(table, `draw-${index}-height`, `Height of draw ${number}:`, -2, 50, height, number === count);
        this.appendDrawField(table, `draw-${index}-sideways`, `Sideways shift of draw ${number}:`, -25, 25, sideways);
      } else {
        this.appendDrawField(table, `draw-${index}-wall-distance`, `Wall distance of draw ${number}:`, 0.01, 10, wallDistance);
      }
    }
  }

  /** Create a labeled numeric field with matching initial and reset values. */
  appendDrawField(table, id, text, min, max, value, disabled = false) {
    const row = document.createElement('tr');
    const label = document.createElement('label');
    label.htmlFor = id;
    label.textContent = text;
    const labelCell = document.createElement('td');
    labelCell.append(label);
    const input = document.createElement('input');
    input.id = id;
    input.type = 'number';
    input.min = min;
    input.max = max;
    input.step = '0.01';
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

  bindSavedResults() {
    document.getElementById('uiaa-norm-fall-setup').addEventListener('click', () => {
      this.defaults = UIAA_NORM_FALL_SETUP;
      changeSetupDefaults(this.defaults);
      const ropeStep = SETUP_MASK_STEPS.order.indexOf('rope-setup');
      while (this.currentStep < ropeStep) this.advance();
      this.drawPreview(this.currentStep);
    });
    this.renderSavedResults(true);
    this.renderSavedResults(false);
    document.getElementById('simulation-file-loader').addEventListener('change', async event => {
      const file = event.target.files?.[0];
      if (!file) return;
      const status = document.getElementById('simulation-file-loader-text');
      status.textContent = 'Please wait, loading…';
      try {
        const saved = JSON.parse(await file.text());
        restoreResultColors(saved.result);
        this.layout.displaySavedResult(saved);
      } catch (error) {
        console.error('Failed to read/parse JSON:', error);
        status.textContent = 'Failed to parse file.';
      }
    });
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
      const date = new Date(saved.date).toLocaleString(undefined, {
        year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit'
      });
      const size = numToUnitStr(JSON.stringify(saved).length, 'Byte', 1);
      const prefix = typeof saved.name === 'string' ? `${saved.name}, s` : 'S';
      const description = `${prefix}aved on ${date} (${size})`;

      const row = document.createElement('tr');
      const descriptionCell = row.insertCell();
      descriptionCell.textContent = description;
      const load = document.createElement('button');
      load.type = 'button';
      load.textContent = 'Load';
      load.addEventListener('click', () => {
        const userName = automatic ? null : saved.name ?? null;
        this.layout.displaySavedResult(saved, {automatic: userName === null, userName});
      });
      row.insertCell().append(load);
      const remove = createIconButton('delete_forever', 'Delete forever (cannot be undone)');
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

  /** Toggle direct compliance input and keep the manufacturer estimate up to date. */
  bindRopeManufacturerFields(index) {
    const toggle = document.getElementById('change-elasticity-setup');
    const compliance = document.getElementById('elasticity-constant');
    const hint = document.getElementById('elasticity-constant-hint');
    const impact = document.getElementById('impact-force');
    const staticStretch = document.getElementById('static-elongation');
    const dynamicStretch = document.getElementById('dynamic-elongation');
    const update = () => {
      if (index !== this.currentStep) return;
      const {staticCompliance, dynamicCompliance, weightedCompliance} = estimateRopeCompliance(
        readNumberFromInput(impact, 'float') * 1000,
        readNumberFromInput(staticStretch, 'float') / 100,
        readNumberFromInput(dynamicStretch, 'float') / 100
      );
      const formatCompliance = value => Math.round(1000 * 1000 * value) / 1000;
      compliance.value = formatCompliance(weightedCompliance);
      hint.innerHTML = `The static elongation leads to an approximate elasticity constant of ${
        formatCompliance(staticCompliance)}&times;10<sup>-3</sup> per Newton. The dynamic elongation and impact force lead to an approximate elasticity constant of ${
        formatCompliance(dynamicCompliance)}&times;10<sup>-3</sup> per Newton. A weighted average of the two will be used as elasticity constant (30 % weight on static value, 70 % weight on dynamic value).`;
    };
    toggle.addEventListener('click', () => {
      if (index !== this.currentStep) return;
      const table = this.steps[index].form.querySelector('.step-form-table');
      if (table.classList.toggle('rope-manufacturer-info')) {
        toggle.textContent = 'Enter elasticity constant directly';
        compliance.setAttribute('disabled', 'disabled');
        impact.scrollIntoView();
        update();
      } else {
        toggle.textContent = 'Enter rope manufacturer data';
        compliance.removeAttribute('disabled');
        hint.textContent = '';
        toggle.scrollIntoView();
      }
    });
    for (const input of [impact, staticStretch, dynamicStretch])
      input.addEventListener('input', update);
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
}
