import { useEffect, useState } from "preact/hooks";
import type { Glyph } from "../builder.ts";
import { ASCENT } from "./glyph.ts";

/** Colors are named after their css variables. */
export type Ink =
  | "ink" | "dim" | "faint" | "line" | "lamp" | "heart" | "rose" | "leaf" | "sky" | "violet"
  | "accent" | "screen" | "well" | "grid" | "select" | "gone" | "added";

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

  /** Fills this with the part of another picture that starts at row `top`. */
  copy(from: Raster, top: number) {
    const width = Math.min(this.width, from.width);
    for (let row = 0; row < Math.min(this.height, from.height - top); row++) {
      const start = (top + row) * from.width;
      this.data.set(from.data.subarray(start, start + width), row * this.width);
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

/** The same for labels, which sit next to bigger system text and go up a step if one fits. */
export const labelSize = () =>
  Math.max(1, Math.floor(devicePixelRatio * textSize() * 1.5)) / devicePixelRatio;

/** The biggest font pixel, up to `most`, at which `count` of them fit in `room` css pixels. */
export const fitting = (count: number, room: number, most: number) =>
  Math.max(1, Math.floor(Math.min(room / count, most) * devicePixelRatio + 0.01)) / devicePixelRatio;

/** `innerWidth` can't be trusted on phones: it grows while something sticks out of the page. */
export const narrowerThan = (rem: number) => matchMedia(`(max-width: ${rem - 0.01}rem)`).matches;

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
