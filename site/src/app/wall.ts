import type { Entry, Section } from "./search.ts";

/** Every glyph gets its cells and one empty pixel to the right and below. */
export const SLOT = 7;
export const ROW = 14;
/** How far a block's name fades out, in pixels. */
export const FADE = 12;

interface Spot {
  entry: Entry;
  x: number;
  row: number;
  width: number;
}

interface Tag {
  title: string;
  x: number;
  row: number;
}

const slotsOf = ({ info: { glyph } }: Entry) => Math.max(1, Math.ceil(glyph.advance / 6));
export const tagWidth = (title: string) => title.length * 6 + 5 + FADE;

/** Glyphs set like running text, with the name of each block in between. */
export class Wall {
  readonly spots: Spot[] = [];
  readonly tags: Tag[] = [];
  readonly rows: number;
  readonly width: number;
  /** Index of the first glyph in each row or after it. */
  private starts: number[] = [];

  constructor(sections: Section[], columns: number) {
    this.width = columns * SLOT;
    let [column, row] = [0, 0];
    const fit = (slots: number) => {
      if (column && column + slots > columns) [column, row] = [0, row + 1];
    };
    for (const { title, entries } of sections) {
      const slots = Math.ceil((tagWidth(title) + 2) / SLOT);
      // A name at the end of a row, away from its glyphs, would look like it's for the row above.
      fit(slots + 2);
      this.tags.push({ title: title.toLowerCase(), x: column * SLOT, row });
      column += slots;
      for (const entry of entries) {
        const slots = slotsOf(entry);
        fit(slots);
        while (this.starts.length <= row) this.starts.push(this.spots.length);
        this.spots.push({ entry, x: column * SLOT, row, width: slots * SLOT });
        column += slots;
      }
      column++;
    }
    this.rows = row + 1;
  }

  /** The glyph drawn at a point. */
  at(x: number, y: number): number | undefined {
    const row = Math.floor(y / ROW);
    for (let index = this.starts[row] ?? this.spots.length; this.spots[index]?.row === row; index++) {
      const spot = this.spots[index]!;
      if (x >= spot.x && x < spot.x + spot.width) return index;
    }
    return undefined;
  }

  /** The glyph closest to this one some rows up or down. */
  step(from: number, by: number): number {
    const { x, row } = this.spots[from]!;
    const wanted = Math.max(0, Math.min(this.rows - 1, row + by));
    let best = this.starts[wanted] ?? from;
    for (let index = best; this.spots[index]?.row === wanted; index++) {
      if (Math.abs(this.spots[index]!.x - x) < Math.abs(this.spots[best]!.x - x)) best = index;
    }
    return best;
  }
}
