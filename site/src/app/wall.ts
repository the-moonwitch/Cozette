import type { Entry, Section } from "./search.ts";

/** Room for a cell and for a full line, with some air. */
export const SLOT = 8;
export const ROW = 15;
/** Empty space between groups. */
const GAP = 6;

interface Spot {
  entry: Entry;
  x: number;
  y: number;
  /** Counts through all groups. */
  row: number;
  width: number;
}

/** Every glyph, in groups that start on a new row, with their names in the margin or above them. */
export class Wall {
  readonly spots: Spot[] = [];
  readonly groups: { title: string; y: number }[] = [];
  readonly width: number;
  readonly height: number;
  private starts: number[] = [];

  /** Sizes are in font pixels. Without a margin, the names go above the groups. */
  constructor(sections: Section[], width: number, margin: number) {
    this.width = width;
    const columns = Math.floor((width - margin) / SLOT);
    let y = 0;
    for (const { title, entries } of sections) {
      this.groups.push({ title, y });
      if (!margin) y += ROW;
      let column = 0;
      this.starts.push(this.spots.length);
      for (const entry of entries) {
        const slots = Math.max(1, Math.ceil(entry.info.glyph.advance / 6));
        if (column && column + slots > columns) {
          column = 0;
          y += ROW;
          this.starts.push(this.spots.length);
        }
        const row = this.starts.length - 1;
        this.spots.push({ entry, x: margin + column * SLOT, y, row, width: slots * SLOT });
        column += slots;
      }
      y += ROW + GAP;
    }
    this.height = y - GAP;
  }

  private inRow(row: number): Spot[] {
    return this.spots.slice(this.starts[row], this.starts[row + 1]);
  }

  /** The glyph drawn at a point. */
  at(x: number, y: number): number | undefined {
    const row = this.starts.findLastIndex((first) => this.spots[first]!.y <= y);
    const found = this.inRow(row).findIndex(
      (spot) => x >= spot.x && x < spot.x + spot.width && y < spot.y + ROW,
    );
    return row < 0 || found < 0 ? undefined : this.starts[row]! + found;
  }

  /** The glyph closest to this one some rows up or down. */
  step(from: number, by: number): number {
    const { x, row } = this.spots[from]!;
    const wanted = Math.max(0, Math.min(this.starts.length - 1, row + by));
    const off = this.inRow(wanted).map((spot) => Math.abs(spot.x - x));
    return this.starts[wanted]! + off.indexOf(Math.min(...off));
  }
}
