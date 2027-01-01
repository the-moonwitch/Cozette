import type { Cozette, Glyph } from "../builder.ts";
import { CELL } from "./glyph.ts";
import type { Ink } from "./pixels.ts";

export interface Style {
  ink: Ink;
  back?: Ink;
}

export const PLAIN: Style = { ink: "ink" };

/** Text with one style per utf-16 unit, so it lines up with what a textarea reports. */
export interface Styled {
  text: string;
  styles: Style[];
}

export interface Placed {
  codepoint: number;
  /** Where the character is in the text. */
  index: number;
  column: number;
  row: number;
  cells: number;
  /** For symbols, how many cells the drawing has to fit in. */
  room?: number;
}

export interface Layout {
  placed: Placed[];
  /** Column and row for every index, including the one after the last character. */
  spots: { column: number; row: number }[];
  columns: number;
  rows: number;
}

// Only matters for characters Cozette lacks, which still take the room a terminal gives them.
const WIDE = /[\u1100-\u115f\u2e80-\ua4cf\uac00-\ud7a3\uf900-\ufaff\uff00-\uff60]|\p{Emoji_Presentation}/u;

function cellsOf(font: Cozette, codepoint: number): number {
  const info = font.glyphs.get(codepoint);
  if (info) return info.cells ?? Math.round(info.glyph.advance / 6);
  return WIDE.test(String.fromCodePoint(codepoint)) ? 2 : 1;
}

const SPACES = [undefined, " ", "\n", "\u2002"];
const isPowerline = (codepoint: number) => codepoint >= 0xe0b0 && codepoint <= 0xe0d7;

/**
 * Symbols take up one cell, but Ghostty lets them reach into a space after them. If there's none,
 * or if they come right after another symbol, it shrinks them.
 */
function roomFor(font: Cozette, text: string, index: number, before: Placed | undefined): number | undefined {
  const isSymbol = (codepoint: number) => font.glyphs.get(codepoint)?.drawn.length === 2;
  const codepoint = text.codePointAt(index)!;
  if (!isSymbol(codepoint)) return undefined;
  const follows = before && isSymbol(before.codepoint) && !isPowerline(before.codepoint);
  const next = text[index + (codepoint > 0xffff ? 2 : 1)];
  return !follows && SPACES.includes(next) ? 2 : 1;
}

/** Puts text on a terminal's grid. */
export function layout(font: Cozette, text: string): Layout {
  const placed: Placed[] = [];
  const spots: Layout["spots"] = [];
  let [column, row, columns] = [0, 0, 0];
  for (let index = 0; index < text.length; ) {
    const codepoint = text.codePointAt(index)!;
    const length = codepoint > 0xffff ? 2 : 1;
    for (let unit = 0; unit < length; unit++) spots.push({ column, row });
    if (codepoint === 0x0a) {
      column = 0;
      row++;
    } else if (codepoint === 0x09) {
      column += 8 - (column % 8);
    } else {
      const cells = cellsOf(font, codepoint);
      const last = placed.at(-1);
      const before = last?.row === row && last.column + last.cells === column ? last : undefined;
      const room = roomFor(font, text, index, before);
      placed.push({ codepoint, index, column, row, cells, room });
      const glyph = font.glyphs.get(codepoint)?.glyph;
      if (room && glyph && glyph.left + glyph.width > CELL) columns = Math.max(columns, column + room);
      column += cells;
    }
    columns = Math.max(columns, column);
    index += length;
  }
  spots.push({ column, row });
  return { placed, spots, columns, rows: row + 1 };
}

const INKS: Record<string, Ink> = {
  FG: "ink", DIM: "dim", FAINT: "faint", LINE: "line", LAMP: "lamp", HEART: "heart",
  ROSE: "rose", LEAF: "leaf", SKY: "sky", VIOLET: "violet", SCREEN: "screen",
};

/**
 * Reads the same markers as `img/sample.txt`: `$LEAF$` changes the ink, `$ON_LEAF$` the background,
 * and `$NC$` goes back to plain. `$BOLD$`, `$LIGATURES$` and `$CROSSED_SEVEN$` only work in there,
 * for the pictures in the README.
 */
export function markup(source: string): Styled {
  const styles: Style[] = [];
  let text = "";
  let style = PLAIN;
  for (const part of source.split(/(\$[A-Z_]+\$)/)) {
    const name = /^\$([A-Z_]+)\$$/.exec(part)?.[1];
    const back = name?.startsWith("ON_") ? INKS[name.slice(3)] : undefined;
    if (name === "NC") style = PLAIN;
    else if (name && back) style = { ...style, back };
    else if (name && INKS[name]) style = { ...style, ink: INKS[name] };
    else {
      text += part;
      for (let unit = 0; unit < part.length; unit++) styles.push(style);
    }
  }
  return { text, styles };
}

/**
 * Keeps colors on the text around an edit; what's typed takes the color it's typed next to. Text
 * that replaces everything is plain.
 */
export function restyle(before: Styled, text: string): Styled {
  const old = before.text;
  let start = 0;
  while (start < old.length && start < text.length && old[start] === text[start]) start++;
  let end = 0;
  while (
    end < old.length - start &&
    end < text.length - start &&
    old[old.length - 1 - end] === text[text.length - 1 - end]
  ) {
    end++;
  }
  const near = (start + end && (before.styles[start - 1] ?? before.styles[start])) || PLAIN;
  const typed = Array.from({ length: text.length - start - end }, () => near);
  return {
    text,
    styles: [...before.styles.slice(0, start), ...typed, ...before.styles.slice(old.length - end)],
  };
}

export type Lookup = (codepoint: number) => Glyph | null;

/** What to draw for some characters when they're next to each other, one glyph for each. */
export type Ligatures = Map<string, Glyph[]>;

/**
 * The glyphs that ligatures put in place of a character's own, by where it is in the text.
 * Operators that the font doesn't have can't keep a ligature from showing up.
 */
export function join(font: Cozette, text: string, ligatures: Ligatures, lookup: Lookup): Map<number, Glyph> {
  const joined = new Map<number, Glyph>();
  const operators = [...font.operators].filter((character) => lookup(character.codePointAt(0)!));
  const isOperator = (index: number) => operators.includes(text[index] ?? "");
  for (const [ligature, parts] of ligatures) {
    for (let at = text.indexOf(ligature); at >= 0; at = text.indexOf(ligature, at + 1)) {
      if (isOperator(at - 1) || isOperator(at + ligature.length)) continue;
      let index = at;
      [...ligature].forEach((character, part) => {
        joined.set(index, parts[part]!);
        index += character.length;
      });
    }
  }
  return joined;
}
