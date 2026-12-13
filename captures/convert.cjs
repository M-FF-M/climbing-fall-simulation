// Offline conversion of one exported or extracted legacy replay. The codec
// keeps its original envelope, including fields specific to a simulation engine.
const fs = require('node:fs');
const {parseLegacyReplay} = require('../resources/legacy-replay.js');
const {encodeCapture} = require('./codec/capture.cjs');

const usage = 'Usage: node captures/convert.cjs <input.json> <output.fallcap>';

function readLegacyFile(input) {
  const source = fs.readFileSync(input);
  if (source[0] === 0x50 && source[1] === 0x4b && source[2] === 3 && source[3] === 4) {
    throw new Error('Extract the *-replay.json file from the baseline ZIP and use it as the input.');
  }
  const text = new TextDecoder('utf-8', {fatal: true}).decode(source);
  return {saved: parseLegacyReplay(text), inputBytes: source.length};
}

function convert(input, output) {
  const existsMessage = 'Output already exists at '+output+'. Choose a new output path.';
  // Avoid parsing a large trajectory when the requested output already exists.
  // The exclusive open below also covers aliases and concurrent converters.
  if (fs.lstatSync(output, {throwIfNoEntry: false})) throw new Error(existsMessage);
  const {saved, inputBytes} = readLegacyFile(input);
  const encoded = encodeCapture(saved);

  // Finish parsing and encoding before creating the destination. Remove a
  // partial file on a write or close error so a retry can use the same path.
  let fd;
  try {
    fd = fs.openSync(output, 'wx');
  } catch (error) {
    if (error.code === 'EEXIST') throw new Error(existsMessage);
    throw error;
  }
  try {
    try {
      fs.writeFileSync(fd, encoded);
    } finally {
      fs.closeSync(fd);
    }
  } catch (error) {
    fs.unlinkSync(output);
    throw error;
  }
  return {frames: saved.result.length, inputBytes, outputBytes: encoded.length};
}

const args = process.argv.slice(2);
if (args.length === 1 && ['-h', '--help'].includes(args[0])) {
  console.log(usage);
} else if (args.length !== 2) {
  console.error(usage);
  process.exitCode = 2;
} else {
  try {
    const {frames, inputBytes, outputBytes} = convert(args[0], args[1]);
    console.log('Wrote '+args[1]+' ('+frames+' frames, '+inputBytes+' input bytes, '+outputBytes+' output bytes).');
  } catch (error) {
    console.error('Conversion failed. '+error.message);
    process.exitCode = 1;
  }
}
