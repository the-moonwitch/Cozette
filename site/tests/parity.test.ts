// The site and the command line tool have to make the same files, byte for byte.

import { afterAll, beforeAll, expect, setDefaultTimeout, test } from "bun:test";
import { $, Glob } from "bun";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { Cozette, Glyph, Recipe } from "../src/builder.ts";
import { root, target } from "../scripts/cargo.ts";
import { openSite } from "./browser.ts";
import recipes from "./recipes.json";

declare const cozette: Cozette;

type Failure = { error: string };
type Result = { bytes: Buffer } | Failure;

const cli = join(target, "release/cozette");
let site: Awaited<ReturnType<typeof openSite>>;
let folder: string;

setDefaultTimeout(60_000);

beforeAll(async () => {
  await $`cargo build --release --bin cozette`.cwd(root).quiet();
  folder = await mkdtemp(join(tmpdir(), "cozette-"));
  site = await openSite();
  await site.page.evaluate(async (url) => {
    const { Cozette } = await import(url);
    Object.assign(globalThis, { cozette: await Cozette.load() });
  }, new URL("builder.js", site.url).href);
});

afterAll(async () => {
  await site?.close();
  await rm(folder, { recursive: true, force: true });
});

async function inBrowser(recipe: Recipe): Promise<Result> {
  const result = await site.page.evaluate(
    async (recipe): Promise<{ base64: string } | Failure> => {
      try {
        const { bytes } = await cozette.build(recipe);
        const blob = new Blob([bytes]);
        const url = await new Promise<string>((resolve) => {
          const reader = new FileReader();
          reader.onload = () => resolve(reader.result as string);
          reader.readAsDataURL(blob);
        });
        return { base64: url.slice(url.indexOf(",") + 1) };
      } catch (error) {
        return { error: (error as Error).message };
      }
    },
    recipe,
  );
  return "error" in result ? result : { bytes: Buffer.from(result.base64, "base64") };
}

async function onCommandLine(run: (out: string) => ReturnType<typeof $>): Promise<Result> {
  const out = join(folder, "font");
  await rm(out, { force: true });
  const { exitCode, stderr } = await run(out).quiet().nothrow();
  if (exitCode === 0) return { bytes: Buffer.from(await Bun.file(out).bytes()) };
  return { error: stderr.toString().trim().replace(/^error: /, "") };
}

function expectSame(actual: Result, wanted: Result) {
  if ("error" in actual || "error" in wanted) expect(actual).toEqual(wanted);
  // `toEqual` would print a megabyte of numbers.
  else expect(actual.bytes.equals(wanted.bytes)).toBe(true);
}

for (const { name, error, ...rest } of recipes) {
  const recipe = rest.recipe as Recipe;
  test(name, async () => {
    const file = join(folder, "recipe.json");
    await Bun.write(file, JSON.stringify(recipe));
    const fromFile = await onCommandLine((out) => $`${cli} build --recipe ${file} --out ${out}`.cwd(root));
    expect("error" in fromFile ? fromFile.error : undefined).toBe(error);
    expectSame(await inBrowser(recipe), fromFile);

    const command = await site.page.evaluate((recipe): { text: string } | Failure => {
      try {
        return { text: cozette.command(recipe) };
      } catch (error) {
        return { error: (error as Error).message };
      }
    }, recipe);
    if ("error" in command) {
      expect(command.error).toBe(error!);
      return;
    }
    // Through a real shell, because that's where people paste it.
    const line = command.text.replace("cargo run --release --", `'${cli}'`);
    const fromFlags = await onCommandLine((out) => $`sh -c ${`${line} --out '${out}'`}`.cwd(root));
    expectSame(fromFlags, fromFile);
  });
}

test("every glyph is there, and drawing it gives its file back", async () => {
  const drawings = await site.page.evaluate(() =>
    [cozette.glyphs, ...cozette.variants.values(), cozette.ligatures].flatMap((glyphs) =>
      [...glyphs.values()].map(({ path, glyph }) => [path, cozette.draw(glyph)] as const),
    ),
  );
  const files = [...new Glob("{glyphs,ligatures,variants}/**/*.txt").scanSync(root)];
  expect(drawings.map(([path]) => path).sort()).toEqual(files.sort());
  const different = [];
  for (const [path, drawing] of drawings) {
    if ((await Bun.file(join(root, path)).text()) !== drawing) different.push(path);
  }
  expect(different).toEqual([]);
});

test("drawings that can't be read say why", async () => {
  const message = await site.page.evaluate(() => {
    try {
      cozette.read("+......+\n|..x...|\n");
    } catch (error) {
      return (error as Error).message;
    }
  });
  expect(message).toBe("line 2: `x` doesn't belong here; use `#` for ink and `.` for blank");
});

test("chromium reads the woff2 and draws ligatures without being asked", async () => {
  for (const bold of [false, true]) {
    const wrong = await site.page.evaluate(async (bold) => {
      const { bytes } = await cozette.build({ format: "woff2", bold, ligatures: true });
      const face = new FontFace("Built", bytes, { weight: bold ? "bold" : "normal" });
      document.fonts.add(await face.load());

      const [columns, rows, baseline] = [40, 13, 10];
      const drawn = (text: string) => {
        const context = new OffscreenCanvas(columns, rows).getContext("2d")!;
        context.font = `${bold ? "bold " : ""}13px Built`;
        context.fillText(text, 0, baseline);
        const { data } = context.getImageData(0, 0, columns, rows);
        return Array.from({ length: columns * rows }, (_, at) => (data[at * 4 + 3]! > 127 ? "#" : ".")).join("");
      };
      const wanted = (glyphs: readonly Glyph[]) => {
        const pixels = Array.from({ length: columns * rows }, () => ".");
        let origin = 0;
        for (const { advance, left, top, width, rows: ink } of glyphs) {
          ink.forEach((row, index) => {
            for (let column = 0; column < width; column++) {
              if (!(row & (0x80000000 >>> column))) continue;
              const at = (baseline - 1 - top + index) * columns + origin + left + column;
              pixels[at] = "#";
              if (bold) pixels[at + 1] = "#";
            }
          });
          origin += advance;
        }
        return pixels.join("");
      };
      const plain = (text: string) => [...text].map((c) => cozette.glyphs.get(c.codePointAt(0)!)!.glyph);
      const cases = [
        ...cozette.ligatures.map(({ text, glyph }) => [text, [glyph]] as const),
        ...cozette.ligatures.map(({ text, glyph }) => [`(${text} `, [...plain("("), glyph]] as const),
        ...["===", "!==", "<=>", "==>", "->>", "<==", ">>=", "|=>", "=="].map((text) => [text, plain(text)] as const),
      ];
      return cases.filter(([text, glyphs]) => drawn(text) !== wanted(glyphs)).map(([text]) => text);
    }, bold);
    expect(wrong).toEqual([]);
  }
});

test("the page keeps running while a font builds", async () => {
  const { took, longestPause } = await site.page.evaluate(async () => {
    const start = performance.now();
    let last = start;
    let longestPause = 0;
    const tick = () => {
      const now = performance.now();
      longestPause = Math.max(longestPause, now - last);
      last = now;
    };
    const timer = setInterval(tick, 10);
    await cozette.build({ format: "woff2" });
    tick();
    clearInterval(timer);
    return { took: performance.now() - start, longestPause };
  });
  expect(longestPause).toBeLessThan(took / 3);
});
