import { BOLD, type Cozette, type Edit, type GlyphInfo, isBold } from "../builder.ts";
import { sourceOf } from "./edits.ts";
import { embolden, split } from "./glyph.ts";
import { clipped } from "./psf.ts";
import { type Ligatures, type Lookup, markup } from "./text.ts";

interface Options {
  bold?: boolean;
  alternates?: string[];
  edits?: Edit[];
  /** Cuts off what sticks out of the cell. */
  clip?: boolean;
  /** Which of the font's glyphs to keep. */
  keep?(info: GlyphInfo): boolean;
}

export const NO_EDITS: Edit[] = [];

/** The variants a font takes its glyphs from, best one first. */
export const variantsFor = (bold = false, alternates: string[] = []): string[] => [
  ...alternates.toReversed().flatMap((name) => (bold ? [`${name}-bold`, name] : [name])),
  ...(bold ? [BOLD] : []),
];

/** The variant a font takes a character from. Null is the base font. */
export function variantFor(font: Cozette, codepoint: number, bold = false, alternates: string[] = []): string | null {
  return variantsFor(bold, alternates).find((name) => font.variants.get(name)?.has(codepoint)) ?? null;
}

/** Picks the glyph a font built with these options would draw. */
export function lookupFor(font: Cozette, options: Options): Lookup {
  const { bold, alternates, edits = NO_EDITS, clip, keep } = options;
  const edited = new Map(edits.map((edit) => [`${edit.variant ?? ""}/${edit.codepoint}`, edit.glyph]));
  const cache = new Map<number, ReturnType<Lookup>>();
  const find: Lookup = (codepoint) => {
    const info = font.glyphs.get(codepoint);
    if (!info || (keep && !keep(info))) return null;
    const variant = variantFor(font, codepoint, bold, alternates);
    const drawn = edited.get(`${variant ?? ""}/${codepoint}`) ?? sourceOf(font, { variant, codepoint })!.glyph;
    const glyph = bold && !isBold(variant) && info.thickens ? embolden(drawn) : drawn;
    return clip ? clipped(glyph) : glyph;
  };
  return (codepoint) => {
    let glyph = cache.get(codepoint);
    if (glyph === undefined) cache.set(codepoint, (glyph = find(codepoint)));
    return glyph;
  };
}

/** The release's glyphs in every way they can be changed, to show what that does. */
export function looksOf(font: Cozette) {
  const firsts = font.alternates.map((name) => Math.min(...font.variants.get(name)!.keys()));
  return {
    /** A character from each alternate. */
    usual: markup([...new Set(firsts)].map((codepoint) => String.fromCodePoint(codepoint)).join(" ")),
    bold: lookupFor(font, { bold: true }),
    ligatures: ligaturesFor(font, lookupFor(font, {}), false),
    alternates: font.alternates.map((name) => {
      const codepoints = [...font.variants.get(name)!.keys()].sort((a, b) => a - b);
      // Some of them are two cells wide, so they get a space.
      const sample = codepoints.slice(0, 4).map((codepoint) => String.fromCodePoint(codepoint)).join(" ");
      return { name, sample: markup(sample), lookup: lookupFor(font, { alternates: [name] }) };
    }),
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
