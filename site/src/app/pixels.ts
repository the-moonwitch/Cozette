import { useEffect, useState } from "preact/hooks";
import type { Glyph } from "../builder.ts";
import { ASCENT, CELL, LINE } from "./glyph.ts";

/** Colors are named after their css variables. */
export type Ink =
  | "ink" | "dim" | "faint" | "line" | "lamp" | "heart" | "rose" | "leaf" | "sky" | "violet"
  | "accent" | "desk" | "screen" | "well" | "grid" | "select" | "gone" | "added";

// Canvas pixels are written as whole integers, in memory order red, green, blue, alpha.
const pack = (r: number, g: number, b: number, a = 255) =>
  ((a << 24) | (b << 16) | (g << 8) | r) >>> 0;

function packCss(color: string): number {
  const [r = 0, g = 0, b = 0, a = 1] = (color.match(/[\d.]+/g) ?? []).map(Number);
  return pack(r, g, b, Math.round(a * 255));
}

const inks = new Map<Ink, number>();
let probe: HTMLElement | undefined;

export function ink(name: Ink): number {
  let color = inks.get(name);
  if (color === undefined) {
    // Reading the variable itself would give back `light-dark(…)` unresolved.
    probe ??= document.body.appendChild(
      Object.assign(document.createElement("i"), { hidden: true }),
    );
    probe.style.color = `var(--${name})`;
    color = packCss(getComputedStyle(probe).color);
    inks.set(name, color);
  }
  return color;
}

/** The color css gives an element's text. */
export const inkOf = (element: Element) => packCss(getComputedStyle(element).color);

/**
 * A picture made of font pixels. One of these is one canvas pixel, and css stretches it over a
 * whole number of device pixels, so nothing is ever resampled.
 */
export class Raster {
  readonly data: Uint32Array;

  constructor(
    readonly width: number,
    readonly height: number,
  ) {
    this.data = new Uint32Array(width * height);
  }

  rect(x: number, y: number, width: number, height: number, color: number) {
    const [left, right] = [Math.max(0, x), Math.min(this.width, x + width)];
    if (left >= right) return;
    for (let row = Math.max(0, y); row < Math.min(this.height, y + height); row++) {
      this.data.fill(color, row * this.width + left, row * this.width + right);
    }
  }

  /** Draws with the cell's top left corner at `x`, `y`. */
  glyph(glyph: Glyph, x: number, y: number, color: number, scale = 1) {
    const top = y + (ASCENT - 1 - glyph.top) * scale;
    const left = x + glyph.left * scale;
    glyph.rows.forEach((row, index) => {
      for (let column = 0; column < glyph.width; column++) {
        if (row & (0x80000000 >>> column)) {
          this.rect(left + column * scale, top + index * scale, scale, scale, color);
        }
      }
    });
  }

  /** Like `glyph`, but a drawing that has to fit in some cells is moved or shrunk until it does. */
  fitted(glyph: Glyph, x: number, y: number, color: number, scale: number, cells?: number) {
    if (!cells) {
      this.glyph(glyph, x, y, color, scale);
      return;
    }
    const { left, top, width, rows } = glyph;
    const room = cells * CELL;
    const factor = Math.min(1, room / width, LINE / rows.length);
    if (!width || (factor === 1 && left >= 0 && left + width <= room)) {
      this.glyph(glyph, x, y, color, scale);
      return;
    }
    const [wide, high] = [width * factor, rows.length * factor];
    const within = (at: number, most: number) => Math.max(0, Math.min(at, most));
    const columns = Math.round(wide * scale);
    const lines = Math.round(high * scale);
    const fromLeft = x + Math.round(within(left + (width - wide) / 2, room - wide) * scale);
    const fromTop = y + Math.round(within(ASCENT - 1 - top + (rows.length - high) / 2, LINE - high) * scale);
    /** Which of the drawing's pixels end up in a smaller one, and how much of them. */
    const parts = (at: number, count: number, size: number) => {
      const [from, to] = [(at * size) / count, ((at + 1) * size) / count];
      const found: [index: number, share: number][] = [];
      for (let index = Math.floor(from); index < to; index++) {
        found.push([index, (Math.min(to, index + 1) - Math.max(from, index)) / (to - from)]);
      }
      return found;
    };
    for (let line = 0; line < lines; line++) {
      const down = parts(line, lines, rows.length);
      for (let column = 0; column < columns; column++) {
        let cover = 0;
        for (const [across, share] of parts(column, columns, width)) {
          for (const [row, part] of down) if ((rows[row] ?? 0) & (0x80000000 >>> across)) cover += share * part;
        }
        this.mix(fromLeft + column, fromTop + line, color, cover);
      }
    }
  }

