import { useEffect, useMemo, useRef, useState } from "preact/hooks";
import type { Edit, GlyphInfo, Recipe } from "../builder.ts";
import { Choices, Copy, save, sizeOf, Toggle } from "./controls.tsx";
import { changed, useDocs } from "./edits.ts";
import { useFont } from "./font.ts";
import { hex } from "./glyph.ts";
import { ligaturesFor, lookupFor, NO_EDITS } from "./lookup.ts";
import { Pix } from "./Pix.tsx";
import { narrowerThan } from "./pixels.ts";
import { psfCharacters } from "./psf.ts";
import { covers, emptyRange, inRanges, PRESETS, type Range, readRanges, tidy, without, writeRanges } from "./ranges.ts";
import { link } from "./route.ts";
import { Screen } from "./Screen.tsx";
import { useStored } from "./stored.ts";
import { markup, restyle } from "./text.ts";

type Format = Recipe["format"];

const FORMATS: [kind: string, formats: [Format, string][]][] = [
  ["bitmap, looks best", [
    ["otb", "for linux and the bsds. if your terminal takes bitmap fonts, this is the one."],
    ["bdf", "plain text and very old. for x11 tools, and for converting to other formats."],
    ["psf", "for the linux console, the one without a desktop. holds 512 glyphs at most, so it gets a selection."],
  ]],
  ["vector, for apps that can't use bitmaps", [
    ["ttf", "for windows, macs, vs code and most graphical apps."],
    ["otf", "the same shapes in another wrapper, for apps that are picky about ttf."],
    ["woff2", "for web pages."],
  ]],
];

interface Settings {
  format: Format;
  /** Null until someone types one. */
  family: string | null;
  bold: boolean;
  doubled: boolean;
  alternates: string[];
  ligatures: boolean;
  /** Null is everything. Kept as typed, so a typo stays there to be fixed. */
  ranges: string | null;
  emoji: boolean;
  icons: boolean;
  edits: boolean;
}

const DEFAULTS: Settings = {
  format: "otb", family: null, bold: false, doubled: false, alternates: [], ligatures: false,
  ranges: null, emoji: true, icons: true, edits: true,
};

const PREVIEW = markup(
  `$LEAF$~/desk$NC$ $DIM$\u{e0a0} main$NC$ $LAMP$❯$NC$ cat tea.txt
The quick brown fox jumps over 1234567890
$DIM$() [] {} /\\ | == != <= >= -> => $NC$

$ROSE$Zażółć gęślą jaźń, příliš žluťoučký kůň$NC$
$SKY$Съешь ещё мягких булок, ξεσκεπάζω$NC$
$VIOLET$いろはにほへと ちりぬるを$NC$  $LEAF$∀x∈ℝ ⌈x⌉ → ⍳⍵$NC$

$LINE$┌──────────┬──────────┐
│$NC$ ▁▂▃▄▅▆▇█ $LINE$│$NC$ ⣀⣤⣶⣿⣶⣤⣀  $LINE$│
└──────────┴──────────┘
$LAMP$🌙 🐈 🍵 📚 🕯 $HEART$♥ $NC$\u{f07b} \u{e606} \u{e7a8} \u{f015} \u{f0f4}`,
);

/** The name a release has. */
const releaseName = ({ format, doubled }: Settings) =>
  ["ttf", "otf", "woff2"].includes(format) ? "CozetteVector" : doubled ? "CozetteHiDpi" : "Cozette";

/** A font that's different from the release needs its own name, or it clashes with one that's installed. */
function suggestedName(settings: Settings, edited: boolean): string {
  const { doubled, alternates, ranges, emoji, icons } = settings;
  const custom = (canBeBold(settings) && settings.bold) || (canJoin(settings) && settings.ligatures);
  if (!custom && !doubled && !alternates.length && ranges === null && emoji && icons && !edited) return "";
  return doubled ? "Cozette Custom HiDpi" : "Cozette Custom";
}

const canBeBold = ({ format }: Settings) => format !== "psf";
const canJoin = ({ format }: Settings) => format !== "psf" && format !== "bdf";

