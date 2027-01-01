// What people do on the site, in a real browser.

import { afterAll, afterEach, beforeAll, expect, setDefaultTimeout, test } from "bun:test";
import { $ } from "bun";
import { cp, mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { Page } from "playwright";
import { root, target } from "../scripts/cargo.ts";
import { openSite } from "./browser.ts";

const cli = join(target, "release/cozette");
const gPath = "glyphs/0000-basic-latin/0067-latin-small-letter-g.txt";
let site: Awaited<ReturnType<typeof openSite>>;
let folder: string;
/** Crashes, and requests to anyone else's server. */
let problems: string[] = [];

setDefaultTimeout(60_000);

beforeAll(async () => {
  await $`cargo build --release --bin cozette`.cwd(root).quiet();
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

const LINUX = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36";
const MAC = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36";

/** A visitor nobody has seen before. */
async function visit(
  hash: string,
  { textSize = 16, ...options }: {
    deviceScaleFactor?: number;
    userAgent?: string;
    reducedMotion?: "reduce" | "no-preference";
    viewport?: { width: number; height: number };
    /** What 1rem is, in css pixels. */
    textSize?: number;
  } = {},
): Promise<Page> {
  const context = await site.page.context().browser()!.newContext({ userAgent: LINUX, reducedMotion: "reduce", ...options });
  const page = await context.newPage();
  page.on("pageerror", (error) => problems.push(error.message));
  page.on("request", (request) => {
    const url = request.url();
    if (!url.startsWith(site.url) && !/^(blob|data):/.test(url)) problems.push(url);
  });
  // This is after the page has an element to put it on, and before its scripts run.
  await page.addInitScript((size) => {
    const set = () => { document.documentElement.style.fontSize = `${size}px`; };
    document.addEventListener("readystatechange", set, { once: true });
  }, textSize);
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

/** Keeps the font builder from starting until the function this gives back is called. */
async function holdWorker(page: Page): Promise<() => void> {
  const { promise, resolve } = Promise.withResolvers<void>();
  await page.route(/worker-\w+\.js$/, async (route) => {
    await promise;
    await route.continue();
  });
  return resolve;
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

/** Which pixels of the first cells aren't background once this is the sample text. */
async function sampleInk(page: Page, text: string, cells: number): Promise<string[]> {
  const field = page.getByLabel("sample text in your font");
  await field.fill(text);
  // The caret is drawn too, but only while the field has the focus.
  await field.blur();
  await drawn(page);
  return page.locator(".text .stage canvas").evaluate((canvas: HTMLCanvasElement, width) => {
    const { data } = canvas.getContext("2d")!.getImageData(8, 8, width, 13);
    const color = (at: number) => data.slice(at * 4, at * 4 + 4).join();
    return Array.from({ length: 13 }, (_, y) =>
      Array.from({ length: width }, (_, x) => (color(y * width + x) === color(0) ? "." : "#")).join(""),
    );
  }, cells * 6);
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

  await page.locator("#try").getByRole("checkbox", { name: "bold" }).check();
  await drawn(page);
  expect(await ink()).toEqual(
    letter.map((row) => `${row}.`.replace(/#\./g, "##")),
  );
  await page.context().close();
});

test("accents and hooks reach out of their cell in the sample text", async () => {
  const page = await visit("");
  const [x, acute, hook] = [
    await drawing("glyphs/0000-basic-latin/0078-latin-small-letter-x.txt"),
    await drawing("glyphs/0300-combining-diacritical-marks/0301-combining-acute-accent.txt"),
    await drawing("glyphs/0180-latin-extended-b/0191-latin-capital-letter-f-with-hook.txt"),
  ];
  // The accent has no width, and its ink is in the last three columns of the letter before it.
  const accented = x.map((row, y) =>
    row.slice(0, 3) + [...row.slice(3)].map((pixel, at) => (acute[y]![at] === "#" ? "#" : pixel)).join(""),
  );
  expect(await sampleInk(page, "x\u0301", 1)).toEqual(accented);
  // The hook starts one pixel to the left of its cell.
  expect(await sampleInk(page, " \u0191", 2)).toEqual(hook.map((row) => `.....${row}`));
  await page.context().close();
});

test("the keyboard and the mouse extend the same selection", async () => {
  const page = await visit("");
  const field = page.getByLabel("sample text in your font");
  const after = async (...actions: (() => Promise<void>)[]) => {
    await field.fill("first\nsecond\nthird");
    for (const action of actions) await action();
    await page.keyboard.type("x");
    return field.inputValue();
  };
  const press = (key: string) => () => page.keyboard.press(key);
  expect(await after(press("Shift+ArrowLeft"), press("Shift+ArrowUp"))).toBe("first\nsecox");
  expect(await after(press("ArrowUp"), press("Shift+ArrowRight"), press("Shift+ArrowDown"))).toBe("first\nseconx");
  const click = () => page.locator(".text .scroller").click({ position: { x: 8, y: 14 }, modifiers: ["Shift"] });
  expect(await after(press("ArrowLeft"), press("Shift+ArrowLeft"), click)).toBe("xd");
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
  await shows("->>", row(hyphen, more, more));
  await shows("->", arrow);
  await page.getByText(/build --format otb --ligatures$/).waitFor();
  const toggle = page.locator("#try").getByRole("checkbox", { name: "ligatures" });
  await toggle.uncheck();
  await shows("->", row(hyphen, more));
  await page.getByText(/build --format otb$/).waitFor();
  await toggle.check();
  for (const format of ["bdf", "psf"]) {
    await page.getByRole("radio", { name: new RegExp(`^${format}`) }).check();
    expect(await toggle.count()).toBe(0);
    await shows("->", row(hyphen, more));
    expect(await page.getByRole("button", { name: `download ${format}` }).isEnabled()).toBe(true);
  }
  await page.context().close();
});

test("operators that aren't in the font don't get in the way of a ligature", async () => {
  const page = await visit("");
  const arrow = await drawing("ligatures/002D-003E-arrow.txt");
  expect(await sampleInk(page, "->+", 2)).not.toEqual(arrow);
  await page.getByRole("checkbox", { name: "everything" }).uncheck();
  await page.getByRole("textbox", { name: "ranges" }).fill("002D,003E");
  expect(await sampleInk(page, "->+", 2)).toEqual(arrow);
  expect(await sampleInk(page, "->>", 2)).not.toEqual(arrow);
  await page.context().close();
});

test("wide symbols only reach into a space", async () => {
  const page = await visit("");
  await page.getByRole("radio", { name: "1x" }).check();
  const field = page.getByLabel("sample text in your font");
  /** The pixels of one cell. */
  const cell = async (text: string, column: number) => {
    await field.fill(text);
    await field.blur();
    await drawn(page);
    return page.locator(".text .stage canvas").evaluate(
      (canvas: HTMLCanvasElement, column) =>
        canvas.getContext("2d")!.getImageData(8 + 6 * column, 8, 6, 13).data.join(),
      column,
    );
  };
  const [blank, letter, big] = [await cell("a ", 1), await cell("ab", 1), await cell("Ⓓ b", 0)];
  expect(await cell("Ⓓ b", 1)).not.toBe(blank);
  expect(await cell("Ⓓ", 1)).not.toBe(blank);
  expect(await cell("Ⓓb", 1)).toBe(letter);
  const small = await cell("Ⓓb", 0);
  expect(small).not.toBe(big);
  // Right after another symbol, a space doesn't help.
  expect(await cell("ⒹⒹ b", 0)).toBe(small);
  expect(await cell("ⒹⒹ b", 1)).toBe(small);
  expect(await cell("ⒹⒹ b", 2)).toBe(blank);
  await page.context().close();
});

test("nothing is blurred on screens with odd pixel ratios", async () => {
  for (const deviceScaleFactor of [1, 1.25, 1.5, 2.625]) {
    const page = await visit("", { deviceScaleFactor });
    const text = page.getByLabel("sample text in your font");
    await text.fill("The quick brown fox\njumps over the lazy dog");
    await text.blur();
    await drawn(page);
    for (const target of [".text .stage", ".text .choice .pix"]) {
      const shot = await page.locator(target).first().screenshot();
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

test("everything fits on narrow screens and with larger text", async () => {
  for (const width of [320, 768]) {
    for (const textSize of [16, 24]) {
      for (const deviceScaleFactor of [1, 1.5, 3]) {
        const page = await visit("", { viewport: { width, height: 900 }, textSize, deviceScaleFactor });
        await drawn(page);
        const clipped = await page.evaluate(() => {
          const outside = (selector: string, room: (element: Element) => DOMRect) =>
            [...document.querySelectorAll(selector)].flatMap((element) => {
              const box = element.getBoundingClientRect();
              // The last column of a canvas is always empty.
              const spare = element instanceof HTMLCanvasElement ? box.width / element.width : 0;
              const { left, right } = room(element);
              return box.left < left - 0.1 || box.right - spare > right + 0.1 ? [selector, box.left, box.right] : [];
            });
          const app = document.getElementById("app")!.getBoundingClientRect();
          return [
            ...outside(".guide a, .links > *, .title h1, .shows figure, .map > canvas", () => app),
            ...outside(".shows canvas", (canvas) => canvas.parentElement!.getBoundingClientRect()),
          ];
        });
        expect({ width, textSize, deviceScaleFactor, clipped }).toEqual({ width, textSize, deviceScaleFactor, clipped: [] });
        await page.context().close();
      }
    }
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

test("searches without a match show no glyphs, and punctuation only finds itself", async () => {
  const page = await visit("0041");
  const search = page.getByRole("searchbox", { name: "search" });
  const wall = page.getByRole("listbox", { name: "all glyphs" });
  for (const query of ["zzzzzzzzzz", "---"]) {
    await search.fill(query);
    await page.getByText("no matches").waitFor();
    expect(await wall.count()).toBe(0);
  }
  for (const [query, codepoint] of [["-", "U+002D"], ["_", "U+005F"]] as const) {
    await search.fill(query);
    await page.getByText("1 match", { exact: true }).waitFor();
    await page.getByRole("option", { name: codepoint, selected: true }).waitFor();
  }
  // A link to a glyph brings the wall back.
  await search.fill("zzzzzzzzzz");
  await page.evaluate(() => { location.hash = "0051"; });
  await page.getByRole("option", { name: "U+0051", selected: true }).waitFor();
  expect(await search.inputValue()).toBe("");
  await page.context().close();
});

test("the picked glyph is in sight when the wall gets the focus", async () => {
  for (const textSize of [16, 24]) {
    const page = await visit("", { viewport: { width: 320, height: 640 }, textSize });
    await page.getByRole("searchbox", { name: "search" }).focus();
    for (const _ of ["bold", "crossed-seven", "double-story", "empty-zero", "slashed-zero", "wall"]) {
      await page.keyboard.press("Tab");
    }
    expect(await page.locator(".map").evaluate((map) => map === document.activeElement)).toBe(true);
    const onTop = await page.locator(".picked").evaluate((picked) => {
      const { left, right, top, bottom } = picked.getBoundingClientRect();
      return [top + 1, bottom - 1].map((y) => picked.contains(document.elementFromPoint((left + right) / 2, y)));
    });
    expect({ textSize, onTop }).toEqual({ textSize, onTop: [true, true] });
    await page.context().close();
  }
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
  const everything = () => page.getByText(/^[\d,]+ match/).waitFor({ state: "hidden" });
  await search.fill("0067");
  await picked("U+0067");
  await search.fill("");
  await everything();
  const [x, y] = await picked("U+0067");
  const wall = (await page.locator(".map").boundingBox())!;
  const position = { x: x - wall.x, y: y - wall.y };

  // A link to a glyph that isn't a match ends the search.
  await search.fill("0068");
  await picked("U+0068");
  await page.evaluate(() => { location.hash = "0051"; });
  await everything();
  await page.getByRole("option", { name: "U+0051", selected: true }).waitFor();
  expect(await search.inputValue()).toBe("");

  await page.locator(".map").click({ position });
  await picked("U+0067");
  await page.keyboard.press("ArrowRight");
  await picked("U+0068");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowUp");
  await picked("U+0068");
  await page.waitForURL(/#0068$/);

  // The page follows the keyboard to the far end of the wall.
  await page.keyboard.press("End");
  const last = (await page.getByRole("option", { selected: true }).boundingBox())!;
  expect(last.y).toBeGreaterThan(0);
  expect(last.y).toBeLessThan(page.viewportSize()!.height);
  // And typing brings back the top, where the matches are.
  await search.fill("0067");
  const [, top] = await picked("U+0067");
  expect(top).toBeGreaterThan(0);
  expect(top).toBeLessThan(page.viewportSize()!.height);
  await page.context().close();
});

test("the wheel scrolls the page, whatever is under the mouse", async () => {
  const page = await visit("");
  await page.getByRole("radio", { name: "3x" }).check();
  for (const target of [".map", ".text .screen"]) {
    await page.locator(target).evaluate((element) => element.scrollIntoView());
    await page.locator(target).hover({ position: { x: 100, y: 200 } });
    const before = await page.evaluate(() => scrollY);
    await page.mouse.wheel(0, 150);
    await page.waitForFunction((before) => scrollY >= before + 150, before);
  }
  await page.context().close();
});

test("the wall has its own look", async () => {
  const page = await visit("0037");
  const wall = page.locator(".wall");
  const picture = () => page.locator(".map > canvas").evaluate((canvas: HTMLCanvasElement) => canvas.toDataURL());
  const command = await page.locator(".command code").innerText();
  const plain = await picture();
  await wall.getByRole("checkbox", { name: "bold" }).check();
  await drawn(page);
  const bold = await picture();
  expect(bold).not.toBe(plain);
  await wall.getByRole("checkbox", { name: "crossed-seven" }).check();
  await drawn(page);
  expect(await picture()).not.toBe(bold);
  // What's picked is the drawing that's on the wall now, so it can be edited.
  await page.getByRole("option", { name: "U+0037, crossed-seven", selected: true }).waitFor();
  await page.getByText("digit seven, crossed-seven").waitFor();
  expect(await page.locator(".command code").innerText()).toBe(command);
  await wall.getByRole("checkbox", { name: "crossed-seven" }).uncheck();
  await wall.getByRole("checkbox", { name: "bold" }).uncheck();
  await drawn(page);
  expect(await picture()).toBe(plain);
  await page.context().close();
});

test("the default ttf download includes regular and bold in a zip", async () => {
  const page = await visit("", { userAgent: MAC });
  const commands = (await page.locator(".command code").innerText()).split("\n");
  const { name, path } = await download(page, "download ttf");
  expect(name).toBe("CozetteVector-ttf.zip");
  const unzipped = join(folder, "both");
  await $`unzip -q ${path} -d ${unzipped}`;
  const files = ["CozetteVector.ttf", "CozetteVectorBold.ttf"];
  expect((await $`ls ${unzipped}`.text()).trim().split("\n").sort()).toEqual(files);
  for (const [index, file] of files.entries()) {
    const out = join(folder, `cli-${file}`);
    await $`${{ raw: `${cli} ${commands[index]!.split(" -- ")[1]}` }} --out ${out}`.cwd(root).quiet();
    const [ours, built] = [await Bun.file(join(unzipped, file)).bytes(), await Bun.file(out).bytes()];
    expect(Buffer.from(ours).equals(Buffer.from(built))).toBe(true);
  }

  // The sample text can show either one without changing what's downloaded.
  const bold = page.locator("#try").getByRole("checkbox", { name: "bold" });
  expect(await bold.isChecked()).toBe(false);
  await bold.check();
  expect((await page.locator(".command code").innerText()).split("\n")).toEqual(commands);
  await page.context().close();
});

test("a ttc is one file with both weights", async () => {
  const page = await visit("", { userAgent: MAC });
  await page.locator(".font").getByRole("radio", { name: "bold", exact: true }).check();
  await page.getByRole("radio", { name: /^ttc/ }).check();
  const command = await page.locator(".command code").innerText();
  expect(command).toEndWith("build --format ttc --ligatures");
  const { name, path } = await download(page, "download ttc, regular + bold");
  expect(name).toBe("CozetteVector.ttc");
  const out = join(folder, "command.ttc");
  await $`${{ raw: `${cli} ${command.split(" -- ")[1]}` }} --out ${out}`.cwd(root).quiet();
  expect(Buffer.from(await Bun.file(path).bytes()).equals(await Bun.file(out).bytes())).toBe(true);

  // The sample text can show either one without changing what's downloaded.
  const bold = page.locator("#try").getByRole("checkbox", { name: "bold" });
  expect(await bold.isChecked()).toBe(false);
  await bold.check();
  expect(await page.locator(".command code").innerText()).toBe(command);
  await page.context().close();
});

test("only what a format can do is on offer, and the rest comes back later", async () => {
  const page = await visit("");
  const font = page.locator(".font");
  const pick = (format: string) => font.getByRole("radio", { name: new RegExp(`^${format}`) }).check();
  await font.getByRole("radio", { name: "bold", exact: true }).check();
  await font.getByRole("radio", { name: "39 px" }).check();
  const command = await page.locator(".command code").innerText();
  const groups = { weight: true, ligatures: true, size: true };
  for (const [format, shown] of Object.entries({
    otb: groups,
    ttf: { ...groups, size: false },
    ttc: { ...groups, weight: false, size: false },
    otf: { ...groups, size: false },
    psf: { ...groups, weight: false, ligatures: false },
    bdf: { ...groups, ligatures: false },
    woff2: { ...groups, size: false },
    flf: { ...groups, ligatures: false },
  })) {
    await pick(format);
    for (const [name, there] of Object.entries(shown)) {
      expect({ format, name, there: (await font.getByRole("group", { name, exact: true }).count()) > 0 }).toEqual({ format, name, there });
    }
    expect((await page.locator(".command code").innerText()).includes("--scale 3")).toBe(shown.size);
  }
  await pick("otb");
  expect(await page.locator(".command code").innerText()).toBe(command);
  await page.context().close();
});

test("bitmap fonts come in four sizes", async () => {
  const page = await visit("", { userAgent: MAC });
  const font = page.locator(".font");
  await font.getByRole("radio", { name: /^otb/ }).check();
  await font.getByRole("radio", { name: "regular", exact: true }).check();
  const sizes = font.getByRole("group", { name: "size", exact: true });
  const option = (scale: number) => sizes.getByRole("radio", { name: `${13 * scale} px` });
  expect(await sizes.getByRole("radio").count()).toBe(4);
  expect(await option(1).isChecked()).toBe(true);
  for (const [scale, height] of [[4, "52"], [3, "39"], [2, "26"], [1, "13"]] as const) {
    await option(scale).check();
    await sizes.getByText(`${scale}x, ${6 * scale} × ${height} px cells.`, { exact: true }).waitFor();
    await font.getByText(`font size to ${height} px.`).waitFor();
    const command = await page.locator(".command code").innerText();
    if (scale === 1) expect(command).not.toContain("--scale");
    else expect(command).toContain(`--scale ${scale}`);
  }

  await option(3).check();
  const command = await page.locator(".command code").innerText();
  const { name, path } = await download(page, "download otb");
  expect(name).toBe("CozetteCustom3x.otb");
  const out = join(folder, "command.otb");
  await $`${{ raw: `${cli} ${command.split(" -- ")[1]}` }} --out ${out}`.cwd(root).quiet();
  expect(Buffer.from(await Bun.file(path).bytes()).equals(await Bun.file(out).bytes())).toBe(true);

  await font.getByRole("radio", { name: /^psf/ }).check();
  expect(await sizes.getByText("needs linux 6.3 or newer.").count()).toBe(2);
  await page.context().close();
});

test("the page downloads the file its command would build", async () => {
  const page = await visit("");
  const glyphs = async () => parseInt((await page.getByTestId("count").innerText()).replace(",", ""));
  const everything = await glyphs();
  const style = page.locator(".font");
  await page.getByRole("textbox", { name: "name" }).fill("Tea Time");
  await style.getByRole("radio", { name: "bold", exact: true }).check();
  await style.getByRole("checkbox", { name: "crossed-seven" }).check();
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
  expect(await style.getByRole("radio", { name: "bold", exact: true }).count()).toBe(0);
  await page.getByText(/^[1-9]\d\d characters$/).waitFor();
  expect(await page.getByRole("button", { name: "download psf" }).isEnabled()).toBe(true);
  await page.context().close();
});

test("a download that's done isn't about settings that changed since", async () => {
  const page = await visit("");
  const start = await holdWorker(page);
  const saving = page.waitForEvent("download");
  await page.getByRole("button", { name: "download otb" }).click();
  await page.getByRole("radio", { name: /^bdf/ }).check();
  start();
  expect((await saving).suggestedFilename()).toBe("cozette-otb.zip");
  await page.getByRole("button", { name: "download bdf" }).waitFor();
  expect(await page.getByText(/^saved /).count()).toBe(0);
  await download(page, "download bdf");
  await page.getByText(/^saved cozette-bdf\.zip/).waitFor();
  await page.context().close();
});

test("a console font is counted and shown the way it's built", async () => {
  const page = await visit("");
  const count = page.getByTestId("count");
  const field = page.getByLabel("sample text in your font");
  /** The pixels right of the letter, where the tail of a q ends. */
  const beside = async (text: string) => {
    await field.fill(text);
    await field.blur();
    await drawn(page);
    return page.locator(".text .stage canvas").evaluate((canvas: HTMLCanvasElement) =>
      canvas.getContext("2d")!.getImageData(8 + 6, 8, 6, 13).data.join(),
    );
  };
  await page.getByRole("radio", { name: "1x" }).check();
  expect(await beside("q ")).not.toBe(await beside("a "));

  const start = await holdWorker(page);
  await page.getByRole("radio", { name: /^psf/ }).check();
  await drawn(page);
  expect(await count.count()).toBe(0);
  start();
  await page.getByText(/^[1-9]\d\d characters$/).waitFor();
  expect(await beside("q ")).toBe(await beside("a "));

  await page.getByRole("textbox", { name: "ranges" }).fill("0300-036F");
  await page.locator(".result").getByRole("alert").waitFor();
  expect(await count.count()).toBe(0);
  expect(await page.getByRole("button", { name: "download psf" }).isDisabled()).toBe(true);
  await page.context().close();
});

test("the page starts with a file that works on the visitor's system", async () => {
  for (const [userAgent, format] of [[LINUX, "otb"], [MAC, "ttf"]] as const) {
    const page = await visit("", { userAgent });
    await page.getByRole("button", { name: `download ${format}` }).waitFor();
    await page.context().close();
  }
});

test("links go to a part of the page or to a glyph", async () => {
  const page = await visit("get");
  const current = (name: string) => page.locator('[aria-current="location"]').getByText(name, { exact: true }).waitFor();
  await current("get it");
  await page.getByRole("navigation", { name: "on this page" }).getByRole("link", { name: "see it" }).click();
  await current("see it");
  await page.evaluate(() => { location.hash = "0067"; });
  await page.getByRole("region", { name: "U+0067" }).waitFor();
  await current("glyphs");
  // Blank glyphs aren't on the wall, so a link to one changes nothing.
  await page.evaluate(() => { location.hash = "0020"; });
  await drawn(page);
  await page.getByRole("option", { name: "U+0067", selected: true }).waitFor();
  await page.context().close();
});

test("links that don't lead to a glyph leave the page alone", async () => {
  const page = await visit("%");
  await page.getByRole("region", { name: "U+1F408" }).waitFor();
  // Picking a glyph changes the address a little later, unless something else does first.
  await page.getByRole("searchbox", { name: "search" }).fill("0067");
  await page.getByRole("region", { name: "U+0067" }).waitFor();
  await page.evaluate(() => { location.hash = "get"; });
  await page.waitForTimeout(400);
  expect(new URL(page.url()).hash).toBe("#get");
  await page.context().close();
});

test("the night moves unless motion is off", async () => {
  for (const reducedMotion of ["no-preference", "reduce"] as const) {
    const page = await visit("", { reducedMotion });
    const picture = () =>
      page.locator(".night canvas").evaluateAll((all) => all.map((canvas) => (canvas as HTMLCanvasElement).toDataURL()));
    const moves = async () => {
      const before = await picture();
      await page.waitForTimeout(2500);
      const after = await picture();
      return before.map((canvas, index) => canvas !== after[index]);
    };
    const still = [false, false, false];
    if (reducedMotion === "reduce") {
      expect(await moves()).toEqual(still);
      await page.getByRole("button", { name: "motion: off" }).click();
    }
    // The clouds stay where they are. The stars and the moon don't.
    expect(await moves()).toEqual([false, true, true]);
    await page.getByRole("button", { name: "motion: on" }).click();
    await page.getByRole("button", { name: "motion: off" }).waitFor();
    await drawn(page);
    expect(await moves()).toEqual(still);
    await page.reload();
    await page.getByRole("button", { name: "motion: off" }).waitFor();
    await page.context().close();
  }
});

test("motion and colors follow the system while the page is open, until someone picks", async () => {
  const page = await visit("", { reducedMotion: "no-preference" });
  const button = (name: string) => page.getByRole("button", { name, exact: true });
  await button("motion: on").waitFor();
  await button("night").waitFor();
  await page.emulateMedia({ reducedMotion: "reduce", colorScheme: "dark" });
  await button("motion: off").click();
  await button("day").click();
  await page.emulateMedia({ reducedMotion: "no-preference", colorScheme: "light" });
  await page.emulateMedia({ reducedMotion: "reduce", colorScheme: "dark" });
  await drawn(page);
  expect(await button("motion: on").count()).toBe(1);
  expect(await button("night").count()).toBe(1);
  await page.context().close();
});

test("a reload starts over", async () => {
  const page = await visit("");
  const choices = () =>
    page.locator("main input").evaluateAll((all) =>
      all.map((input) => ({ checked: (input as HTMLInputElement).checked, value: (input as HTMLInputElement).value })),
    );
  const fresh = await choices();
  expect(await page.getByRole("radio", { name: "1x" }).isChecked()).toBe(true);
  await page.getByRole("radio", { name: "3x" }).check();
  await page.locator("#try").getByRole("checkbox", { name: "bold" }).check();
  await page.locator(".wall").getByRole("checkbox", { name: "bold" }).check();
  await page.locator(".font").getByRole("checkbox", { name: "crossed-seven" }).check();
  await page.getByRole("radio", { name: /^woff2/ }).check();
  expect(await choices()).not.toEqual(fresh);
  await page.reload();
  await page.locator("main canvas").first().waitFor();
  expect(await choices()).toEqual(fresh);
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
  await page.locator(".font").getByRole("radio", { name: "regular", exact: true }).check();
  const family = page.getByRole("textbox", { name: "name" });
  expect(await family.inputValue()).toBe("Cozette Custom");
  await family.fill("Cozette");
  const built = await download(page, "download bdf");
  expect(await Bun.file(built.path).text()).toBe(edited);
  await page.context().close();
});

test("a drawing can't leave the reach of a font, or keep the page from loading", async () => {
  const page = await visit("0067");
  const undo = page.getByRole("button", { name: "undo" });
  await page.getByRole("application", { name: /latin small letter g/ }).focus();
  for (let i = 0; i < 70; i++) await page.keyboard.press("Shift+ArrowUp");
  await page.getByRole("alert").getByText("that's too far from the cell.").waitFor();
  await page.reload();
  await page.getByText("6 px wide").waitFor();
  expect(await undo.isEnabled()).toBe(true);

  for (const broken of ['"top":200', '"top":"']) {
    await page.evaluate((broken) => {
      for (const [key, value] of Object.entries(localStorage)) {
        localStorage.setItem(key, value.replace(/"top":\d+/g, broken));
      }
    }, broken);
    await page.reload();
    await page.getByText("6 px wide").waitFor();
    expect(await undo.isDisabled()).toBe(true);
  }
  await page.context().close();
});

test("two tabs keep each other's drawings", async () => {
  const page = await visit("0067");
  const other = await page.context().newPage();
  // News from the first tab can arrive too late.
  await other.addInitScript(() => window.addEventListener("storage", (event) => event.stopImmediatePropagation()));
  await other.goto(`${site.url}#0068`);
  const tabs = [page, other];
  for (const tab of tabs) await tab.getByRole("application").focus();
  for (let i = 0; i < 3; i++) for (const tab of tabs) await tab.keyboard.press("]");
  await page.getByText("with your 2 drawings").waitFor();
  for (const tab of tabs) {
    await tab.reload();
    await tab.getByText("9 px wide").waitFor();
    await tab.getByText("with your 2 drawings").waitFor();
  }
  await page.context().close();
});

test("a drawing that couldn't be saved says so until it is", async () => {
  const page = await visit("0067");
  await page.evaluate(() => {
    const { setItem } = Storage.prototype;
    Storage.prototype.setItem = () => { throw new Error("full"); };
    window.addEventListener("room", () => { Storage.prototype.setItem = setItem; });
  });
  const warning = page.getByRole("alert").getByText("this browser couldn't save your drawings");
  await page.getByRole("application").press("]");
  await page.getByRole("alert").getByText("Cozette allows 1 cell for this glyph").waitFor();
  await warning.waitFor();

  await page.evaluate(() => {
    window.dispatchEvent(new Event("room"));
    location.hash = "0068";
  });
  await page.getByRole("application", { name: /latin small letter h/ }).press("]");
  await warning.waitFor({ state: "hidden" });
  await page.reload();
  await page.getByText("with your 2 drawings").waitFor();
  await page.context().close();
});

test("undo ends a stroke, and the cursor stays on the grid", async () => {
  const page = await visit("0067");
  const surface = page.getByRole("application");
  const button = (name: string) => page.getByRole("button", { name });
  const size = (await surface.boundingBox())!.width / 14;
  const at = (x: number, y: number) => ({ position: { x: (x + 4.5) * size, y: (10 - y + 0.5) * size } });
  await surface.hover(at(2, 8));
  await page.mouse.down();
  await page.keyboard.press("Control+z");
  await surface.hover(at(5, 8));
  await page.mouse.up();
  expect(await button("reset").isDisabled()).toBe(true);
  await button("redo").click();
  expect(await button("reset").isEnabled()).toBe(true);
  await button("undo").click();
  expect(await button("reset").isDisabled()).toBe(true);

  await surface.focus();
  for (let i = 0; i < 4; i++) await page.keyboard.press("]");
  for (let i = 0; i < 14; i++) await page.keyboard.press("ArrowRight");
  const said = page.locator(".pad").getByRole("status");
  await said.getByText("column 14").waitFor();
  for (let i = 0; i < 4; i++) await page.keyboard.press("[");
  expect(await button("reset").isDisabled()).toBe(true);
  await page.keyboard.press("ArrowLeft");
  await said.getByText("column 9").waitFor();
  await page.keyboard.press("Space");
  await said.getByText(/^column 9, .*, ink$/).waitFor();
  expect(await button("reset").isEnabled()).toBe(true);
  await page.context().close();
});

test("a glyph that was reset follows the font when it changes", async () => {
  const page = await visit("0067");
  await page.getByRole("application").press("]");
  await page.getByText("with your drawing").waitFor();
  await page.getByRole("button", { name: "reset" }).click();
  await page.getByText("with your drawing").waitFor({ state: "hidden" });

  const checkout = join(folder, "update");
  await $`mkdir ${checkout}`;
  for (const part of ["glyphs", "ligatures", "variants", "psf-subset.txt"]) {
    await cp(join(root, part), join(checkout, part), { recursive: true });
  }
  const drawing = await Bun.file(join(root, gPath)).text();
  await Bun.write(join(checkout, gPath), drawing.replace("#", "."));
  const data = join(folder, "update.data");
  await $`${cli} pack --out ${data}`.cwd(checkout).quiet();
  await page.route(/glyphs-\w+\.data$/, (route) => route.fulfill({ path: data }));
  await page.reload();
  const reset = page.getByRole("button", { name: "reset" });
  await reset.waitFor();
  expect(await reset.isDisabled()).toBe(true);
  expect(await page.getByText("with your drawing").count()).toBe(0);
  // What was drawn before is still there to go back to.
  await page.getByRole("button", { name: "undo" }).click();
  await page.getByText("7 px wide").waitFor();
  await page.context().close();
});

test("drawings only count where the font uses them", async () => {
  const page = await visit("crossed-seven/0037");
  const surface = page.getByRole("application", { name: /digit seven/ });
  await surface.focus();
  await page.keyboard.press("Space");
  const font = page.locator(".font");
  const unzip = page.locator(".command").getByText("unzip cozette-edits.zip");
  await font.getByText("these settings don't use your drawing.").waitFor();
  await font.getByRole("button", { name: "U+0037, crossed-seven, not used" }).waitFor();
  expect(await unzip.count()).toBe(0);

  await font.getByRole("checkbox", { name: "crossed-seven" }).check();
  const included = font.getByRole("checkbox", { name: "with your drawing" });
  await included.waitFor();
  await unzip.waitFor();
  await included.uncheck();
  expect(await unzip.count()).toBe(0);

  await included.check();
  await page.getByRole("textbox", { name: "ranges" }).fill("0041");
  await font.getByText("these settings don't use your drawing.").waitFor();
  await page.context().close();
});
