import type { Cozette, Glyph } from "../builder.ts";
import { isLit } from "./dither.ts";
import { ASCENT, CELL, LINE, type Point, points } from "./glyph.ts";
import { type Ink, ink, Raster } from "./pixels.ts";

/** Days from one new moon to the next, and one of them. */
const MONTH = 29.530588;
const NEW_MOON = Date.UTC(2000, 0, 6, 18, 14);

/** How far the moon is on its way from new (0) over full (0.5) to new again. */
export function phaseOf(date: Date): number {
  const months = (date.getTime() - NEW_MOON) / 86_400_000 / MONTH;
  return months - Math.floor(months);
}

const hash = (x: number, y: number) => {
  let bits = Math.imul(x, 0x27d4eb2d) ^ Math.imul(y, 0x165667b1);
  bits = Math.imul(bits ^ (bits >>> 15), 0x85ebca6b);
  return ((bits ^ (bits >>> 13)) >>> 0) / 0x100000000;
};

const smooth = (from: number, to: number, value: number) => {
  const at = Math.max(0, Math.min(1, (value - from) / (to - from)));
  return at * at * (3 - 2 * at);
};

function noise(x: number, y: number): number {
  const [left, top] = [Math.floor(x), Math.floor(y)];
  const [across, down] = [smooth(0, 1, x - left), smooth(0, 1, y - top)];
  const row = (at: number) => hash(left, at) * (1 - across) + hash(left + 1, at) * across;
  return row(top) * (1 - down) + row(top + 1) * down;
}

const clouds = (x: number, y: number) =>
  noise(x, y) * 0.55 + noise(x * 2.1 + 7, y * 2.1) * 0.3 + noise(x * 4.3, y * 4.3 + 3) * 0.15;

// Each cell is compared in 3 by 4 parts.
const [ACROSS, DOWN] = [3, 4];
const ROWS = [0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 3, 3, 3];
const MIDDLES = [1.5, 5, 8.5, 11.5];

interface Type {
  glyphs: Glyph[];
  /** How much of each part is ink, for one glyph after the other. */
  cover: Float32Array;
}

/** The glyphs that shades get set in: letters, numbers and signs that keep to their cell. */
export function typeCase(font: Cozette): Type {
  const keepsToCell = ({ advance, left, top, width, rows }: Glyph) =>
    advance === CELL && rows.length > 0 && left >= 0 && left + width <= CELL &&
    top < ASCENT && top - rows.length >= ASCENT - LINE - 1;
  const glyphs = [...font.glyphs.values()]
    .filter(({ codepoint, cells, group, glyph }) =>
      cells === 1 && !group && keepsToCell(glyph) &&
      (codepoint < 0x2300 || (codepoint >= 0xff61 && codepoint < 0xffe0)))
    .map(({ glyph }) => glyph);
  const cover = new Float32Array(glyphs.length * ACROSS * DOWN);
  glyphs.forEach((glyph, index) => {
    for (const [x, y] of points(glyph)) {
      const row = ROWS[ASCENT - 1 - y];
      if (row === undefined || x < 0 || x >= CELL) continue;
      cover[index * ACROSS * DOWN + row * ACROSS + (x >> 1)]! += 1 / (2 * (row === 1 ? 4 : 3));
    }
  });
  return { glyphs, cover };
}

/** From the quietest to the brightest, with how bright each one looks. */
const SHADES: [Ink, number][] = [["grid", 0.24], ["faint", 0.42], ["dim", 0.74], ["ink", 1]];
/** The densest glyphs fill about this much of a part. */
const DENSEST = 0.55;
/** Trying them all takes too long, and fewer keeps neighbors different. */
const TRIES = 500;
/** A cell keeps its glyph until some part of it has changed by this much. */
const NOTICEABLE = 0.05;
/** How many turns it takes until every cell had one. */
const TURNS = 10;

type Point3 = [x: number, y: number, z: number];

const CRATERS = ([
  [-0.28, 0.62, 0.13], [0.34, 0.42, 0.09], [-0.52, -0.1, 0.08], [0.12, -0.12, 0.1],
  [0.55, -0.34, 0.07], [-0.1, 0.3, 0.06], [0.05, 0.78, 0.07], [-0.62, 0.36, 0.06], [0.62, 0.12, 0.05],
] as const).map(([x, y, radius]) => ({ x, y, z: Math.sqrt(1 - x * x - y * y), radius }));

