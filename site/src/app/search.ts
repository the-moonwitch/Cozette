import groups from "../../../groups.txt" with { type: "text" };
import type { Cozette, GlyphInfo } from "../builder.ts";
import { hex } from "./glyph.ts";
import { inRanges, type Range } from "./ranges.ts";

export interface Entry {
  info: GlyphInfo;
  variant: string | null;
}

export interface Section {
  title: string;
  entries: Entry[];
}

const GROUPS = groups.split("\n").filter((line) => line && !line.startsWith("#")).map((line) => {
  const [title, list] = line.split(":") as [string, string];
  const ranges = list.trim().split(/\s+/).map((range): Range => {
    const [first, last = first] = range.split("-").map((code) => parseInt(code, 16)) as [number, number?];
    return [first, last];
  });
  return [title, ranges] as const;
});

/** Everything but the blank glyphs, which have nothing to look at. */
export function sections(font: Cozette): Section[] {
  // They come sorted by file name, which puts emoji before arrows.
  const entriesOf = (glyphs: Map<number, GlyphInfo>, variant: string | null) =>
    [...glyphs.values()]
      .filter(({ glyph }) => glyph.rows.length)
      .sort((a, b) => a.codepoint - b.codepoint)
      .map((info): Entry => ({ info, variant }));
  const groups = new Map<string, Entry[]>(GROUPS.map(([title]) => [title, []]));
  const other: Entry[] = [];
  for (const entry of entriesOf(font.glyphs, null)) {
    const title = GROUPS.find(([, ranges]) => inRanges(ranges, entry.info.codepoint))?.[0];
    (title ? groups.get(title)! : other).push(entry);
  }
  const variants = [...font.variants].map(([name, glyphs]): [string, Entry[]] => [name, entriesOf(glyphs, name)]);
  return [...groups, ["other", other] as const, ...variants]
    .filter(([, entries]) => entries.length)
    .map(([title, entries]) => ({ title, entries: [...entries] }));
}

/** Finds glyphs by the character itself, its codepoint, or words from its name. */
export function search(all: Entry[], query: string): Entry[] {
  const text = query.trim();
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
      if (words.length && words.every((word) => name.includes(` ${word}`))) {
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
