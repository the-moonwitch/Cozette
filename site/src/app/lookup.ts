import type { Cozette, Edit, GlyphInfo } from "../builder.ts";
import { embolden } from "./glyph.ts";
import type { Lookup } from "./text.ts";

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
    let glyph = edited.get(`/${codepoint}`) ?? info.glyph;
    for (const name of alternates) {
      const other = edited.get(`${name}/${codepoint}`) ?? font.variants.get(name)?.get(codepoint)?.glyph;
      if (other) glyph = other;
    }
    return bold ? embolden(glyph) : glyph;
  };
  return (codepoint) => {
    let glyph = cache.get(codepoint);
    if (glyph === undefined) cache.set(codepoint, (glyph = find(codepoint)));
    return glyph;
  };
}