/** How much light the ground gives back at a point of the sphere. */
function groundAt([x, y, z]: Point3): number {
  const seas = smooth(0.46, 0.54, clouds(Math.atan2(x, z) * 2.2 + 4.2, Math.asin(y) * 2.2 + 1.4));
  let ground = 1 - 0.68 * seas;
  for (const crater of CRATERS) {
    const away = Math.hypot(x - crater.x, y - crater.y, z - crater.z) / crater.radius;
    if (away < 1.25) ground *= away < 0.8 ? 0.72 : 1.18;
  }
  return ground;
}

/** From here the moon seems to rock a little, so sometimes we see a bit more of one side. */
function turned([x, y, z]: Point3, seconds: number): Point3 {
  const across = 0.13 * Math.sin((seconds * 2 * Math.PI) / 58);
  const down = 0.09 * Math.sin((seconds * 2 * Math.PI) / 41);
  const [sideX, sideZ] = [x * Math.cos(across) + z * Math.sin(across), z * Math.cos(across) - x * Math.sin(across)];
  return [
    sideX,
    Math.max(-1, Math.min(1, y * Math.cos(down) + sideZ * Math.sin(down))),
    sideZ * Math.cos(down) - y * Math.sin(down),
  ];
}

/** The moon, set in type. */
export class Moon {
  readonly raster: Raster;
  private readonly disc: Raster;
  private readonly columns: number;
  private readonly rows: number;
  /** What each cell was set for the last time, part by part. */
  private readonly set: Float32Array;
  private readonly wanted = new Float32Array(ACROSS * DOWN);
  private turn = 0;

  constructor(
    private readonly type: Type,
    readonly radius: number,
    private readonly phase: number,
    private readonly dark: boolean,
  ) {
    this.columns = Math.ceil((2 * radius) / CELL);
    this.rows = Math.ceil((2 * radius) / LINE);
    this.set = new Float32Array(this.columns * this.rows * ACROSS * DOWN).fill(-1);
    this.raster = new Raster(this.columns * CELL, this.rows * LINE);
    this.disc = new Raster(this.raster.width, this.raster.height);
    // The night side hides the stars behind it.
    for (let y = 0; y < 2 * radius; y++) {
      const half = Math.round(Math.sqrt(radius * radius - (y - radius) ** 2));
      this.disc.rect(radius - half, y, 2 * half, 1, ink("desk"));
    }
    this.raster.data.set(this.disc.data);
    for (let turn = 0; turn < TURNS; turn++) this.move(0);
  }

  /** Lets some of the cells catch up with the time. */
  move(seconds: number) {
    this.turn = (this.turn + 1) % TURNS;
    for (let row = 0; row < this.rows; row++) {
      for (let column = 0; column < this.columns; column++) {
        // Scattered all over, so it never looks like a sweep.
        if (Math.floor(hash(column + 5, row + 9) * TURNS) === this.turn) this.setCell(column, row, seconds);
      }
    }
  }

  private light(x: number, y: number, seconds: number): number {
    const [across, down] = [x / this.radius - 1, y / this.radius - 1];
    const off = across * across + down * down;
    if (off > 1) return 0;
    const z = Math.sqrt(1 - off);
    const angle = 2 * Math.PI * this.phase;
    // Its axis leans a little.
    const sun = (across * 0.96 + down * 0.28) * Math.sin(angle) - z * Math.cos(angle);
    const day = smooth(-0.06, 0.5, sun);
    const light = Math.min(1, groundAt(turned([across, down, z], seconds)) * (0.07 + 0.93 * day) * (0.8 + 0.2 * z));
    // By day the paper is bright, so the shadows are what gets the ink.
    return this.dark ? light : 0.05 + (1 - light) * 0.65;
  }

