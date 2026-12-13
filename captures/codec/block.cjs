// Keep the Node Buffer interface used by the format comparison.
const writer = require('../../resources/capture-writer.js');
const {unbinary} = require('../../resources/capture-fields.js');
const utf8 = new TextDecoder('utf-8', {fatal: true});
const parse = x => JSON.parse(utf8.decode(x));
const buffer = fn => (...args) => Buffer.from(fn(...args));
module.exports = {json: buffer(writer.json), parse, u32: buffer(writer.u32),
  numeric: buffer(writer.numeric), binaryBlock: buffer(writer.binaryBlock), unbinary};
