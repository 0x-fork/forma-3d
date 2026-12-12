// Change the JSON chunk of a generated GLB without touching the binary geometry.
export function editGlb(bytes: Uint8Array, edit: (doc: any) => void) {
  const glb = Buffer.from(bytes);
  const end = 20 + glb.readUInt32LE(12);
  const doc = JSON.parse(glb.toString("utf8", 20, end));
  edit(doc);
  const json = Buffer.from(JSON.stringify(doc));
  const padded = Buffer.alloc(Math.ceil(json.length / 4) * 4, 0x20);
  json.copy(padded);
  const result = Buffer.concat([glb.subarray(0, 20), padded, glb.subarray(end)]);
  result.writeUInt32LE(result.length, 8);
  result.writeUInt32LE(padded.length, 12);
  return result;
}
