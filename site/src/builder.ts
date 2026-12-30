// The only way from the site to the code that builds fonts.

import { Wasm } from "./wasm.ts";
import type { FromWorker, ToWorker } from "./worker.ts";

export type Format = "otb" | "bdf" | "psf" | "ttf" | "otf" | "woff2";

/** One font file. What's left out is the way a release has it. */
export interface Recipe {
  format: Format;
  family?: string;
  bold?: boolean;
  doubled?: boolean;
  alternates?: string[];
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
  /** How many terminal cells Unicode gives it. */
  cells: number | null;
  /** Its file in the repo. */
  path: string;
  glyph: Glyph;
  group: "emoji" | "icons" | null;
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
  ) {}

  static async load(): Promise<Cozette> {
    const [module, data] = await Promise.all([
      // Not every server knows the type that compiling while downloading insists on.
      download(ASSETS.wasm).then(async (r) => WebAssembly.compile(await r.arrayBuffer())),
      download(ASSETS.data).then(async (r) => new Uint8Array(await r.arrayBuffer())),
    ]);
    const [wasm, list] = await Wasm.start(module, data);
    const glyphs = new Map<number, GlyphInfo>();
    const variants = new Map<string, Map<number, GlyphInfo>>();
    for (const { variant, ...info } of JSON.parse(list) as (GlyphInfo & { variant: string | null })[]) {
      let into = glyphs;
      if (variant !== null) {
        into = variants.get(variant) ?? new Map();
        variants.set(variant, into);
      }
      into.set(info.codepoint, info);
    }
    return new Cozette(module, data, wasm, glyphs, variants);
  }

  /** Builds in a worker. Rejects with an `Error` that says what's wrong with the recipe. */
  build(recipe: Recipe, edits: Edit[] = []): Promise<Built> {
    this.worker ??= this.startWorker();
    const id = this.builds++;
    const built = Promise.withResolvers<Built>();
    this.waiting.set(id, built);
    try {
      this.send({ id, recipe, edits });
    } catch (error) {
      this.waiting.delete(id);
      built.reject(error);
    }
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

  private send(message: ToWorker) {
    this.worker?.postMessage(message);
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
