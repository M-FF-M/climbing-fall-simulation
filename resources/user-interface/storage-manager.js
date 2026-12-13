
/**
 * Manages saving and loading simulation configurations and results
 */
class SimulationStorageManager {
  /**
   * Get all simulation results which have been auto-saved to local storage
   * @type {{date: string, configuration?: ClimbingFallSetup, result?: object[], fallcap?: string}[]}
   */
  static get autoSavedResults() {
    return this.readResults('auto-saved-results');
  }

  /**
   * Get all simulation results which have been saved to local storage by the user
   * @type {{name: string, date: string, configuration?: ClimbingFallSetup, result?: object[], fallcap?: string}[]}
   */
  static get savedResults() {
    return this.readResults('saved-results');
  }

  /** Leave entries in their original representation until the user opens one.
   * In particular, adding or deleting a save should not restyle older saves.
   */
  static readResults(key, forUpdate = false) {
    try {
      const raw = localStorage.getItem(key);
      if (raw === null) return [];
      const results = JSON.parse(raw);
      if (!Array.isArray(results)) throw Error('Invalid saved results list.');
      return results;
    } catch (error) {
      // The setup screen can work without storage. An append must never
      // replace an unreadable library with a new one-entry list.
      if (forUpdate) throw error;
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

  // The historical cap applies to the whole serialized entry, including
  // its timestamp, JSON punctuation and base64 padding, in UTF-16 code units.
  static autoSaveLimit = 1.5 * 1024 * 1024;

  static async autoSaveResult(recording) {
    return this.storeRecording(await recording.file());
  }

  static async saveResultInBrowser(name, recording) {
    return this.storeRecording(await recording.file(), name);
  }

  /** Store the same file bytes as the download. Compute the encoded length
   * before allocating a potentially large string. Only automatic saves have
   * an application limit. Named saves are subject to the browser's quota.
   */
  static async storeRecording(file, name) {
    const automatic = name === undefined;
    const entry = {name, date: new Date().toISOString(), fallcap: ''};
    const length = JSON.stringify(entry).length + 4 * Math.ceil(file.size / 3);
    if (automatic && length > this.autoSaveLimit) return false;

    entry.fallcap = await new Promise((resolve, reject) => {
      const reader = new FileReader();
      reader.onload = () => resolve(reader.result.slice(reader.result.indexOf(',') + 1));
      reader.onerror = () => reject(reader.error);
      reader.readAsDataURL(file);
    });

    // Read after the asynchronous work, then append and rotate in one
    // setItem call. A quota failure leaves even the oldest entry intact.
    const key = automatic ? 'auto-saved-results' : 'saved-results';
    const results = this.readResults(key, true);
    results.unshift(entry);
    if (automatic && results.length > 3) results.length = 3;
    return this.writeResults(key, results);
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

  /** Download the original or encoded binary recording. */
  static async saveResultAsFile(recording) {
    this.download(await recording.file(), 'fallcap');
  }

  /** Editable inputs and sampled results are separate types of download. */
  static saveSetup(setup) {
    const text = JSON.stringify(setup, null, 2) + '\n';
    this.download(new Blob([text], {type: 'application/json'}), 'setup.json');
  }

  static download(blob, extension) {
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
    a.download = `climbing-fall-${formatDate(new Date())}.${extension}`;
    try {
      a.click();
    } finally {
      // Let the browser consume the URL before releasing its reference.
      setTimeout(() => URL.revokeObjectURL(a.href), 1000);
    }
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
  if (mayNeedParsing) objSnapshot = decodeLegacyBody(objSnapshot);
  for (const prop of Object.keys(objSnapshot)) {
    if (prop === 'color')
      objSnapshot[prop] = new Color(objSnapshot[prop]);
    else if (objSnapshot[prop] !== null && typeof objSnapshot[prop] === 'object')
      objSnapshot[prop] = deserializeObjectSnapshot(objSnapshot[prop], false);
  }
  return objSnapshot;
}