  private setCell(column: number, row: number, seconds: number) {
    const { wanted, raster, disc, type: { glyphs, cover } } = this;
    const parts = ACROSS * DOWN;
    const at = (row * this.columns + column) * parts;
    const [x, y] = [column * CELL, row * LINE];
    let [most, change] = [0, 0];
    for (let part = 0; part < parts; part++) {
      const light = this.light(x + (part % ACROSS) * 2 + 1, y + MIDDLES[Math.floor(part / ACROSS)]!, seconds);
      wanted[part] = light;
      most = Math.max(most, light);
      change = Math.max(change, Math.abs(light - this.set[at + part]!));
    }
    if (change < NOTICEABLE) return;
    this.set.set(wanted, at);
    for (let line = y; line < y + LINE; line++) {
      const start = line * raster.width + x;
      raster.data.set(disc.data.subarray(start, start + CELL), start);
    }
    if (most < 0.03) return;

    const [name, bright] = SHADES.find(([, bright]) => most <= bright) ?? SHADES.at(-1)!;
    for (let part = 0; part < parts; part++) wanted[part]! *= DENSEST / bright;
    const start = Math.floor(hash(x, y) * glyphs.length);
    let [best, least] = [0, Infinity];
    for (let tried = 0; tried < TRIES; tried++) {
      const index = (start + tried * 7) % glyphs.length;
      let off = 0;
      for (let part = 0; part < parts && off < least; part++) {
        off += (cover[index * parts + part]! - wanted[part]!) ** 2;
      }
      if (off < least) [best, least] = [index, off];
    }
    raster.glyph(glyphs[best]!, x, y, ink(name));
  }
}

/** Clouds, and the glow around the moon. */
export function paintHaze(raster: Raster, moon: { x: number; y: number; radius: number }) {
  const { width, height } = raster;
  const haze = ink("grid");
  for (let y = 0; y < height; y += 2) {
    const fade = smooth(0, 0.3, y / height) * (1 - smooth(0.8, 1, y / height));
    for (let x = 0; x < width; x += 2) {
      const glow = Math.max(0, 1 - Math.hypot(x - moon.x, y - moon.y) / (moon.radius * 2.1));
      const level = fade * (smooth(0.42, 0.85, clouds(x / 260, y / 90)) * 0.7 + glow * glow * 0.8);
      if (isLit(x >> 1, y >> 1, level)) raster.rect(x, y, 2, 2, haze);
    }
  }
}

const SIGNS = ["\u00b7", "\u00b7", "\u00b7", "\u02d9", "+", "\u22c6", "\u2726", "\u2727"];

interface Star {
  x: number;
  y: number;
  /** In font pixels a second. Near ones are faster and brighter. */
  speed: number;
  near: boolean;
  ink: Point[];
}

export type Box = [left: number, top: number, right: number, bottom: number];

/** Stars are signs from the font, too. One in `rarity` cells has one. */
export function scatter(font: Cozette, width: number, height: number, rarity: number): Star[] {
  const stars: Star[] = [];
  for (let y = 0; y < height - LINE; y += LINE) {
    for (let x = 0; x < width; x += CELL) {
      const luck = hash(x + 3, y + 11) * rarity;
      if (luck >= 1) continue;
      const sign = SIGNS[Math.floor(luck * SIGNS.length)]!;
      const glyph = font.glyphs.get(sign.codePointAt(0)!)?.glyph;
      const near = hash(y, x) > 0.6;
      if (glyph) stars.push({ x, y, near, speed: near ? 2 : 0.8, ink: points(glyph) });
    }
  }
  return stars;
}

const css = (name: Ink) => {
  const color = ink(name);
  return `rgb(${color & 0xff} ${(color >> 8) & 0xff} ${(color >> 16) & 0xff})`;
};

/** `words` are places that are easier to read without stars behind them. */
export function paintStars(
  canvas: HTMLCanvasElement, stars: Star[], seconds: number,
  shades: { near: Ink; far: Ink; twinkle: Ink }, words: Box[] = [],
) {
  const context = canvas.getContext("2d")!;
  const { width, height } = canvas;
  context.clearRect(0, 0, width, height);
  const colors = { near: css(shades.near), far: css(shades.far), twinkle: css(shades.twinkle) };
  for (const star of stars) {
    const room = width + CELL;
    const x = Math.floor((((star.x - seconds * star.speed) % room) + room) % room) - CELL;
    const { y } = star;
    if (words.some(([left, top, right, bottom]) => x + CELL > left && x < right && y + LINE > top && y < bottom)) continue;
    const twinkles = Math.sin(seconds * 0.9 + star.x * 1.7 + y) > 0.985;
    context.fillStyle = twinkles ? colors.twinkle : star.near ? colors.near : colors.far;
    for (const [dx, dy] of star.ink) context.fillRect(x + dx, y + ASCENT - 1 - dy, 1, 1);
  }
}
