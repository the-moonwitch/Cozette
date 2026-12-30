import { BOLD, type Cozette, type Edit, type GlyphInfo } from "../builder.ts";
import { embolden, split } from "./glyph.ts";
import type { Ligatures, Lookup } from "./text.ts";

interface Options {
  bold?: boolean;
  alternates?: string[];
  edits?: Edit[];
  /** Which of the font's glyphs to keep. */
  keep?(info: GlyphInfo): boolean;
}

export const NO_EDITS: Edit[] = [];

/** Picks the glyph a font built with these options would draw. */
export function lookupFor(font: Cozette, options: Options): Lookup {
  const { bold, alternates = [], edits = NO_EDITS, keep } = options;
  const edited = new Map(edits.map((edit) => [`${edit.variant ?? ""}/${edit.codepoint}`, edit.glyph]));
  const cache = new Map<number, ReturnType<Lookup>>();
  const find: Lookup = (codepoint) => {
    const info = font.glyphs.get(codepoint);
    if (!info || (keep && !keep(info))) return null;
    const from = (name: string) =>
      edited.get(`${name}/${codepoint}`) ?? font.variants.get(name)?.get(codepoint)?.glyph;
    const alternate = alternates.map(from).findLast((glyph) => glyph);
    const drawnBold = bold && !alternate && from(BOLD);
    if (drawnBold) return drawnBold;
    const glyph = alternate ?? edited.get(`/${codepoint}`) ?? info.glyph;
    return bold ? embolden(glyph) : glyph;
  };
  return (codepoint) => {
    let glyph = cache.get(codepoint);
    if (glyph === undefined) cache.set(codepoint, (glyph = find(codepoint)));
    return glyph;
  };
}

/** The ligatures of a font that draws its characters with this lookup. */
export function ligaturesFor(font: Cozette, lookup: Lookup, bold: boolean): Ligatures {
  return new Map(
    font.ligatures.flatMap(({ text, glyph }) => {
      const characters = [...text];
      if (!characters.every((character) => lookup(character.codePointAt(0)!))) return [];
      return [[text, split(bold ? embolden(glyph) : glyph, characters.length)]];
    }),
  );
}
