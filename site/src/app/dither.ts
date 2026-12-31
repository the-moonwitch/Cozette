import { type Ink, ink, Raster } from "./pixels.ts";

/** A 4x4 Bayer matrix: the order in which the pixels of a tile light up. */
const ORDER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

const isLit = (x: number, y: number, level: number) => level * 16 > ORDER[(y & 3) * 4 + (x & 3)]! + 0.5;

/** Fades a color out to the right. */
export function fade(raster: Raster, x: number, y: number, width: number, height: number, color: number) {
  for (let row = 0; row < height; row++) {
    for (let column = 0; column < width; column++) {
      if (isLit(x + column, y + row, 1 - (column + 1) / (width + 1))) {
        raster.rect(x + column, y + row, 1, 1, color);
      }
    }
  }
}

/** Colors that run into each other from left to right. */
export function blend(raster: Raster, colors: Ink[]) {
  const steps = colors.length - 1;
  const inks = colors.map(ink);
  for (let x = 0; x < raster.width; x++) {
    const at = (x / raster.width) * steps;
    const step = Math.floor(at);
    // Each color gets some room for itself before the next one comes in.
    const level = Math.max(0, Math.min(1, ((at - step) - 0.25) * 2));
    for (let y = 0; y < raster.height; y++) {
      raster.rect(x, y, 1, 1, inks[isLit(x, y, level) ? step + 1 : step]!);
    }
  }
}
