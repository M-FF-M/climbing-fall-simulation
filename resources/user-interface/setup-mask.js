
const BELAYER_MOUNT_INPUTS = ['belayer-bolt-height', 'belayer-bolt-sideways', 'belayer-sling-length'];
const SETUP_MASK_STEPS = {
  order: ['saved-configs', 'basic-setup', 'draw-setup', 'distance-setup', 'rope-setup', 'physics-setup', 'simulation-start'],
  'saved-configs': {
    inputs: []
  },
  'basic-setup': {
    inputs: [
      { type: 'float', id: 'wall-angle' },
      { type: 'boolean', id: 'ground-present' },
      { type: 'float', id: 'ground-level' },
      { type: 'float', id: 'climber-height' },
      { type: 'float', id: 'climber-sideways' },
      { type: 'float', id: 'climber-weight' },
      { type: 'float', id: 'last-draw-height' },
      { type: 'int', id: 'draw-number' },
      { type: 'boolean', id: 'fixed-anchor' },
      { type: 'boolean', id: 'belayer-fixed' },
      { type: 'float', id: 'belayer-weight' },
      { type: 'float', id: 'slack' },
      { type: 'boolean', id: 'settle-rope' }
    ]
  },
  'draw-setup': {
    inputs: [
      { type: 'float', id: 'friction-coefficient' },
      { type: 'boolean', id: 'draw-slings' }
    ]
  },
  'distance-setup': {
    inputs: [
      { type: 'float', id: 'belayer-wall-distance' },
      ...BELAYER_MOUNT_INPUTS.map(id => ({type:'float', id})),
      { type: 'float', id: 'climber-wall-distance' }
    ]
  },
  'rope-setup': {
    inputs: [
      { type: 'float', id: 'elasticity-constant' },
      { type: 'float', id: 'rope-weight' },
      { type: 'select', id: 'rope-model' },
      { type: 'float', id: 'rope-bend-damping' },
      { type: 'float', id: 'rope-stretch-damping' }
    ]
  },
  'physics-setup': {
    inputs: [
      { type: 'int', id: 'rope-segments' },
      { type: 'float', id: 'physics-step-size' }
    ]
  },
  'simulation-start': {
    inputs: [
      { type: 'select', id: 'simulation-engine' },
      { type: 'int', id: 'frame-rate' },
      { type: 'float', id: 'simulation-duration' }
    ]
  }
}

const UIAA_NORM_FALL_SETUP = {
  "wall-angle": 0,
  "ground-present": true,
  "ground-level": -8,
  "climber-height": 2.56,
  "climber-sideways": 0.23,
  "climber-weight": 80,
  "last-draw-height": 0.26,
  "draw-number": 1,
  "fixed-anchor": true,
  "belayer-fixed": false,
  "belayer-weight": 70,
  "slack": 0,
  "settle-rope": false,
  "friction-coefficient": 0.125,
  "draw-slings": false,
  "draw-0-height": 0.26,
  "draw-0-sideways": 0.15,
  "belayer-wall-distance": 0.7,
  "climber-wall-distance": 0.7,
  "draw-0-wall-distance": 0.7
};

/**
 * Ensure that a number value read from an input element meets the specified input limits
 * @param {HTMLInputElement} input the input element the number was read from
 * @param {number} value the parsed numeric value
 * @param {number} [additionalMinimum] if supplied, the value must also be >= this additionalMinimum
 * @return {number} the original parsed number if it is within the specified limits, otherwise one of the two limits, depending on which one is closer to the parsed number
 */
function ensureLimitsMet(input, value, additionalMinimum = -Infinity) {
  let min = -Infinity;
  let max = Infinity;
  if (input.getAttribute('min') !== null) {
    min = input.getAttribute('min');
    if (typeof min !== 'number') min = parseFloat(min);
  }
  if (input.getAttribute('max') !== null) {
    max = input.getAttribute('max');
    if (typeof max !== 'number') max = parseFloat(max);
  }
  if (value < min || value < additionalMinimum) return Math.max(min, additionalMinimum);
  if (value > max) return max;
  return value;
}

/**
 * Read a number from an input element, ensuring that it meets the specified limits and returning the default value if the input cannot be interpreted as a number
 * @param {HTMLInputElement} input the input element from which the number should be read
 * @param {'float'|'int'} type whether the number should be a floating point number or an integer
 * @param {number} [additionalMinimum] if supplied, the returned value must also satisfy >= this additionalMinimum
 * @return {number} the parsed numeric value
 */
