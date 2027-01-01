import type { Glyph } from "../builder.ts";
import { ASCENT, CELL, DESCENT, fromPoints, points } from "./glyph.ts";

/** The part of a glyph that's inside its cell, which is all a console font keeps. */
export const clipped = (glyph: Glyph): Glyph =>
  fromPoints(glyph.advance, points(glyph).filter(([x, y]) => x >= 0 && x < CELL && y >= -DESCENT && y < ASCENT))!;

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