function familyProblem(family: string, bold: boolean): string {
  if (!/^[a-z\d ]*$/i.test(family)) return "a family name can only have plain letters, digits and spaces.";
  // Fonts have 31 characters for the family and the style together.
  const most = bold ? 26 : 23;
  return family.length > most ? `a family name can be ${most} characters long, and this is ${family.length}.` : "";
}

interface Reading {
  recipe: Recipe;
  problem: string;
}

function recipeOf(settings: Settings, suggested: string): Reading {
  const { format, doubled, alternates, emoji, icons } = settings;
  const recipe: Recipe = { format };
  const bold = settings.bold && canBeBold(settings);
  const family = settings.family?.trim() || suggested;
  if (family) recipe.family = family;
  if (bold) recipe.bold = true;
  if (doubled) recipe.doubled = true;
  if (alternates.length) recipe.alternates = alternates;
  if (settings.ligatures && canJoin(settings)) recipe.ligatures = true;
  if (!emoji) recipe.emoji = false;
  if (!icons) recipe.icons = false;
  let problem = familyProblem(family, bold);
  if (settings.ranges !== null) {
    try {
      recipe.ranges = tidy(readRanges(settings.ranges));
    } catch (error) {
      problem = message(error);
    }
  }
  return { recipe, problem };
}

const message = (error: unknown) => (error instanceof Error ? error.message : String(error));

