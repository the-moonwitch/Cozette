// The only way from the site to the code that builds fonts.

import { Wasm } from "./wasm.ts";
import type { FromWorker, ToWorker } from "./worker.ts";

export type Format = "otb" | "bdf" | "psf" | "ttf" | "ttc" | "otf" | "woff2" | "flf";

/** One font file. What's left out is the way a release has it. */
export interface Recipe {
  format: Format;
  family?: string;
  /** Not for psf, and ttc always has both weights. */
  bold?: boolean;
  /** Every pixel becomes a block of this many by this many. Only for otb, bdf, psf and flf, up to 9. */
  scale?: number;
  alternates?: string[];
  /** Not for bdf, psf and flf. */
  ligatures?: boolean;
  /** Inclusive. */
  ranges?: [number, number][];
  emoji?: boolean;
  icons?: boolean;
}

/**
 * Rows go top to bottom and are unsigned 32 bit numbers with the leftmost pixel in the highest bit.
 * `top` is the y of the first row, and y = 0 sits on the baseline.
 */
export interface Glyph {
  advance: number;
  left: number;
  top: number;
  width: number;
  rows: number[];
}

export interface GlyphInfo {
  codepoint: number;
  /** Lowercase. Empty if neither Unicode nor the file has a name. */
  name: string;
  block: string;
  /** How many terminal cells it takes up. `null` if terminals never draw it. */
  cells: number | null;
  /** How many cells wide it can be drawn. Some symbols can use a space after them. */
  drawn: number[];
  /** Its file in the repo. */
  path: string;
  glyph: Glyph;
  group: "emoji" | "icons" | null;
  /** Whether bold makes its strokes thicker. Box drawing and the like stay the same. */
  thickens: boolean;
}

/** One drawing for several characters in a row. */
export interface Ligature {
  text: string;
  /** Its file in the repo. */
  path: string;
  /** As wide as the cells of all its characters. */
  glyph: Glyph;
}

export const BOLD = "bold";

/**
 * Whether a variant has bold drawings: bold itself, or ones for another variant, like
 * slashed-zero-bold. Bold fonts use them by themselves. All the others are alternates to pick from.
 */
export const isBold = (variant: string | null) => variant === BOLD || !!variant?.endsWith("-bold");

interface Contents {
  glyphs: (GlyphInfo & { variant: string | null })[];
  ligatures: Ligature[];
  operators: string;
}

export interface Edit {
  /** `null` is the base font. */
  variant: string | null;
  codepoint: number;
  glyph: Glyph;
}

export interface Built {
  fileName: string;
  bytes: Uint8Array<ArrayBuffer>;
}

/** File names, filled in by scripts/bundle.ts. They change with the contents. */
declare const ASSETS: { wasm: string; data: string; worker: string };

const asset = (name: string) => new URL(name, import.meta.url);

async function download(name: string): Promise<Response> {
  const response = await fetch(asset(name));
  if (!response.ok) throw new Error(`couldn't download ${name} (${response.status})`);
  return response;
}

export class Cozette {
  private worker: Worker | undefined;
  private waiting = new Map<number, PromiseWithResolvers<Built>>();
  private builds = 0;

  private constructor(
    private module: WebAssembly.Module,
    private data: Uint8Array,
    private wasm: Wasm,
    readonly glyphs: Map<number, GlyphInfo>,
    readonly variants: Map<string, Map<number, GlyphInfo>>,
    readonly ligatures: Ligature[],
    /** A ligature that has one of these next to it is part of a longer operator, and stays plain. */
    readonly operators: string,
  ) {}

  /** Names of the variants that a recipe can ask for. */
  get alternates(): string[] {
    return [...this.variants.keys()].filter((name) => !isBold(name));
  }

  static async load(): Promise<Cozette> {
    const [module, data] = await Promise.all([
      // Not every server knows the type that compiling while downloading insists on.
      download(ASSETS.wasm).then(async (r) => WebAssembly.compile(await r.arrayBuffer())),
      download(ASSETS.data).then(async (r) => new Uint8Array(await r.arrayBuffer())),
    ]);
    const wasm = await Wasm.start(module);
    const { glyphs: infos, ligatures, operators } = JSON.parse(wasm.text("contents", data)) as Contents;
    const glyphs = new Map<number, GlyphInfo>();
    const variants = new Map<string, Map<number, GlyphInfo>>();
    for (const { variant, ...info } of infos) {
      let into = glyphs;
      if (variant !== null) {
        into = variants.get(variant) ?? new Map();
        variants.set(variant, into);
      }
      into.set(info.codepoint, info);
    }
    return new Cozette(module, data, wasm, glyphs, variants, ligatures, operators);
  }

  /** Builds in a worker. Rejects with an `Error` that says what's wrong with the recipe. */
  async build(recipe: Recipe, edits: Edit[] = []): Promise<Built> {
    this.worker ??= this.startWorker();
    const id = this.builds++;
    this.worker.postMessage({ id, recipe, edits } satisfies ToWorker);
    const built = Promise.withResolvers<Built>();
    this.waiting.set(id, built);
    return built.promise;
  }

  /** The text file for a glyph. */
  draw(glyph: Glyph): string {
    return this.wasm.text("draw", JSON.stringify(glyph));
  }

  /** Reads what `draw` writes. Throws an `Error` that says what's wrong with it. */
  read(text: string): Glyph {
    return JSON.parse(this.wasm.text("read", text));
  }

  /** The command that builds the same font from a checkout of the repo. */
  command(recipe: Recipe): string {
    return this.wasm.text("command", JSON.stringify(recipe));
  }

  private startWorker(): Worker {
    const worker = new Worker(asset(ASSETS.worker), { type: "module" });
    worker.onmessage = ({ data: answer }: MessageEvent<FromWorker>) => {
      const built = this.waiting.get(answer.id);
      this.waiting.delete(answer.id);
      if ("error" in answer) built?.reject(new Error(answer.error));
      else built?.resolve({ fileName: answer.fileName, bytes: answer.bytes });
    };
    // Building reports its own errors, so this is the worker itself failing to load.
    worker.onerror = () => {
      this.worker = undefined;
      for (const built of this.waiting.values()) {
        built.reject(new Error("couldn't start the font builder; reloading the page may help"));
      }
      this.waiting.clear();
    };
    worker.postMessage({ module: this.module, data: this.data } satisfies ToWorker);
    return worker;
  }
}
