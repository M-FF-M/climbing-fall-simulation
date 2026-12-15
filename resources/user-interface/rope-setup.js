/** Model-specific rope controls for one visit to the setup screen.
 * The two rating forms share labels and units, but each keeps its own draft.
 * Keep the raw input strings so even a temporarily blank field survives a switch.
 */
class RopeSetup {
  constructor(form, canFit, onModelChange) {
    this.form = form;
    this.model = form.querySelector('#rope-model');
    this.compliance = form.querySelector('#elasticity-constant');
    this.toggle = form.querySelector('#change-elasticity-setup');
    this.fields = ROPE_RATING_INPUTS.map(id => form.querySelector('#' + id));
    this.initialCompliance = this.compliance.defaultValue;
    this.initialRatings = this.fields.map(f => f.defaultValue);
    this.defaultEstimate = false;
    this.status = form.querySelector('#fit-status');
    this.table = form.querySelector('#fit-ratings');
    this.retry = form.querySelector('#fit-retry');
    this.model.querySelector('[value="power-law"]').disabled = !canFit;
    form.querySelector('#power-law-unavailable').hidden = canFit;
    form.addEventListener('input', () => { this.edited = true; }, {once: true});
    this.model.addEventListener('input', () => {
      this.switchModel();
      onModelChange();
    });
    this.toggle.addEventListener('click', () => {
      this.edited = true;
      if (!this.estimate) this.direct.sls = this.compliance.value;
      this.estimate = !this.estimate;
      this.refresh();
    });
    this.retry.addEventListener('click', () => this.scheduleFit());
    for (const field of this.fields) field.addEventListener('input', () => {
      if (this.active === 'power-law') this.scheduleFit();
      else if (this.active === 'sls' && this.estimate) this.updateEstimate();
    });
    this.reset();
  }

  /** Only the local service can supply a fit without a browser worker. */
  enableNativeFit() {
    this.nativeFit = true;
    this.model.querySelector('[value="power-law"]').disabled = false;
    this.form.querySelector('#power-law-unavailable').hidden = true;
  }

  /** File inputs become reset values for the active model only. A second
   * import must not inherit hidden values or a fit from the first file.
   */
  loadSetup(settings) {
    this.defaultEstimate = settings['sls-estimate'] ?? false;
    this.compliance.defaultValue = settings['elasticity-constant'] ?? this.initialCompliance;
    this.fields.forEach((field, i) => {
      field.defaultValue = settings[field.id] ?? this.initialRatings[i];
      field.value = field.defaultValue;
    });
    this.reset();
  }

  /** Called after the form restores its original values, including the model. */
  reset() {
    this.estimate = this.defaultEstimate;
    this.cached = null;
    this.direct = {linear: this.initialCompliance, sls: this.initialCompliance};
    this.ratings = {sls: this.initialRatings, 'power-law': this.initialRatings};
    this.active = this.model.value;
    if (this.active === 'power-law' || this.estimate)
      this.ratings[this.active] = this.fields.map(f => f.defaultValue);
    else this.direct[this.active] = this.compliance.defaultValue;
    this.refresh();
  }

  switchModel() {
    if (this.active === this.model.value) return;
    if (!this.compliance.disabled) this.direct[this.active] = this.compliance.value;
    if (this.active !== 'linear') this.ratings[this.active] = this.fields.map(f => f.value);
    this.active = this.model.value;
    if (this.active !== 'linear')
      this.fields.forEach((f,i) => { f.value = this.ratings[this.active][i]; });
    this.refresh();
  }

  refresh() {
    const power = this.active === 'power-law';
    const sls = this.active === 'sls';
    const estimating = sls && this.estimate;
    const descriptions = {
      linear: 'JavaScript only. The spring force is proportional to the strain. Enter the elasticity constant directly.',
      sls: 'JavaScript or Rust. The SLS model combines elastic stretch with delayed recovery. The stiffness split and relaxation time are fixed.',
      'power-law': 'Rust only. The fitter simulates a 1D fall with an 80 kg mass. It starts with spring exponent p = 1.25 and tries other exponents if needed. Impact force and dynamic elongation take priority.'
    };
    this.form.querySelector('#rope-model-info').textContent = descriptions[this.active];
    this.form.querySelector('#sls-estimate-row').hidden = !sls;
    this.form.querySelector('#sls-estimate-help').hidden = !sls;
    this.toggle.textContent = estimating ? 'Enter SLS elasticity directly' : 'Estimate SLS elasticity from manufacturer data';
    this.toggle.setAttribute('aria-expanded', String(estimating));
    for (const row of this.form.querySelectorAll('.rope-manufacturer-info')) row.hidden = !(power || estimating);
    for (const row of this.form.querySelectorAll('.rope-compliance')) row.hidden = power;
    for (const field of this.fields) {
      field.disabled = !(power || estimating);
      field.required = !field.disabled;
    }
    this.compliance.disabled = power || estimating;
    this.compliance.required = !this.compliance.disabled;
    this.form.querySelector('#elasticity-constant-hint').textContent = '';
    this.form.querySelector('#power-law-result').hidden = !power;
    if (power) {
      this.scheduleFit();
    } else {
      this.cancelFit();
      this.allowNext(true);
      if (estimating) this.updateEstimate();
      else this.compliance.value = this.direct[this.active];
    }
  }