function readNumberFromInput(input, type, additionalMinimum = -Infinity) {
  let val = input.value;
  if (type === 'float') {
    if (typeof val === 'string') val = parseFloat(val.replace(',', '.'));
    if (typeof val !== 'number') val = parseFloat(val);
    if (isNaN(val)) {
      val = input.defaultValue;
      if (typeof val === 'string') val = parseFloat(val.replace(',', '.'));
    }
  } else if (type === 'int') {
    if (typeof val !== 'number') val = parseInt(val);
    if (isNaN(val)) {
      val = input.defaultValue;
      if (typeof val === 'string') val = parseInt(val);
    }
  }
  return ensureLimitsMet(input, val, additionalMinimum);
}

/**
 * Read all the user-supplied values for one step in the setup mask and ensure that they meet the specifications
 * @param {number} stepNumber the number of the step in the setup mask for which the values should be read
 * @param {ClimbingFallSetup} settingsObject an object in which the data from the inputs will be stored
 */
function verifySetupMaskStep(stepNumber, settingsObject) {
  if (stepNumber < 0 || stepNumber >= SETUP_MASK_STEPS.order.length) {
    console.warn(`Invalid step number in verifySetupMaskStep: ${stepNumber}`);
    return;
  }
  const stepId = SETUP_MASK_STEPS.order[stepNumber];
  // An earlier visit may have submitted a fit. The rope step attaches its
  // current result only after all three manufacturer fields are valid.
  if (stepId === 'rope-setup') delete settingsObject['rope-fit'];
  for (const { type, id } of SETUP_MASK_STEPS[stepId].inputs) {
    if (BELAYER_MOUNT_INPUTS.includes(id) && !settingsObject['belayer-fixed']) {
      delete settingsObject[id];
      continue;
    }
    if (id === 'elasticity-constant' && document.getElementById('rope-model').value === 'power-law') {
      delete settingsObject[id];
      continue;
    }
    if (type === 'float' || type === 'int') {
      if (settingsObject['ground-present'] && (id === 'climber-height' || id === 'last-draw-height'))
        settingsObject[id] = readNumberFromInput(document.getElementById(id), type, settingsObject['ground-level']);
      else
        settingsObject[id] = readNumberFromInput(document.getElementById(id), type);
    } else if (type === 'boolean') {
      const val = document.getElementById(id).checked;
      settingsObject[id] = val;
    } else if (type === 'select') {
      settingsObject[id] = document.getElementById(id).value;
    }
  }
  if (stepId === 'draw-setup') {
    let i = 0;
    while (document.getElementById(`draw-${i}-height`) !== null) {
      if (settingsObject['ground-present'])
        settingsObject[`draw-${i}-height`] = readNumberFromInput(document.getElementById(`draw-${i}-height`), 'float', settingsObject['ground-level']);
      else
        settingsObject[`draw-${i}-height`] = readNumberFromInput(document.getElementById(`draw-${i}-height`), 'float');
      settingsObject[`draw-${i}-sideways`] = readNumberFromInput(document.getElementById(`draw-${i}-sideways`), 'float');
      const length = `draw-${i}-sling-length`;
      if (settingsObject['draw-slings'])
        settingsObject[length] = readNumberFromInput(document.getElementById(length), 'float');
      else delete settingsObject[length];
      i++;
    }
  } else if (stepId === 'distance-setup') {
    let i = 0;
    while (document.getElementById(`draw-${i}-wall-distance`) !== null) {
      settingsObject[`draw-${i}-wall-distance`] = readNumberFromInput(document.getElementById(`draw-${i}-wall-distance`), 'float');
      i++;
    }
  }
}

/**
 * Remove all the properties added to the settings object after a given step of the setup mask
 * @param {number} stepNumber the number of the step in the setup mask for which the values should be read
 * @param {ClimbingFallSetup} settingsObject the object from which the relevant properties (relevant for the given step) will be removed
 */
function deleteSetupMaskStepSettings(stepNumber, settingsObject) {
  const stepId = SETUP_MASK_STEPS.order[stepNumber];
  if (stepId === 'rope-setup') delete settingsObject['rope-fit'];
  for (const { id } of SETUP_MASK_STEPS[stepId].inputs) {
    delete settingsObject[id];
  }
  if (stepId === 'draw-setup') {
    let i = 0;
    while (settingsObject.hasOwnProperty(`draw-${i}-height`)) {
      delete settingsObject[`draw-${i}-height`];
      delete settingsObject[`draw-${i}-sideways`];
      delete settingsObject[`draw-${i}-sling-length`];
      i++;
    }
  } else if (stepId === 'distance-setup') {
    let i = 0;
    while (settingsObject.hasOwnProperty(`draw-${i}-wall-distance`)) {
      delete settingsObject[`draw-${i}-wall-distance`];
      i++;
    }
  }
}

