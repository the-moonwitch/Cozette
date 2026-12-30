import type { Cozette } from "../builder.ts";
import { hex } from "./glyph.ts";

export type Range = [first: number, last: number];

const LAST = 0x10ffff;

export const PRESETS: [name: string, ranges: Range[]][] = [
  ["ascii", [[0x20, 0x7e]]],
  ["latin", [[0x20, 0x7e], [0xa0, 0x24f], [0x1e00, 0x1eff], [0x2000, 0x206f], [0x20a0, 0x20cf]]],
  ["greek", [[0x370, 0x3ff], [0x1f00, 0x1fff]]],
  ["cyrillic", [[0x400, 0x52f]]],
  ["kana", [[0x3000, 0x30ff], [0xff00, 0xffef]]],
  ["ipa", [[0x250, 0x36f], [0x1d00, 0x1dbf]]],
  ["arrows and math", [[0x2190, 0x22ff], [0x27c0, 0x27ff], [0x2900, 0x2aff]]],
  ["apl", [[0x2300, 0x23ff]]],
  ["boxes and blocks", [[0x2500, 0x25ff], [0x1fb00, 0x1fbff]]],
  ["braille", [[0x2800, 0x28ff]]],
  ["powerline", [[0xe0a0, 0xe0d4]]],
];

/** Sorted, with ranges that touch or overlap made into one. */
export function tidy(ranges: Range[]): Range[] {
  const out: Range[] = [];
  for (const [first, last] of [...ranges].sort(([a], [b]) => a - b)) {
    const before = out.at(-1);
    if (before && first <= before[1] + 1) before[1] = Math.max(before[1], last);
    else out.push([first, last]);
  }
  return out;
}

export function without(ranges: Range[], gone: Range[]): Range[] {
  let out = tidy(ranges);
  for (const [first, last] of gone) {
    out = out.flatMap(([from, to]): Range[] => {
      if (to < first || from > last) return [[from, to]];
      const kept: Range[] = [[from, first - 1], [last + 1, to]];
      return kept.filter(([a, b]) => a <= b);
    });
  }
  return out;
}

export const covers = (ranges: Range[], wanted: Range[]) =>
  wanted.every(([first, last]) => tidy(ranges).some(([from, to]) => from <= first && to >= last));

export const inRanges = (ranges: Range[], codepoint: number) =>
  ranges.some(([first, last]) => codepoint >= first && codepoint <= last);

export const writeRanges = (ranges: Range[]) =>
  ranges.map(([first, last]) => (first === last ? hex(first) : `${hex(first)}-${hex(last)}`)).join(", ");

/** Reads what [`writeRanges`] writes, and what people are likely to type. Throws what's wrong. */
export function readRanges(text: string): Range[] {
  const parts = text.replace(/\s*(?:-|–|\.\.)\s*/g, "-").split(/[\s,;]+/).filter(Boolean);
  if (!parts.length) throw new Error("write at least one range, like 0020-007E.");
  return parts.map((part) => {
    const match = /^(?:u\+|0x)?([\da-f]{1,6})(?:-(?:u\+|0x)?([\da-f]{1,6}))?$/i.exec(part);
    if (!match) throw new Error(`"${part}" isn't a range. write codepoints in hex, like 0020-007E.`);
    const first = parseInt(match[1]!, 16);
    const last = match[2] === undefined ? first : parseInt(match[2], 16);
    if (first > last) throw new Error(`"${part}" is backwards. put the smaller number first.`);
    if (last > LAST) throw new Error(`"${part}" goes past the last character there is, ${hex(LAST)}.`);
    return [first, last];
  });
}

/** A range keeps nothing if the font has no glyphs there, which is usually a typo. */
export const emptyRange = (font: Cozette, ranges: Range[]) =>
  ranges.find((range) => ![...font.glyphs.keys()].some((codepoint) => inRanges([range], codepoint)));
