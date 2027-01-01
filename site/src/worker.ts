// Builds fonts away from the page, one at a time. Compressing a woff2 takes seconds.

import type { Edit, Recipe } from "./builder.ts";
import { Wasm } from "./wasm.ts";

export type ToWorker =
  | { module: WebAssembly.Module; data: Uint8Array }
  | { id: number; recipe: Recipe; edits: Edit[] };

export type FromWorker =
  | { id: number; fileName: string; bytes: Uint8Array<ArrayBuffer> }
  | { id: number; error: string };

const start = Promise.withResolvers<{ module: WebAssembly.Module; data: Uint8Array }>();
let wasm: Wasm | undefined;

async function build(recipe: Recipe, edits: Edit[]) {
  if (!wasm) {
    const { module, data } = await start.promise;
    const started = await Wasm.start(module);
    started.call("load", data);
    wasm = started;
  }
  try {
    const bytes = wasm.call("build", JSON.stringify({ recipe, edits }));
    return { bytes, fileName: wasm.text("file_name", JSON.stringify(recipe)) };
  } catch (error) {
    if (error instanceof WebAssembly.RuntimeError) wasm = undefined;
    throw error;
  }
}

// Requests wait for each other, so that two of them can't both start the module.
let last: Promise<void> = Promise.resolve();

self.onmessage = ({ data: message }: MessageEvent<ToWorker>) => {
  if ("module" in message) {
    start.resolve(message);
    return;
  }
  const { id, recipe, edits } = message;
  last = last.then(async () => {
    let answer: FromWorker;
    try {
      answer = { id, ...(await build(recipe, edits)) };
    } catch (error) {
      answer = { id, error: error instanceof Error ? error.message : String(error) };
    }
    const transfer = "bytes" in answer ? [answer.bytes.buffer] : [];
    self.postMessage(answer, { transfer });
  });
};