/**
 * Change the default values of all the inputs if the user pre-loaded a specific configuration
 * @param {ClimbingFallSetup} defaultObject the desired default values
 */
function changeSetupDefaults(defaultObject) {
  for (const [id, value] of Object.entries(defaultObject)) {
    const input = document.getElementById(id);
    if (!input) continue;
    // Update both the visible value and the value used by form reset.
    if (typeof value === 'boolean') {
      input.checked = value;
      input.defaultChecked = value;
    } else if (input.tagName === 'SELECT') {
      input.value = value;
      for (const option of input.options)
        option.defaultSelected = option.value === value;
    } else {
      input.value = value;
      input.defaultValue = value;
    }
  }
}

/** Physical model support is independent of which hosts are available here. */
function compatibleEngines(model) {
  if (model === 'linear') return ['javascript'];
  if (model === 'power-law') return ['wasm', 'native'];
  return ['javascript', 'wasm', 'native'];
}

// Keep the input order used by the SLS estimate and power-law fitter.
const ROPE_RATING_INPUTS = ['impact-force', 'dynamic-elongation', 'static-elongation'];

// Generated rows and the setup file validator use these controls' units,
// bounds and step sizes. The last height is edited on the basic setup form.
const DRAW_INPUT_TEMPLATES = {
  height: 'last-draw-height',
  sideways: 'climber-sideways',
  'sling-length': 'sling-length-template',
  'wall-distance': 'climber-wall-distance'
};

/** Initial quickdraw values, used by both the preview and the generated form rows. */
function quickdrawDefaults(index, settings, overrides) {
  const number = index + 1;
  const count = settings['draw-number'];
  const value = (field, fallback) => {
    const id = `draw-${index}-${field}`;
    return Object.prototype.hasOwnProperty.call(overrides, id) ? overrides[id] : fallback;
  };
  return {
    height: number === count ? settings['last-draw-height'] :
      value('height', Math.round(100 * number * settings['last-draw-height'] / count) / 100),
    sideways: value('sideways', Math.round(100 * number * settings['climber-sideways'] / (count + 1)) / 100),
    wallDistance: value('wall-distance', 0.1),
    slingLength: value('sling-length', 0.2)
  };
}

/**
 * Read all the user-supplied values for the steps which were not yet completed in the setup mask (will result in reading the default values from the inputs)
 * @param {number} stepNumber the number of the first step in the setup mask which was not yet completed by the user
 * @param {ClimbingFallSetup} settingsObject an object in which the data from the steps which were already completed is stored
 * @param {ClimbingFallSetup} [defaultObject] an object containing the default values (useful if the user pre-loaded a configuration)
 * @return {ClimbingFallSetup} a copy of settingsObject, filled with the properties from the remaining steps
 */
function fillWithRemainingSteps(stepNumber, settingsObject, defaultObject = {}) {
  const retObj = { ...settingsObject };
  for (let i = stepNumber; i < SETUP_MASK_STEPS.order.length; i++) {
    verifySetupMaskStep(i, retObj);
    if ((SETUP_MASK_STEPS.order[i] === 'draw-setup') && (retObj['draw-number'] > 0) && (!retObj.hasOwnProperty('draw-0-height'))) {
      for (let k = 0; k < retObj['draw-number']; k++) {
        const {height, sideways, slingLength} = quickdrawDefaults(k, retObj, defaultObject);
        if (retObj['draw-slings']) retObj[`draw-${k}-sling-length`] = slingLength;
        // A loaded draft may have a lower floor. Keep the temporary
        // preview above the current one until the draw rows are editable.
        retObj[`draw-${k}-height`] = retObj['ground-present'] ? Math.max(height, retObj['ground-level']) : height;
        retObj[`draw-${k}-sideways`] = sideways;
      }
    } else if ((SETUP_MASK_STEPS.order[i] === 'distance-setup') && (retObj['draw-number'] > 0) && (!retObj.hasOwnProperty('draw-0-wall-distance'))) {
      for (let k = 0; k < retObj['draw-number']; k++) {
        retObj[`draw-${k}-wall-distance`] = quickdrawDefaults(k, retObj, defaultObject).wallDistance;
      }
    }
  }
  return retObj;
}
