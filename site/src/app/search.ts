import type { Cozette, GlyphInfo } from "../builder.ts";
import { hex } from "./glyph.ts";

export interface Entry {
  info: GlyphInfo;
  variant: string | null;
}

export interface Section {
  title: string;
  entries: Entry[];
}

export function sections(font: Cozette): Section[] {
  // They come sorted by file name, which puts emoji before arrows.
  const sorted = (glyphs: Map<number, GlyphInfo>) =>
    [...glyphs.values()].sort((a, b) => a.codepoint - b.codepoint);
  const blocks = new Map<string, Entry[]>();
  for (const info of sorted(font.glyphs)) {
    const entries = blocks.get(info.block);
    if (entries) entries.push({ info, variant: null });
    else blocks.set(info.block, [{ info, variant: null }]);
  }
  const base = [...blocks].map(([block, entries]) => ({ title: block, entries }));
  // A variant is a handful of glyphs from many blocks, so it stays in one piece.
  const variants = [...font.variants].map(([name, glyphs]) => ({
    title: `drawn for ${name}`,
    entries: sorted(glyphs).map((info) => ({ info, variant: name })),
  }));
  return [...base, ...variants];
}

/** Finds glyphs by the character itself, its codepoint, or words from its name. */
export function search(all: Entry[], query: string): Entry[] {
  const text = query.trim();
  if (!text) return all;
  const characters = [...text];
  const literal = new Set(
    // One character means itself. So does a string of symbols, which no name contains.
    characters.length === 1 || !/^[\x20-\x7e]*$/.test(text)
      ? characters.map((character) => character.codePointAt(0))
      : [],
  );
  const code = /^(?:u\+|0x|\\u\{?)?([0-9a-f]{2,6})\}?$/i.exec(text)?.[1];
  const codepoint = code === undefined ? undefined : parseInt(code, 16);
  const words = text.toLowerCase().split(/[\s_-]+/).filter(Boolean);

  const ranked: [rank: number, entry: Entry][] = [];
  for (const entry of all) {
    const { info } = entry;
    if (literal.has(info.codepoint)) ranked.push([0, entry]);
    else if (info.codepoint === codepoint) ranked.push([1, entry]);
    else {
      const name = ` ${info.name.toLowerCase().replace(/[-_]/g, " ")}`;
      if (words.every((word) => name.includes(` ${word}`))) {
        // The very name first, then whole words before beginnings of words: "cat" before "category".
        const whole = words.every((word) => `${name} `.includes(` ${word} `));
        ranked.push([name === ` ${words.join(" ")}` ? 2 : whole ? 3 : 4, entry]);
      } else if (code && hex(info.codepoint).startsWith(code.toUpperCase())) {
        ranked.push([5, entry]);
      }
    }
  }
  // Among names that fit equally well, the shortest one is most likely what was meant.
  const length = ({ info }: Entry) => info.name.split(/[ -]/).length;
  return ranked.sort(([a, one], [b, other]) => a - b || length(one) - length(other)).map(([, entry]) => entry);
}