  private mix(x: number, y: number, color: number, amount: number) {
    if (!amount || x < 0 || y < 0 || x >= this.width || y >= this.height) return;
    const at = y * this.width + x;
    const under = this.data[at]!;
    const channel = (from: number, shift: number) => (from >>> shift) & 0xff;
    if (!channel(under, 24)) {
      this.data[at] = pack(channel(color, 0), channel(color, 8), channel(color, 16), Math.round(amount * 255));
      return;
    }
    const blend = (shift: number) => Math.round(channel(under, shift) * (1 - amount) + channel(color, shift) * amount);
    this.data[at] = pack(blend(0), blend(8), blend(16), Math.max(channel(under, 24), Math.round(amount * 255)));
  }

  /** `unit` is the size of one font pixel in css pixels. */
  show(canvas: HTMLCanvasElement, unit = pixelSize()) {
    // Browsers store sizes in 1/64 px, so a canvas can end a hair before the device pixel it should
    // and have its last column fade out. An empty column and row there keep that off the drawing.
    const [width, height] = [this.width + 1, this.height + 1];
    if (canvas.width !== width) canvas.width = width;
    if (canvas.height !== height) canvas.height = height;
    canvas.style.width = `${width * unit}px`;
    canvas.style.height = `${height * unit}px`;
    canvas.style.margin = `0 ${-unit}px ${-unit}px 0`;
    if (!this.width || !this.height) return;
    const bytes = new Uint8ClampedArray(this.data.buffer as ArrayBuffer);
    canvas.getContext("2d")!.putImageData(new ImageData(bytes, this.width, this.height), 0, 0);
  }
}

/** Follows the browser's text size setting. Its zoom is already part of `devicePixelRatio`. */
const textSize = () => parseFloat(getComputedStyle(document.documentElement).fontSize) / 16;

/** One font pixel at 1x, in css pixels. Always a whole number of device pixels. */
export const pixelSize = () =>
  Math.max(1, Math.round(devicePixelRatio * textSize())) / devicePixelRatio;

const listeners = new Set<() => void>();
let version = 0;

/** Everything drawn depends on the colors and on the size of a pixel. Call this when they move. */
export function repaint() {
  inks.clear();
  version++;
  document.documentElement.style.setProperty("--p", `${pixelSize()}px`);
  for (const listener of listeners) listener();
}

function watchResolution() {
  matchMedia(`(resolution: ${devicePixelRatio}dppx)`).addEventListener(
    "change",
    () => {
      repaint();
      watchResolution();
    },
    { once: true },
  );
}

export function startPainting() {
  repaint();
  watchResolution();
  matchMedia("(prefers-color-scheme: dark)").addEventListener("change", repaint);
  matchMedia("(forced-colors: active)").addEventListener("change", repaint);
}

/** Renders the component again whenever [`repaint`] runs. */
export function usePaint(): number {
  const [seen, see] = useState(version);
  useEffect(() => {
    const listener = () => see(version);
    listeners.add(listener);
    listener();
    return () => void listeners.delete(listener);
  }, []);
  return seen;
}
