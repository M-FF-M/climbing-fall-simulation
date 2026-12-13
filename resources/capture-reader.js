// Classic script so that local file playback also works from file://.
// The native download, the file picker and local storage all supply Blobs.
async function hasCaptureSignature(blob) {
  const bytes = new Uint8Array(await blob.slice(0, 8).arrayBuffer());
  return String.fromCharCode(...bytes) === 'FALLCAP\0';
}

/** Inflate a single independently compressed frame group. Bound the output
 * by the validated directory length while consuming the stream, and let
 * the gzip decoder finish checking its checksum before using the samples.
 */
async function inflateCaptureGroup(blob, group) {
  const compressed = blob.slice(group.offset, group.offset + group.bytes);
  const reader = compressed.stream().pipeThrough(new DecompressionStream('gzip')).getReader();
  const bytes = new Uint8Array(group.raw);
  let length = 0;
  for (;;) {
    const {done, value} = await reader.read();
    if (done) break;
    if (length + value.length > bytes.length) {
      await reader.cancel();
      throw Error('A capture group exceeds its recorded length.');
    }
    bytes.set(value, length);
    length += value.length;
  }
  if (length !== group.raw) throw Error('Incomplete capture group.');
  return bytes;
}

/** Decode all playback samples for the graph and animation views. Retain the
 * original manifest so the caller can distinguish run and legacy metadata.
 */
async function readFallCapture(blob) {
  if (blob.size < 20 || !await hasCaptureSignature(blob)) throw Error('Invalid FALLCAP header.');
  if (typeof DecompressionStream !== 'function') throw Error('This browser lacks gzip support for .fallcap files.');
  const header = new DataView(await blob.slice(0, 20).arrayBuffer());
  const major = header.getUint16(8, true);
  if (major !== 1) throw Error('Unsupported FALLCAP version ' + major + '.');
  const size = header.getUint32(12, true);
  const groups = header.getUint32(16, true);
  const directoryStart = 20 + size;
  const payloadStart = directoryStart + groups * 32;
  const limit = 256 * 1024 * 1024;
  if (payloadStart > blob.size || size > limit || groups * 32 > limit || !groups)
    throw Error('Invalid capture header or directory length.');
  const text = new TextDecoder('utf-8', {fatal:true});
  const manifest = JSON.parse(text.decode(await blob.slice(20, directoryStart).arrayBuffer()));
  FallCaptureManifest.validateManifest(manifest);
  if (groups > manifest.count || groups < Math.ceil(manifest.count / 128)) throw Error('Invalid group count.');
  const features = new Set();
  FallCaptureFields.checkOperation(manifest, 'playback', features);
  const directory = new Uint8Array(await blob.slice(directoryStart, payloadStart).arrayBuffer());
  const index = FallCaptureFields.groupIndex(directory, payloadStart, manifest.count, blob.size);
  const {decodeGroup} = FallCaptureFields.groupDecoder(manifest, features, FallCaptureManifest.lifetimeCheck(manifest));
  const frames = [];
  for (const group of index) {
    const block = decodeGroup(group, await inflateCaptureGroup(blob, group));
    for (let i = 0; i < group.count; i++)
      frames.push(FallCaptureFields.frameAt(manifest, block, group.first + i, features, false, i));
  }
  return {manifest, frames};
}
