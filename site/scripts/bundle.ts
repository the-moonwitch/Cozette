// Puts the site together in site/dist. Needs cargo with the wasm32-unknown-unknown target.

import { $ } from "bun";
import { cp, mkdir, rm } from "node:fs/promises";
import { basename, join } from "node:path";
import { root, target } from "./cargo.ts";

const site = join(import.meta.dir, "..");
export const dist = join(site, "dist");

/** Turns the source into the files the page downloads: the builder and the glyphs. */
export async function buildFont(): Promise<{ wasm: string; data: string }> {
  await $`cargo build --profile site --target wasm32-unknown-unknown -p cozette-wasm`.cwd(root);
  const packed = join(target, "cozette.data");
  await $`cargo run --release -- pack --out ${packed}`.cwd(root);
  return { wasm: join(target, "wasm32-unknown-unknown/site/cozette_wasm.wasm"), data: packed };
}

export async function bundle(font: { wasm: string; data: string }): Promise<void> {
  await rm(dist, { recursive: true, force: true });
  await mkdir(dist, { recursive: true });
  const options = { outdir: dist, target: "browser", minify: true } as const;

  // Names that change with the contents mean a cached page never meets files from another build.
  const wasm = await copy(font.wasm, "cozette", "wasm");
  const data = await copy(font.data, "glyphs", "data");
  const worker = await Bun.build({
    ...options,
    entrypoints: [join(site, "src/worker.ts")],
    naming: "[name]-[hash].[ext]",
  });
  const assets = { wasm, data, worker: basename(worker.outputs[0]!.path) };
  // Other sites link to this one, so its name has to stay the same.
  await cp(join(site, "social-preview.png"), join(dist, "social-preview.png"));

  await Bun.build({
    ...options,
    // The builder is an entry point too, so that the tests can use the very file the page does.
    entrypoints: [join(site, "index.html"), join(site, "src/builder.ts")],
    naming: { entry: "[name].[ext]", chunk: "[name]-[hash].[ext]", asset: "[name]-[hash].[ext]" },
    splitting: true,
    define: { ASSETS: JSON.stringify(assets) },
  });
}

async function copy(from: string, name: string, extension: string): Promise<string> {
  const bytes = await Bun.file(from).bytes();
  const file = `${name}-${Bun.hash(bytes).toString(36)}.${extension}`;
  await Bun.write(join(dist, file), bytes);
  return file;
}
