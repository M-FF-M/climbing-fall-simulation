/** Read one exported replay. Older exports can omit the name, date or setup.
 * Keep all producer metadata and the original representation of each body. */
function parseLegacyReplay(text) {
  return validateLegacyReplay(JSON.parse(text));
}

/** The shared picker has already parsed JSON to distinguish setup files. */
function validateLegacyReplay(saved) {
  if (!saved || !Array.isArray(saved.result)) {
    throw new TypeError('Expected one replay with a result array. For a baseline, use the extracted *-replay.json file.');
  }
  return saved;
}

/** Some older saves stringified each body separately. Decode only that outer
 * string. Nested strings (including CSS colors) are data in their own right. */
function decodeLegacyBody(snapshot) {
  const body = typeof snapshot === 'string' ? JSON.parse(snapshot) : snapshot;
  if (!body || typeof body !== 'object' || Array.isArray(body)) {
    throw new TypeError('Expected a body object or a JSON string containing one.');
  }
  return body;
}

// The site loads classic scripts directly. Node uses the same two functions
// without loading browser storage or constructing drawing colors.
if (typeof module !== 'undefined' && module.exports) {
  module.exports = {parseLegacyReplay, decodeLegacyBody};
}
