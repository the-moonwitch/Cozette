import type { Glyph } from "../builder.ts";

export const ASCENT = 10;
export const DESCENT = 3;
export const LINE = ASCENT + DESCENT;
export const CELL = 6;
/** What one row can hold, and so the widest a glyph's ink can be. */
export const MAX_WIDTH = 32;
/** How far from the origin fonts can draw. The font builder has the same limit. */
const REACH = 64;

/** How much room terminals give a character, from `GlyphInfo.drawn`. */
export function roomFor(drawn: number[]): string {
  if (drawn.length > 1) return "1 or 2 cells";
  if (drawn[0] === 0) return "no cell of its own";
  return drawn[0] === 1 ? "1 cell" : `${drawn[0]} cells`;
}

export type Point = [x: number, y: number];

const bit = (column: number) => 0x80000000 >>> column;

export function has(glyph: Glyph, x: number, y: number): boolean {
  const row = glyph.rows[glyph.top - y];
  const column = x - glyph.left;
  return row !== undefined && column >= 0 && column < MAX_WIDTH && (row & bit(column)) !== 0;
}

export function points(glyph: Glyph): Point[] {
  const out: Point[] = [];
  glyph.rows.forEach((row, index) => {
    for (let column = 0; column < glyph.width; column++) {
      if (row & bit(column)) out.push([glyph.left + column, glyph.top - index]);
    }
  });
  return out;
}

/** The same crop the font builder uses, so equal glyphs have equal fields. */
export function fromPoints(advance: number, ink: Point[]): Glyph | null {
  if (!ink.length) return { advance, left: 0, top: 0, width: 0, rows: [] };
  const xs = ink.map(([x]) => x);
  const ys = ink.map(([, y]) => y);
  const [left, top] = [Math.min(...xs), Math.max(...ys)];
  const width = Math.max(...xs) - left + 1;
  if (width > MAX_WIDTH) return null;
  const rows = Array.from({ length: top - Math.min(...ys) + 1 }, () => 0);
  for (const [x, y] of ink) rows[top - y] = (rows[top - y]! | bit(x - left)) >>> 0;
  return { advance, left, top, width, rows };
}

export function move(glyph: Glyph, dx: number, dy: number): Glyph {
  if (!glyph.rows.length) return glyph;
  return { ...glyph, left: glyph.left + dx, top: glyph.top + dy };
}

/** Mirrored inside its own width, so a centered glyph stays centered. */
export function flipAcross(glyph: Glyph): Glyph {
  const ink = points(glyph).map(([x, y]): Point => [glyph.advance - 1 - x, y]);
  return fromPoints(glyph.advance, ink)!;
}

/** Upside down in place: the ink keeps its top and bottom rows. */
export function flipDown(glyph: Glyph): Glyph {
  return { ...glyph, rows: [...glyph.rows].reverse() };
}

export function embolden(glyph: Glyph): Glyph {
  if (!glyph.rows.length) return glyph;
  return {
    ...glyph,
    width: glyph.width + 1,
    rows: glyph.rows.map((row) => (row | (row >>> 1)) >>> 0),
  };
}

/** Cuts a glyph into equally wide ones. Ink that hangs out stays with the first or last. */
export function split(glyph: Glyph, count: number): Glyph[] {
  const advance = glyph.advance / count;
  const ink = points(glyph);
  const partOf = (x: number) => Math.max(0, Math.min(count - 1, Math.floor(x / advance)));
  return Array.from({ length: count }, (_, part) => {
    const own = ink.filter(([x]) => partOf(x) === part);
    return fromPoints(advance, own.map(([x, y]) => [x - part * advance, y]))!;
  });
}

export function same(a: Glyph, b: Glyph): boolean {
  return (
    a.advance === b.advance &&
    a.left === b.left &&
    a.top === b.top &&
    a.width === b.width &&
    a.rows.length === b.rows.length &&
    a.rows.every((row, index) => row === b.rows[index])
  );
}

export const inReach = ({ advance, left, top, width, rows }: Glyph) =>
  advance >= 0 && advance < REACH &&
  left >= -REACH && left + width < REACH &&
  top < REACH - 1 && top - rows.length >= -REACH;

/** Whether something from outside is a glyph that the font builder takes. */
export function isGlyph(value: unknown): value is Glyph {
  const glyph = value as Glyph;
  if (![glyph.advance, glyph.left, glyph.top, glyph.width].every(Number.isInteger)) return false;
  if (!Array.isArray(glyph.rows) || !glyph.rows.every((row) => row >>> 0 === row) || !inReach(glyph)) return false;
  const cropped = fromPoints(glyph.advance, points(glyph));
  return cropped !== null && same(cropped, glyph);
}

export const hex = (codepoint: number) =>
  codepoint.toString(16).toUpperCase().padStart(4, "0");

/** A character that can be shown or copied; controls and lone surrogates can't. */
export function character(codepoint: number): string | null {
  if (codepoint < 0x20 || (codepoint >= 0x7f && codepoint < 0xa0)) return null;
  if (codepoint >= 0xd800 && codepoint < 0xe000) return null;
  return String.fromCodePoint(codepoint);
}