export function Customizer() {
  const font = useFont();
  const { docs } = useDocs();
  const [stored, store] = useStored<Partial<Settings>>("recipe", {});
  const settings: Settings = { ...DEFAULTS, ...stored };
  const set = (change: Partial<Settings>) => {
    store({ ...settings, ...change });
    setOutcome(null);
  };
  const [building, setBuilding] = useState(false);
  const [outcome, setOutcome] = useState<{ error?: string; saved?: string } | null>(null);
  const [preview, setPreview] = useState(PREVIEW);
  const [scale, setScale] = useState(narrowerThan(44) ? 1 : 2);

  const key = JSON.stringify(settings);
  const yours = useMemo(() => changed(font, docs), [font, docs]);
  const edits = settings.edits ? yours : NO_EDITS;
  const suggested = suggestedName(settings, edits.length > 0);
  const { recipe, problem } = useMemo(() => recipeOf(settings, suggested), [key, suggested]);
  /** The preview stays with the last recipe that made sense. */
  const sound = useRef(recipe);
  if (!problem) sound.current = recipe;
  const shown = sound.current;

  const kept = useMemo(() => {
    const { ranges, emoji, icons } = shown;
    const keep = ({ codepoint, group }: GlyphInfo) =>
      (!ranges || inRanges(ranges, codepoint)) &&
      !(group === "emoji" && emoji === false) &&
      !(group === "icons" && icons === false);
    return new Set([...font.glyphs.values()].filter(keep).map(({ codepoint }) => codepoint));
  }, [font, shown]);

  const console = useConsole(shown, edits);
  const characters = console.characters ?? kept;
  const lookup = useMemo(
    () =>
      lookupFor(font, {
        bold: shown.bold ?? false,
        alternates: shown.alternates ?? [],
        edits,
        keep: ({ codepoint }) => characters.has(codepoint),
      }),
    [font, shown, edits, characters],
  );
  const ligatures = useMemo(
    () => (shown.ligatures ? ligaturesFor(font, lookup, shown.bold ?? false) : undefined),
    [font, lookup, shown],
  );
  const trouble = problem || console.error;
  const empty = recipe.ranges && emptyRange(font, recipe.ranges);

  const build = async () => {
    setBuilding(true);
    setOutcome(null);
    try {
      const { fileName, bytes } = await font.build(recipe, edits.length ? edits : undefined);
      save(fileName, bytes);
      setOutcome({ saved: `saved ${fileName}, ${sizeOf(bytes.length)}.` });
    } catch (error) {
      setOutcome({ error: message(error) });
    }
    setBuilding(false);
  };

  const ranges = recipe.ranges ?? null;
  const toggleRange = (preset: Range[], on: boolean) => {
    const next = on ? tidy([...(ranges ?? []), ...preset]) : without(ranges ?? [], preset);
    set({ ranges: writeRanges(next) });
  };
  const command = problem ? "" : font.command(recipe);

  return (
    <div class="customizer">
      <div class="bar">
        <h1><Pix text="build your own" scale={3} /></h1>
        <p class="aside">
          the file is made right here in your browser. want it plain?{" "}
          <a href="https://github.com/the-moonwitch/Cozette/releases/latest">the latest release</a> has ready-made ones.
        </p>
      </div>
      <div class="split">
        <form
          class="options"
          onSubmit={(event) => {
            event.preventDefault();
            void build();
          }}
        >
          <fieldset>
            <legend><Pix text="format" /></legend>
            {FORMATS.map(([kind, formats]) => (
              <div class="formats" key={kind}>
                <p class="kind"><Pix text={kind} /></p>
                {formats.map(([format, about]) => (
                  <label class="format" key={format}>
                    <input
                      type="radio"
                      name="format"
                      checked={settings.format === format}
                      onChange={() => set({ format })}
                    />
                    <Pix text={format} />
                    <small>{about}</small>
                  </label>
                ))}
              </div>
            ))}
            <p class="hint">
              the vector ones are outlines traced around the pixels. they're only truly crisp at 13 px
              and its multiples, and some systems blur them even there.
            </p>
          </fieldset>

          <fieldset>
            <legend><Pix text="style" /></legend>
            <Toggle
              label="bold"
              checked={settings.bold && canBeBold(settings)}
              disabled={!canBeBold(settings)}
              onChange={(bold) => set({ bold })}
            >
              {canBeBold(settings)
                ? "every stroke one pixel wider, same cells"
                : "not for psf: bold letters are wider than the console's cells"}
            </Toggle>
            <Toggle label="doubled" checked={settings.doubled} onChange={(doubled) => set({ doubled })}>
              every pixel becomes four, for high-dpi screens
            </Toggle>
            {font.alternates.map((name) => (
              <Toggle
                key={name}
                label={name}
                checked={settings.alternates.includes(name)}
                onChange={(on) =>
                  set({ alternates: on ? [...settings.alternates, name] : settings.alternates.filter((other) => other !== name) })
                }
              >
                {font.variants.get(name)!.size} glyphs drawn another way
              </Toggle>
            ))}
            <Toggle
              label="ligatures"
              checked={settings.ligatures && canJoin(settings)}
              disabled={!canJoin(settings)}
              onChange={(ligatures) => set({ ligatures })}
            >
              {canJoin(settings) ? (
                <>
                  {font.ligatures.map(({ text }) => text).join(" ")} get drawn as one shape. vs code only
                  shows them with "font ligatures" turned on in its settings
                </>
              ) : (
                `not for ${settings.format}: the format can only draw one character at a time`
              )}
            </Toggle>
            <label class="field">
              <Pix text="family name" />
              <input
                value={settings.family ?? suggested}
                placeholder={releaseName(settings)}
                spellcheck={false}
                autocomplete="off"
                onInput={(event) => set({ family: event.currentTarget.value })}
                onBlur={() => !settings.family?.trim() && set({ family: null })}
              />
            </label>
            {!!suggested && settings.family === null && (
              <p class="hint">
                its own name, so it can sit next to a Cozette you've already installed. call it anything.
              </p>
            )}
          </fieldset>

          <fieldset>
            <legend><Pix text="characters" /></legend>
            {settings.format === "psf" && (
              <p class="hint">
                console fonts only ever hold the set in{" "}
                <a href="https://github.com/the-moonwitch/Cozette/blob/main/psf-subset.txt">psf-subset.txt</a>.
                what you pick here can narrow that down, but not add to it.
              </p>
            )}
            <Toggle
              label="everything"
              checked={settings.ranges === null}
              onChange={(all) => set({ ranges: all ? null : writeRanges(PRESETS[0]![1]) })}
            />
            {settings.ranges !== null && (
              <>
                <div class="presets" role="group" aria-label="common ranges">
                  {PRESETS.map(([name, preset]) => (
                    <Toggle
                      key={name}
                      label={name}
                      checked={!!ranges && covers(ranges, preset)}
                      onChange={(on) => toggleRange(preset, on)}
                    />
                  ))}
                </div>
                <label class="field stacked">
                  <Pix text="ranges" />
                  <textarea
                    class="ranges"
                    rows={3}
                    value={settings.ranges}
                    spellcheck={false}
                    aria-invalid={!!problem}
                    onInput={(event) => set({ ranges: event.currentTarget.value })}
                  />
                </label>
                {empty && (
                  <p class="hint">Cozette has nothing in {writeRanges([empty])}, so that range adds no glyphs.</p>
                )}
              </>
            )}
            <Toggle label="emoji" checked={settings.emoji} onChange={(emoji) => set({ emoji })}>
              leaving them out lets your system's color emoji show instead
            </Toggle>
            <Toggle label="icons" checked={settings.icons} onChange={(icons) => set({ icons })}>
              nerd font symbols. your prompt's powerline arrows are in here too, so they go away with them
            </Toggle>
          </fieldset>

          {!!yours.length && (
            <fieldset>
              <legend><Pix text="your drawings" /></legend>
              <Toggle
                label={`use my ${yours.length === 1 ? "edited glyph" : `${yours.length} edited glyphs`}`}
                checked={settings.edits}
                onChange={(on) => set({ edits: on })}
              >
                {yours.map(({ codepoint }) => `U+${hex(codepoint)}`).slice(0, 6).join(", ")}
                {yours.length > 6 && " and more"}, from <a href={link({ view: "edit" })}>the editor</a>
              </Toggle>
            </fieldset>
          )}
        </form>

        <div class="result">
          <Choices
            label="preview size"
            options={[1, 2, 3].map((size): [number, string] => [size, `${size}x`])}
            value={scale}
            onChange={setScale}
          />
          <Screen
            content={preview}
            onContent={(next) => setPreview(restyle(preview, next.text))}
            lookup={lookup}
            ligatures={ligatures}
            scale={settings.doubled ? 2 * scale : scale}
            label="preview of your font"
          />
          {!trouble && (
            <p>
              <strong data-testid="count">{characters.size.toLocaleString("en")}</strong>{" "}
              {settings.format === "psf" ? "characters" : "glyphs"}.
              {characters.size < font.glyphs.size && " hollow boxes are what your font won't have"}
              {characters.size < font.glyphs.size &&
                (settings.format === "psf"
                  ? ", and the console has no other font to borrow them from."
                  : "; most terminals borrow those from another font.")}
            </p>
          )}
          {trouble && <p class="error" role="alert">{trouble}</p>}
          <button type="button" class="button strong" disabled={building || !!trouble} onClick={build}>
            <Pix text={building ? "building..." : `build ${settings.format}`} scale={2} />
          </button>
          <p role="status">{outcome?.saved}</p>
          {outcome?.error && <p class="error" role="alert">{outcome.error}</p>}
          {command && (
            <div class="command">
              <h2><Pix text="or in a checkout of the repo" /></h2>
              <pre tabIndex={0}>{command}</pre>
              <Copy text={command} label="copy command" />
              {!!edits.length && (
                <p class="hint">
                  the command doesn't know about your drawings. put{" "}
                  <a href={link({ view: "edit" })}>the exported files</a> in the checkout first.
                </p>
              )}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}

interface Console {
  /** Null for formats that hold everything that was asked for. */
  characters: Set<number> | null;
  error: string;
}

/**
 * A console font is a selection, and only the builder knows which glyphs make it. It's quick to
 * build, so asking the real thing beats guessing.
 */
function useConsole(recipe: Recipe, edits: Edit[]): Console {
  const font = useFont();
  const [found, setFound] = useState<Console>({ characters: null, error: "" });
  const latest = useRef(0);
  const wanted = recipe.format === "psf";
  useEffect(() => {
    const turn = ++latest.current;
    const settle = (next: Console) => turn === latest.current && setFound(next);
    if (!wanted) {
      settle({ characters: null, error: "" });
      return;
    }
    font.build(recipe, edits).then(
      ({ bytes }) => settle({ characters: psfCharacters(bytes), error: "" }),
      (error: unknown) => settle({ characters: null, error: message(error) }),
    );
  }, [font, recipe, edits, wanted]);
  return wanted ? found : { characters: null, error: "" };
}
