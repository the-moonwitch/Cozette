/** The characters a psf2 console font can show, from the table at its end. */
export function psfCharacters(bytes: Uint8Array): Set<number> {
  const header = new DataView(bytes.buffer, bytes.byteOffset, 32);
  const [start, count, size] = [8, 16, 20].map((at) => header.getUint32(at, true)) as [number, number, number];
  const out = new Set<number>();
  const decoder = new TextDecoder();
  let from = start + count * size;
  for (let at = from; at < bytes.length; at++) {
    const endOfSlot = 0xff;
    if (bytes[at] !== endOfSlot) continue;
    for (const character of decoder.decode(bytes.subarray(from, at))) out.add(character.codePointAt(0)!);
    from = at + 1;
  }
  return out;
}
