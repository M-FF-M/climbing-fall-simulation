
/**
 * Manages saving and loading simulation configurations and results
 */
class SimulationStorageManager {
  /**
   * Get all simulation results which have been auto-saved to local storage
   * @type {{date: string, configuration: ClimbingFallSetup, result: {time: number, bodies: ObjectSnapshot[]}[]}[]}
   */
  static get autoSavedResults() {
    return this.readResults('auto-saved-results');
  }

  /**
   * Get all simulation results which have been saved to local storage by the user
   * @type {{name: string, date: string, configuration: ClimbingFallSetup, result: {time: number, bodies: ObjectSnapshot[]}[]}[]}
   */
  static get savedResults() {
    return this.readResults('saved-results');
  }

  /** Read a browser storage list, restoring drawing colors in each saved result. */
  static readResults(key) {
    const serialized = localStorage.getItem(key);
    if (serialized === null) return [];
    try {
      const results = JSON.parse(serialized);
      for (const saved of results) {
        try {
          restoreResultColors(saved.result);
        } catch {
          // A damaged entry should not prevent other saves from appearing.
        }
      }
      return results;
    } catch {
      return [];
    }
  }

  /** Write one storage list, reporting quota errors to the caller. */
  static writeResults(key, results) {
    try {
      localStorage.setItem(key, JSON.stringify(results));
      return true;
    } catch {
      return false;
    }
  }

  /** Remove a list entry by the index shown in the setup screen. */
  static deleteResult(key, results, index) {
    if (index >= results.length) return;
    results.splice(index, 1);
    this.writeResults(key, results);
  }

  /**
   * Auto save a simulation result (if the string length in serialized form is at most 1.5MB (approximately)).
   * This method automatically keeps only the last three simulation results that have been saved automatically, and discards older auto-saved results.
   * @param {ClimbingFallSetup} configuration the simulation configuration object
   * @param {{time: number, bodies: ObjectSnapshot[]}[]} result the simulation result
   * @return {boolean} returns true if the result was saved (because its size was not too high), and false otherwise
   */
  static autoSaveResult(configuration, result) {
    const autoSaveObject = {
      date: (new Date()).toISOString(),
      configuration,
      result
    };
    // The existing limit is measured in serialized characters.
    if (JSON.stringify(autoSaveObject).length > 1.5 * 1024 * 1024) return false;
    const results = this.autoSavedResults;
    if (results.length === 3) results.pop();
    results.unshift(autoSaveObject);
    return this.writeResults('auto-saved-results', results);
  }

  /**
   * Delete an automatically saved result
   * @param {number} idx the index of the automatically saved result to delete (index in autoSavedResults)
   */
  static deleteAutoSavedResult(idx) {
    this.deleteResult('auto-saved-results', this.autoSavedResults, idx);
  }

  /**
   * Delete a result saved by the user
   * @param {number} idx the index of the saved result to delete (index in savedResults)
   */
  static deleteSavedResult(idx) {
    this.deleteResult('saved-results', this.savedResults, idx);
  }

  /**
   * Save a simulation result in the browser
   * @param {string} name the name under which the result should be saved
   * @param {ClimbingFallSetup} configuration the simulation configuration object
   * @param {{time: number, bodies: ObjectSnapshot[]}[]} result the simulation result
   * @return {boolean} whether saving was successful (can fail if the local storage quota is exceeded)
   */
  static saveResultInBrowser(name, configuration, result) {
    const saveObject = {
      name,
      date: (new Date()).toISOString(),
      configuration,
      result
    };
    const results = this.savedResults;
    results.unshift(saveObject);
    return this.writeResults('saved-results', results);
  }

  /**
   * Save a simulation result as a file
   * @param {ClimbingFallSetup} configuration the simulation configuration object
   * @param {{time: number, bodies: ObjectSnapshot[]}[]} result the simulation result
   */
  static saveResultAsFile(configuration, result) {
    const saveObject = {
      date: (new Date()).toISOString(),
      configuration,
      result
    };
    const saveString = JSON.stringify(saveObject);
    const blob = new Blob([saveString], { type: 'application/json' });
    const a = document.createElement('a');
    a.href = URL.createObjectURL(blob);
    const formatDate = (d) => {
      const pad = n => String(n).padStart(2, '0'); // zero-pad to 2 digits
      const year   = d.getFullYear();
      const month  = pad(d.getMonth() + 1); // months are 0-based
      const day    = pad(d.getDate());
      const hour   = pad(d.getHours());
      const minute = pad(d.getMinutes());
      return `${year}_${month}_${day}-${hour}_${minute}`;
    };
    a.download = `climbing-fall-${formatDate(new Date())}.json`; // suggested filename
    a.click();
    URL.revokeObjectURL(a.href);
  }
}

/**
 * Restore drawing colors in a result from disk or browser storage.
 * Older saves can contain a body snapshot as a JSON string.
 * @param {{time: number, bodies: (ObjectSnapshot|string)[]}[]} frames
 */
function restoreResultColors(frames) {
  for (const frame of frames) {
    for (let index = 0; index < frame.bodies.length; index++)
      frame.bodies[index] = deserializeObjectSnapshot(frame.bodies[index]);
  }
}

/**
 * Deserialize an object snapshot
 * @param {ObjectSnapshot|string} objSnapshot the serialized (using JSON.stringify) object snapshot, or the partly deserialized (using JSON.parse(JSON.stringify)) object snapshot.
 *                                            This method is required because object snapshots contain Color objects, which are not correctly deserialized by default.
 * @param {boolean} [mayNeedParsing=true] whether the parameter objSnapshot still might need to be deserialized using JSON.parse (if set to false, this is assumed to have been done already)
 * @return {ObjectSnapshot} the fully deserialized object snapshot. Attention: this method may also modify the object passed as the objSnapshot parameter!
 */
function deserializeObjectSnapshot(objSnapshot, mayNeedParsing = true) {
  if (mayNeedParsing && typeof objSnapshot === 'string')
    objSnapshot = JSON.parse(objSnapshot);
  for (const prop of Object.keys(objSnapshot)) {
    if (prop === 'color')
      objSnapshot[prop] = new Color(objSnapshot[prop]);
    else if (typeof objSnapshot[prop] === 'object')
      objSnapshot[prop] = deserializeObjectSnapshot(objSnapshot[prop], false);
  }
  return objSnapshot;
}