  /** The original SLS shortcut combines two compliance estimates in 1/N.
   * Preserve its rounding to the input's displayed units (10^-3/N).
   */
  static estimateValues(impact, dynamic, gauge) {
    const values = estimateRopeCompliance(impact * 1000, gauge / 100, dynamic / 100);
    const display = value => Math.round(1e6 * value) / 1000;
    return {weighted: display(values.weightedCompliance), gauge: display(values.staticCompliance),
      dynamic: display(values.dynamicCompliance)};
  }

  updateEstimate() {
    const values = RopeSetup.estimateValues(...this.fields.map(f => readNumberFromInput(f, 'float')));
    this.compliance.value = values.weighted;
    this.form.querySelector('#elasticity-constant-hint').textContent =
      `The SLS estimate combines 30% of the static estimate (${values.gauge}) ` +
      `and 70% of the dynamic estimate (${values.dynamic}), in the units above.`;
  }

  allowNext(ready) {
    for (const button of this.form.querySelectorAll('button[type="submit"]')) button.disabled = !ready;
  }

  cancelFit() {
    clearTimeout(this.timer);
    this.request?.abort();
    this.request = null;
    this.worker?.terminate();
    this.worker = null;
    this.fit = null;
  }

  scheduleFit() {
    this.cancelFit();
    this.allowNext(false);
    this.retry.hidden = this.table.hidden = true;
    const [impactForceKN, dynamicPercent, staticPercent] = this.fields.map(f => f.valueAsNumber);
    const ratings = {impactForceKN, dynamicPercent, staticPercent};
    const invalid = this.fields.find(f => !f.validity.valid || !(f.valueAsNumber > 0));
    if (invalid) {
      this.status.textContent = invalid.labels[0].textContent + ' ' +
        (invalid.validationMessage || 'Enter a value greater than zero.');
      return;
    }
    if (this.cached && Object.keys(ratings).every(k => ratings[k] === this.cached.ratings[k])) {
      this.showFit(this.cached);
      return;
    }
    this.status.textContent = 'Fitting the power-law rope… Trying several exponents can take a few seconds.';
    // Let a user finish typing a decimal before starting the bounded search.
    this.timer = setTimeout(() => this.startFit(ratings), 300);
  }

  async startFit(ratings) {
    // A native request may finish after a rating edit or model switch.
    // Ignore both its success and its error once a new request owns the form.
    let request;
    try {
      if (this.nativeFit) {
        request = new AbortController();
        this.request = request;
        const response = await fetch('/api/v1/fit', {
          method: 'POST', headers: {'Content-Type':'application/json'},
          body: JSON.stringify(ratings), signal: request.signal
        });
        const data = await response.json();
        if (request !== this.request) return;
        if (!response.ok) this.failFit(data.error || 'The local fitter is unavailable.');
        else this.showFit({ratings, ...data});
        this.request = null;
        return;
      }
      const worker = BrowserRust.fitWorker();
      this.worker = worker;
      worker.onerror = worker.onmessageerror = () => {
        if (worker === this.worker) this.failFit('Could not load or read the power-law fitter.');
      };
      worker.onmessage = ({data}) => {
        // A message may already be queued when an edit cancels the worker.
        if (worker !== this.worker) return;
        this.cancelFit();
        if (data.error) this.failFit(data.error);
        else if (data.status === 'InvalidInput') this.failFit('Check the three manufacturer ratings.');
        else if (data.status === 'NumericallyInconclusive')
          this.failFit('The fitter could not find a usable first catch. Check the ratings or choose another model.');
        else this.showFit({ratings, ...data});
      };
      worker.postMessage(ratings);
    } catch (error) {
      if (!request || request === this.request) this.failFit(error.message);
    }
  }

  failFit(message) {
    this.cancelFit();
    this.status.textContent = 'Power-law fit failed. ' + message;
    this.retry.hidden = false;
  }

  showFit(fit) {
    this.cached = this.fit = fit;
    const messages = {
      Matched: 'The power-law fit matches all three ratings.',
      DynamicMatch: 'The power-law fit matches impact force and dynamic elongation. Static elongation differs.',
      Approximate: 'Approximate power-law fit. The search could not match both dynamic ratings within tolerance.'
    };
    // Display the actual spring power. A successful alternative can give
    // a different rebound even if the three ratings agree equally well.
    const power = fit.material.exponent;
    const choice = power === 1.25 ? ' The spring exponent is p = 1.25.' :
      ' The fitter selected p = ' + power.toFixed(2) + ' after p = 1.25 missed at least one rating.';
    this.status.textContent = messages[fit.status] + choice +
      (fit.outsideIftRatingRanges ? ' The fit extrapolates beyond the measured IFT rating ranges.' : '');
    const {predicted, residuals} = fit;
    const rows = [
      [predicted.impactForceKN, residuals.impactForceKN, 'kN', 'kN'],
      [predicted.staticPercent, residuals.staticPp, '%', 'pp'],
      [predicted.dynamicPercent, residuals.dynamicPp, '%', 'pp']
    ];
    rows.forEach(([prediction, error, unit, errorUnit], i) => {
      const cells = this.table.tBodies[0].rows[i].cells;
      cells[1].textContent = prediction.toFixed(3) + ' ' + unit;
      // Suppress roundoff at display precision. The exact signed difference
      // remains available on hover and in the saved configuration.
      const signed = Math.abs(error) < 0.0005 ? '≈ 0' : (error > 0 ? '+' : '') + error.toFixed(3);
      cells[2].textContent = signed + ' ' + errorUnit;
      cells[2].title = error + ' ' + errorUnit;
    });
    this.table.hidden = false;
    this.allowNext(true);
  }
}
