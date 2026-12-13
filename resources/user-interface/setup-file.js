/** Editable setups describe one choice of controls. A recording carries
 * the sampled fall and its actual release, including the random offsets.
 * Neither derived fit coefficients nor inactive model drafts are inputs.
 */
const FallSetupFile = (() => {
  const format = 'fall-setup';
  const version = 2;

  /** Use the same input IDs as the setup forms. The extra boolean remembers
   * which of the two ways of entering SLS compliance the user selected.
   */
  function fields(settings) {
    const model = settings['rope-model'];
    const estimate = model === 'sls' && settings['sls-estimate'];
    const inputs = new Map();
    for (const step of SETUP_MASK_STEPS.order) {
      for (const {id} of SETUP_MASK_STEPS[step].inputs) {
        if (BELAYER_MOUNT_INPUTS.includes(id) && !settings['belayer-fixed']) continue;
        if (id === 'elasticity-constant' && (model === 'power-law' || estimate)) continue;
        inputs.set(id, id);
      }
    }
    if (model === 'sls') inputs.set('sls-estimate', null);
    if (model === 'power-law' || estimate) {
      for (const id of ROPE_RATING_INPUTS) inputs.set(id, id);
    }
    for (let i = 0; i < settings['draw-number']; i++) {
      for (const [field, template] of Object.entries(DRAW_INPUT_TEMPLATES)) {
        if (field === 'sling-length' && !settings['draw-slings']) continue;
        inputs.set(`draw-${i}-${field}`, template);
      }
    }
    return inputs;
  }

  /** Read the final step even if the user downloads before pressing Start.
   * Earlier steps already hold the values submitted to the simulator.
   */
  function fromForm(submitted, rope) {
    const values = {...submitted};
    verifySetupMaskStep(SETUP_MASK_STEPS.order.indexOf('simulation-start'), values);
    values['sls-estimate'] = rope.estimate;
    for (const field of rope.fields) values[field.id] = field.valueAsNumber;
    const settings = {};
    for (const id of fields(values).keys()) settings[id] = values[id];
    return {format, version, settings};
  }

  /** Check against detached controls so even a late error leaves current
   * edits, validity messages, model drafts and the existing preview intact.
   */
  function validateInput(id, template, value) {
    const control = template && document.getElementById(template);
    if (template === null || control.type === 'checkbox') {
      if (typeof value !== 'boolean') throw Error('Expected a checkbox value for ' + id + '.');
      if (control?.disabled && value !== control.defaultChecked)
        throw Error('This version cannot change ' + id + '.');
    } else if (control.tagName === 'SELECT') {
      if (![...control.options].some(option => option.value === value))
        throw Error('Unknown choice for ' + id + '.');
    } else {
      const input = control.cloneNode();
      input.disabled = false;
      input.required = true;
      if (Number.isFinite(value)) input.valueAsNumber = value;
      if (!Number.isFinite(value) || (input.step === '1' && !Number.isInteger(value)) || !input.validity.valid)
        throw Error('Invalid value for ' + id + '. Check its range and step size.');
    }
  }

  function read(file) {
    if (file?.format !== format || ![1, version].includes(file.version)) throw Error('Unsupported setup format or version.');
    if (!file.settings || typeof file.settings !== 'object' || Array.isArray(file.settings)) throw Error('Missing setup inputs.');
    const settings = {...file.settings};
    // Bound the loop that enumerates per-draw keys before trusting the file.
    validateInput('draw-number', 'draw-number', settings['draw-number']);
    if (settings['belayer-fixed'] && (file.version === 1 || settings['fixed-anchor']))
      throw Error('A belayer tether needs a moving belayer and a version 2 setup.');
    if (file.version === 1) settings['settle-rope'] = false;
    if (file.version === 1 && settings['draw-slings']) {
      // Older setups had only the global switch and always used 20 cm.
      for (let i = 0; i < settings['draw-number']; i++) settings[`draw-${i}-sling-length`] = 0.2;
    }
    const inputs = fields(settings);
    for (const [id, template] of inputs) validateInput(id, template, settings[id]);
    for (const id of Object.keys(settings)) {
      if (!inputs.has(id)) throw Error('Unexpected setup field ' + id + '.');
    }
    const model = settings['rope-model'];
    if (!compatibleEngines(model).includes(settings['simulation-engine']))
      throw Error('This engine cannot run the selected rope model.');
    if (model === 'power-law' && ROPE_RATING_INPUTS.some(key => settings[key] <= 0))
      throw Error('The power-law fitter needs three positive ratings.');
    const count = settings['draw-number'];
    if (count && settings[`draw-${count-1}-height`] !== settings['last-draw-height'])
      throw Error('The last draw height disagrees with Basic setup.');
    if (settings['ground-present']) {
      for (const id of inputs.keys()) {
        if (id.endsWith('-height') && settings[id] < settings['ground-level'])
          throw Error(id + ' is below the ground.');
      }
    }
    return settings;
  }

  return {format, fromForm, read};
})();
