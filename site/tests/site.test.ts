// What people do on the site, in a real browser.

import { afterAll, afterEach, beforeAll, expect, setDefaultTimeout, test } from "bun:test";
import { $ } from "bun";
import { cp, mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { Page } from "playwright";
import { openSite } from "./browser.ts";

const root = join(import.meta.dir, "../..");
const cli = join(root, "target/release/cozette");
const gPath = "glyphs/0000-basic-latin/0067-latin-small-letter-g.txt";
let site: Awaited<ReturnType<typeof openSite>>;
let folder: string;
/** Crashes, and requests to anyone else's server. */
let problems: string[] = [];

setDefaultTimeout(60_000);

beforeAll(async () => {
  await $`cargo build --release -p cozette-cli`.cwd(root).quiet();
  folder = await mkdtemp(join(tmpdir(), "cozette-site-"));
  site = await openSite();
});

afterAll(async () => {
  await site?.close();
  await rm(folder, { recursive: true, force: true });
});

afterEach(() => {
  const found = problems;
  problems = [];
  expect(found).toEqual([]);
});

/** A visitor nobody has seen before. */
async function visit(hash: string, options: { deviceScaleFactor?: number } = {}): Promise<Page> {
  const context = await site.page.context().browser()!.newContext(options);
  const page = await context.newPage();
  page.on("pageerror", (error) => problems.push(error.message));
  page.on("request", (request) => {
    const url = request.url();
    if (!url.startsWith(site.url) && !/^(blob|data):/.test(url)) problems.push(url);
  });
  await page.goto(`${site.url}#${hash}`);
  await page.locator("main canvas").first().waitFor();
  return page;
}

async function download(page: Page, button: string): Promise<{ name: string; path: string }> {
  const waiting = page.waitForEvent("download");
  await page.getByRole("button", { name: button }).click();
  const file = await waiting;
  return { name: file.suggestedFilename(), path: await file.path() };
}

/** Until what just happened on the page is also drawn. */
const drawn = (page: Page) =>
  page.evaluate(() => {
    const { promise, resolve } = Promise.withResolvers<void>();
    requestAnimationFrame(() => requestAnimationFrame(() => resolve()));
    return promise;
  });

/** The ink of a glyph file, as the full 13 rows of a 6 pixel cell. */
async function drawing(path: string): Promise<string[]> {
  const text = await Bun.file(join(root, path)).text();
  return text.trimEnd().split("\n").map((row) => row.replace(/[|+]/g, ""));
}

test("the sample text draws a letter's own pixels", async () => {
  const page = await visit("");
  await page.getByRole("radio", { name: "1x" }).check();
  await page.getByLabel("sample text in your font").fill("A");
  const ink = () =>
    page.locator(".text .stage canvas").evaluate((canvas: HTMLCanvasElement) => {
      const [padding, width, height] = [8, 7, 13];
      const { data } = canvas.getContext("2d")!.getImageData(padding, padding, width, height);
      const color = (at: number) => data.slice(at * 4, at * 4 + 4).join();
      // The bottom right corner of the cell is blank in every letter this is used with.
      const blank = color(width * height - 1);
      return Array.from({ length: height }, (_, y) =>
        Array.from({ length: width }, (_, x) => (color(y * width + x) === blank ? "." : "#")).join(""),
      );
    });
  // The caret is in the next cell, so the text field has to let go of it first.
  await page.getByLabel("sample text in your font").blur();
  await drawn(page);
  const letter = await drawing("glyphs/0000-basic-latin/0041-latin-capital-letter-a.txt");
  expect(await ink()).toEqual(letter.map((row) => `${row}.`));

  await page.getByRole("checkbox", { name: "bold" }).check();
  await drawn(page);
  expect(await ink()).toEqual(
    letter.map((row) => `${row}.`.replace(/#\./g, "##")),
  );
  await page.context().close();
});

test("ligatures show up in the sample text, and only where they'd be in the font", async () => {
  const [arrow, more] = [
    await drawing("ligatures/002D-003E-arrow.txt"),
    await drawing("glyphs/0000-basic-latin/003E-greater-than-sign.txt"),
  ];
  const hyphen = await drawing("glyphs/0000-basic-latin/002D-hyphen-minus.txt");
  const row = (...drawings: string[][]) => hyphen.map((_, y) => drawings.map((rows) => rows[y]).join(""));

  const page = await visit("");
  await page.getByRole("radio", { name: "1x" }).check();
  const shows = async (typed: string, wanted: string[]) => {
    const field = page.getByLabel("sample text in your font");
    await field.fill(typed);
    // The caret is drawn too, but only while the field has the focus.
    await field.blur();
    await drawn(page);
    const ink = await page.locator(".text .stage canvas").evaluate(
      (canvas: HTMLCanvasElement, [width, height]) => {
        const { data } = canvas.getContext("2d")!.getImageData(8, 8, width!, height!);
        const color = (at: number) => data.slice(at * 4, at * 4 + 4).join();
        return Array.from({ length: height! }, (_, y) =>
          Array.from({ length: width! }, (_, x) => (color(y * width! + x) === color(0) ? "." : "#")).join(""),
        );
      },
      [wanted[0]!.length, wanted.length],
    );
    expect(ink).toEqual(wanted);
  };
  await shows("->", row(hyphen, more));
  const toggle = page.getByRole("checkbox", { name: "ligatures" });
  await toggle.check();
  await shows("->>", row(hyphen, more, more));
  await shows("->", arrow);
  await page.getByText("build --format otb --family \"Cozette Custom\" --ligatures").waitFor();
  for (const format of ["bdf", "psf"]) {
    await page.getByRole("radio", { name: new RegExp(`^${format}`) }).check();
    expect(await toggle.isDisabled()).toBe(true);
    await shows("->", row(hyphen, more));
    expect(await page.getByRole("button", { name: `download ${format}` }).isEnabled()).toBe(true);
  }
  await page.context().close();
});

test("nothing is blurred on screens with odd pixel ratios", async () => {
  for (const deviceScaleFactor of [1, 1.25, 1.5, 2.625]) {
    const page = await visit("", { deviceScaleFactor });
    const text = page.getByLabel("sample text in your font");
    await text.fill("The quick brown fox\njumps over the lazy dog");
    await text.blur();
    await drawn(page);
    for (const target of [".text .stage", "header h1"]) {
      const shot = await page.locator(target).screenshot();
      const colors = await page.evaluate(async (base64) => {
        const image = await createImageBitmap(await (await fetch(`data:image/png;base64,${base64}`)).blob());
        const frame = 4;
        const canvas = new OffscreenCanvas(image.width - 2 * frame, image.height - 2 * frame);
        const context = canvas.getContext("2d")!;
        // The outermost pixels can belong to whatever is around the element.
        context.drawImage(image, -frame, -frame);
        return [...new Set(new Uint32Array(context.getImageData(0, 0, canvas.width, canvas.height).data.buffer))];
      }, shot.toString("base64"));
      expect({ target, deviceScaleFactor, colors: colors.length }).toEqual({ target, deviceScaleFactor, colors: 2 });
    }
    await page.context().close();
  }
});

test("search finds glyphs by name, character and codepoint", async () => {
  const page = await visit("0041");
  const search = page.getByRole("searchbox", { name: "search" });
  const picked = async (codepoint: string, name: string) => {
    const pane = page.getByRole("region", { name: codepoint });
    await pane.getByText(name, { exact: true }).waitFor();
  };
  for (const query of ["crescent moon", "🌙", "1f319", "U+1F319"]) {
    await search.fill("letter b");
    await picked("U+0042", "latin capital letter b");
    await search.fill(query);
    await picked("U+1F319", "crescent moon");
  }
  await search.fill("no such thing");
  await page.getByText("no matches").waitFor();
  await page.context().close();
});

test("glyphs can be picked with the mouse, the keyboard and a link", async () => {
  const page = await visit("bold/0040");
  const picked = async (codepoint: string) => {
    await page.getByRole("region", { name: codepoint }).waitFor();
    const box = (await page.getByRole("option", { selected: true }).boundingBox())!;
    return [box.x + box.width / 2, box.y + box.height / 2] as const;
  };
  await picked("U+0040");
  await page.getByText("commercial at, bold").waitFor();

  const search = page.getByRole("searchbox", { name: "search" });
  await search.fill("0067");
  const [x, y] = await picked("U+0067");
  await search.fill("0051");
  await picked("U+0051");
  await page.mouse.click(x, y);
  await picked("U+0067");
  await page.keyboard.press("ArrowRight");
  await picked("U+0068");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowUp");
  await picked("U+0068");
  await page.waitForURL(/#0068$/);
  await page.context().close();
});

test("the page downloads the file its command would build", async () => {
  const page = await visit("");
  const glyphs = async () => parseInt((await page.getByTestId("count").innerText()).replace(",", ""));
  const everything = await glyphs();
  await page.getByRole("textbox", { name: "name" }).fill("Tea Time");
  await page.getByRole("checkbox", { name: "bold" }).check();
  await page.getByRole("checkbox", { name: "crossed-seven" }).check();
  await page.getByRole("checkbox", { name: "everything" }).uncheck();
  await page.getByRole("checkbox", { name: "cyrillic" }).check();
  const count = await glyphs();
  expect(count).toBeGreaterThan(95);
  expect(count).toBeLessThan(everything);

  const command = await page.locator(".command code").innerText();
  const { name, path } = await download(page, "download otb");
  expect(name).toBe("TeaTimeBold.otb");
  const out = join(folder, "command.otb");
  // Only what's after cargo's own arguments, so the test doesn't build the tool again.
  await $`${{ raw: `${cli} ${command.split(" -- ")[1]}` }} --out ${out}`.cwd(root).quiet();
  expect(Buffer.from(await Bun.file(path).bytes()).equals(await Bun.file(out).bytes())).toBe(true);
  await page.getByText(/^saved TeaTimeBold\.otb, \d+ kB\.$/).waitFor();

  await page.getByRole("textbox", { name: "ranges" }).fill("0020-007E, 9z");
  await page.getByRole("alert").getByText('"9z" isn\'t a range').waitFor();
  expect(await page.getByRole("button", { name: "download otb" }).isDisabled()).toBe(true);

  // A console font can't be bold, and has room for a selection.
  await page.getByRole("checkbox", { name: "everything" }).check();
  await page.getByRole("radio", { name: /^psf/ }).check();
  expect(await page.getByRole("checkbox", { name: "bold" }).isDisabled()).toBe(true);
  await page.getByText(/^[1-9]\d\d characters$/).waitFor();
  expect(await page.getByRole("button", { name: "download psf" }).isEnabled()).toBe(true);
  await page.context().close();
});

/** The part of a bdf for each glyph, by codepoint. */
function bdfGlyphs(text: string): Map<number, string> {
  const glyphs = text.match(/^STARTCHAR[\s\S]*?^ENDCHAR$/gm) ?? [];
  return new Map(glyphs.map((glyph) => [Number(/^ENCODING (\d+)$/m.exec(glyph)![1]), glyph]));
}

test("an edited glyph makes it into the font, alone", async () => {
  const page = await visit("0067");
  const surface = page.getByRole("application", { name: /latin small letter g/ });
  const undo = page.getByRole("button", { name: "undo" });
  const { width } = (await surface.boundingBox())!;
  // Six columns for the letter, and four to each side for what hangs out of it.
  const size = width / 14;
  const at = (x: number, y: number) => ({ position: { x: (x + 4.5) * size, y: (10 - y + 0.5) * size } });

  // One pixel by keyboard, which starts out at the origin.
  await surface.focus();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Space");
  // The top bar of the letter runs along y = 5. This opens it, and then thinks better of it.
  await surface.click(at(3, 5));
  await undo.click();
  // A stroke above it, from inside the cell to past its left edge.
  await surface.hover(at(2, 8));
  await page.mouse.down();
  await surface.hover(at(-1, 8));
  await page.mouse.up();
  await page.getByRole("slider", { name: "right cell edge" }).press("ArrowRight");
  await page.getByText("7 px wide").waitFor();

  await page.reload();
  await page.getByText("7 px wide").waitFor();

  const before = (await Bun.file(join(root, gPath)).text()).trimEnd().split("\n");
  const added = [[-1, 8], [0, 8], [1, 8], [2, 8], [0, -1]];
  const after = before.map((row, index) => {
    // One column more on the left for the overhang, and one on the right for the width.
    const characters = [".", ...row.slice(0, -1), ".", ...row.slice(-1)];
    for (const [x, y] of added) if (9 - index === y) characters[x! < 0 ? 0 : x! + 2] = "#";
    return characters.join("");
  });
  const { name, path } = await download(page, "save as text files");
  expect(name).toBe("cozette-edits.zip");

  const checkout = join(folder, "checkout");
  await $`mkdir ${checkout}`;
  for (const part of ["glyphs", "ligatures", "variants", "psf-subset.txt"]) {
    await cp(join(root, part), join(checkout, part), { recursive: true });
  }
  const build = async (out: string) => {
    await $`${cli} build --format bdf --out ${join(folder, out)}`.cwd(checkout).quiet();
    return Bun.file(join(folder, out)).text();
  };
  const plain = await build("plain.bdf");
  expect((await $`unzip -Z1 ${path}`.text()).trim()).toBe(gPath);
  await $`unzip -oq ${path} -d ${checkout}`;
  expect(await Bun.file(join(checkout, gPath)).text()).toBe(`${after.join("\n")}\n`);
  const edited = await build("edited.bdf");

  const [old, now] = [bdfGlyphs(plain), bdfGlyphs(edited)];
  expect([...now.keys()]).toEqual([...old.keys()]);
  expect([...now].filter(([codepoint, glyph]) => old.get(codepoint) !== glyph).map(([c]) => c)).toEqual([0x67]);
  expect(now.get(0x67)).toContain("DWIDTH 7 0");

  // The page builds the same font without the detour.
  await page.getByRole("radio", { name: /^bdf/ }).check();
  const family = page.getByRole("textbox", { name: "name" });
  expect(await family.inputValue()).toBe("Cozette Custom");
  await family.fill("Cozette");
  const built = await download(page, "download bdf");
  expect(await Bun.file(built.path).text()).toBe(edited);
  await page.context().close();
});
