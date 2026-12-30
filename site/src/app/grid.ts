import type { Glyph } from "../builder.ts";
import { ASCENT, CELL, DESCENT, has } from "./glyph.ts";
import { ink, type Raster } from "./pixels.ts";

/** Which part of the drawing area is shown. Pixel `x0`, `y0` is in the top left corner. */
export interface View {
  x0: number;
  y0: number;
  columns: number;
  rows: number;
}

/** Room for the whole line, the width, and all ink, with some space around it. */
export function viewOf(glyphs: Glyph[], margin: number): View {
  const [xs, ys]: [number[], number[]] = [[0], [ASCENT - 1, -DESCENT]];
  for (const glyph of glyphs) {
    xs.push(glyph.advance);
    if (!glyph.rows.length) continue;
    xs.push(glyph.left, glyph.left + glyph.width);
    ys.push(glyph.top, glyph.top - glyph.rows.length + 1);
  }
  const x0 = Math.min(...xs) - margin;
  const y0 = Math.max(...ys) + 1;
  return { x0, y0, columns: Math.max(...xs) + margin - x0, rows: y0 - Math.min(...ys) + 2 };
}

/** The size of a view, given how many font pixels one square takes, line included. */
export const extent = (view: View, pitch: number) => ({
  width: view.columns * pitch + 1,
  height: view.rows * pitch + 1,
});

interface Options {
  view: View;
  pitch: number;
  /** Marks what's different from this one. */
  original?: Glyph | undefined;
  cursor?: { x: number; y: number } | undefined;
}

export function drawGrid(raster: Raster, glyph: Glyph, { view, pitch, original, cursor }: Options) {
  const { width, height } = extent(view, pitch);
  const left = (x: number) => (x - view.x0) * pitch;
  const top = (y: number) => (view.y0 - y) * pitch;
  raster.rect(0, 0, width, height, ink("grid"));
  const size = pitch - 1;
  for (let y = view.y0; y > view.y0 - view.rows; y--) {
    const inLine = y < ASCENT && y >= -DESCENT;
    for (let x = view.x0; x < view.x0 + view.columns; x++) {
      const [on, before] = [has(glyph, x, y), original ? has(original, x, y) : false];
      const inside = inLine && x >= 0 && x < glyph.advance;
      const color = on ? (original && !before ? "added" : "ink") : inside ? "screen" : "well";
      raster.rect(left(x) + 1, top(y) + 1, size, size, ink(color));
      if (before && !on) {
        // Hollow, so it reads as gone without relying on the color.
        const edge = Math.max(1, Math.floor(pitch / 8));
        raster.rect(left(x) + 1, top(y) + 1, size, size, ink("gone"));
        raster.rect(
          left(x) + 1 + edge, top(y) + 1 + edge, size - 2 * edge, size - 2 * edge,
          ink(inside ? "screen" : "well"),
        );
      }
    }
  }
  // Every other pixel, so the edge between two cells of a wide glyph reads as softer.
  for (let x = CELL; x < glyph.advance; x += CELL) {
    for (let at = top(ASCENT - 1); at < top(-DESCENT - 1); at += 4) {
      raster.rect(left(x), at, 1, 2, ink("line"));
    }
  }
  raster.rect(0, top(-1), width, 1, ink("lamp"));
  for (const x of [0, glyph.advance]) raster.rect(left(x), 0, 1, height, ink("line"));
  if (cursor) {
    const [l, t, s] = [left(cursor.x), top(cursor.y), pitch + 1];
    const color = ink("heart");
    raster.rect(l, t, s, 2, color);
    raster.rect(l, t + s - 2, s, 2, color);
    raster.rect(l, t, 2, s, color);
    raster.rect(l + s - 2, t, 2, s, color);
  }
}
