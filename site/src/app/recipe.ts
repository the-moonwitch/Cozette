import { useEffect, useMemo, useRef, useState } from "preact/hooks";
import type { Edit, Format, GlyphInfo, Recipe } from "../builder.ts";
import { changed, useDocs } from "./edits.ts";
import { useFont } from "./font.ts";
import { ligaturesFor, lookupFor, NO_EDITS, variantFor } from "./lookup.ts";
import { psfCharacters } from "./psf.ts";
import { inRanges, type Range, readRanges, tidy } from "./ranges.ts";
import type { Ligatures, Lookup } from "./text.ts";

/** Both is two files, one for each, unless the format has room for both in one. */
export type Weight = "regular" | "bold" | "both";

/** What was picked. Some of it may not apply to the format, but comes back with one it does. */
export interface Settings {
  format: Format;
  /** Null until someone types one. */
  family: string | null;
  weight: Weight;
  /** How many pixels wide and high each pixel of the drawings is. */
  scale: number;
  alternates: string[];
  ligatures: boolean;
  /** Empty is everything. Kept as typed, so a typo stays there to be fixed. */
  ranges: string;
  emoji: boolean;
  icons: boolean;
  edits: boolean;
}

/** The only systems whose terminals take bitmap fonts. */
const TAKES_BITMAPS = /Linux|BSD|X11/.test(navigator.userAgent) && !/Android/.test(navigator.userAgent);

export const DEFAULTS: Settings = {
  format: TAKES_BITMAPS ? "otb" : "ttf", family: null, weight: "both", scale: 1, alternates: [], ligatures: true,
  ranges: "", emoji: true, icons: true, edits: true,
};

/** The settings that there's a choice about. */
interface Choices {
  weight: boolean;
  ligatures: boolean;
  scale: boolean;
}

/** U+0000 is a box for characters that are missing. */
const CONTROLS: Range[] = [[0x01, 0x1f], [0x7f, 0x9f]];

const isVector = (format: Format) => ["ttf", "ttc", "otf", "woff2"].includes(format);

const choicesFor = (format: Format): Choices => ({
  weight: format !== "psf" && format !== "ttc",
  ligatures: isVector(format) || format === "otb",
  // Outlines have no size of their own.
  scale: !isVector(format),
});

/** The settings without what doesn't apply to the format. */
function applicable(settings: Settings): Settings {
  const { format } = settings;
  const choices = choicesFor(format);
  return {
    ...settings,
    weight: choices.weight ? settings.weight : format === "ttc" ? "both" : "regular",
    ligatures: settings.ligatures && choices.ligatures,
    scale: choices.scale ? settings.scale : 1,
  };
}

/** What a font's name ends with if it's not the normal size. */
const sizeName = (scale: number) => (scale === 1 ? "" : scale === 2 ? "HiDpi" : `${scale}x`);

/** The name the builder uses if the recipe doesn't have one. */
const defaultName = ({ format, scale }: Settings) =>
  isVector(format) ? "CozetteVector" : `Cozette${sizeName(scale)}`;

/**
 * A font that's different from the release needs its own name, or it clashes with one that's
 * installed. Bold fonts belong to the same family, and ligatures only add to it.
 */
function suggestedName(settings: Settings, edited: boolean): string {
  const { scale, alternates, ranges, emoji, icons } = settings;
  if (scale === 1 && !alternates.length && !ranges.trim() && emoji && icons && !edited) return "";
  return `Cozette Custom ${sizeName(scale)}`.trim();
}

function familyProblem(family: string, bold: boolean): string {
  if (!/^[a-z\d ]*$/i.test(family)) return "use only letters (a to z), digits and spaces in the name.";
  // Fonts have 31 characters for the family and the style together.
  const most = bold ? 26 : 23;
  return family.length > most ? `this name is ${family.length} characters long. the limit is ${most}.` : "";
}

export const message = (error: unknown) => (error instanceof Error ? error.message : String(error));

/** One recipe for each file. */
function recipesOf(settings: Settings, suggested: string): { recipes: Recipe[]; problem: string } {
  const { format, weight, scale, alternates, ligatures, emoji, icons } = settings;
  const recipe: Recipe = { format };
  const family = settings.family?.trim() || suggested;
  if (family) recipe.family = family;
  if (scale !== 1) recipe.scale = scale;
  if (alternates.length) recipe.alternates = alternates;
  if (ligatures) recipe.ligatures = true;
  if (!emoji) recipe.emoji = false;
  if (!icons) recipe.icons = false;
  let problem = familyProblem(family, weight === "bold");
  if (settings.ranges.trim()) {
    try {
      recipe.ranges = tidy(readRanges(settings.ranges));
    } catch (error) {
      problem = message(error);
    }
  }
  if (format === "ttc") return { recipes: [recipe], problem };
  const bold = { ...recipe, bold: true };
  return { recipes: { regular: [recipe], bold: [bold], both: [recipe, bold] }[weight], problem };
}

/** What one of the fonts draws. */
interface Face {
  bold: boolean;
  lookup: Lookup;
  ligatures: Ligatures | undefined;
}

export interface Making {
  /** Only what applies to the format. */
  settings: Settings;
  choices: Choices;
  set(change: Partial<Settings>): void;
  recipes: Recipe[];
  /** What's wrong with the settings, if anything. */
  problem: string;
  /** What to call the font if nobody picks a name. */
  suggested: string;
  released: string;
  /** All drawings that are different from the font's, and the ones that go in. */
  drawn: Edit[];
  edits: Edit[];
  /** The drawings that a font with these settings has a place for, even if they're left out. */
  usable: Edit[];
  /** The characters the font will have. */
  characters: Set<number>;
  /** False if those are a guess, because the console font isn't built yet or can't be. */
  counted: boolean;
  faces: Face[];
  /** The one that the sample text is in. */
  face: Face;
  /** Shows the bold one, or the regular one. If it's not going to be downloaded, it is after this. */
  setBold(bold: boolean): void;
}

/** The font that's being made. Everything on the page shows this one. */
export function useMaking(): Making {
  const font = useFont();
  const { docs } = useDocs();
  const [picked, pick] = useState(DEFAULTS);
  const settings = applicable(picked);
  const key = JSON.stringify(settings);

  const drawn = useMemo(() => changed(font, docs), [font, docs]);
  const edits = settings.edits ? drawn : NO_EDITS;
  const suggested = suggestedName(settings, edits.length > 0);
  const { recipes, problem } = useMemo(() => recipesOf(settings, suggested), [key, suggested]);
  /** What's shown stays with the last recipes that made sense. */
  const sound = useRef(recipes);
  if (!problem) sound.current = recipes;
  /** They only differ in weight. */
  const shown = sound.current[0]!;

  const kept = useMemo(() => {
    const { format, ranges, emoji, icons } = shown;
    const keep = ({ codepoint, group }: GlyphInfo) =>
      (!ranges || inRanges(ranges, codepoint)) &&
      // Figlet can't print control characters, so its fonts don't have any.
      !(format === "flf" && inRanges(CONTROLS, codepoint)) &&
      !(group === "emoji" && emoji === false) &&
      !(group === "icons" && icons === false);
    return new Set([...font.glyphs.values()].filter(keep).map(({ codepoint }) => codepoint));
  }, [font, shown]);
  const console = useConsole(shown, edits);
  const characters = console.characters ?? kept;

  const faces = useMemo(
    () =>
      sound.current.flatMap(({ format, bold = false, alternates = [], ligatures }) =>
        (format === "ttc" ? [false, true] : [bold]).map((bold): Face => {
          const lookup = lookupFor(font, {
            bold, alternates, edits, clip: format === "psf", keep: ({ codepoint }) => characters.has(codepoint),
          });
          return { bold, lookup, ligatures: ligatures ? ligaturesFor(font, lookup, bold) : undefined };
        }),
      ),
    [font, sound.current, edits, characters],
  );
  const usable = drawn.filter(({ variant, codepoint }) =>
    characters.has(codepoint) &&
    faces.some(({ bold }) => variantFor(font, codepoint, bold, shown.alternates) === variant),
  );
  const [second, showSecond] = useState(false);

  const set = (change: Partial<Settings>) => pick({ ...picked, ...change });
  return {
    settings,
    choices: choicesFor(settings.format),
    set,
    recipes,
    problem: problem || console.error,
    suggested,
    released: defaultName(settings),
    drawn, edits, usable, characters, faces,
    counted: console.counted,
    face: faces[second ? faces.length - 1 : 0]!,
    setBold: (bold) => (settings.weight === "both" ? showSecond(bold) : set({ weight: bold ? "bold" : "regular" })),
  };
}

/** What came of building a console font. */
interface Tried {
  recipe: Recipe;
  edits: Edit[];
  /** The ones from the last build that worked, if this one didn't. */
  characters: Set<number> | null;
  error: string;
}

/**
 * A console font is a selection, and only the builder knows which glyphs make it. It's quick to
 * build, so asking the real thing beats guessing. Other formats hold everything that was asked for.
 */
function useConsole(recipe: Recipe, edits: Edit[]) {
  const font = useFont();
  const [tried, setTried] = useState<Tried | null>(null);
  const wanted = recipe.format === "psf";
  useEffect(() => {
    if (!wanted) return;
    let late = false;
    const settle = (characters: Set<number> | null, error: string) => {
      if (late) return;
      setTried((last) => ({ recipe, edits, characters: characters ?? last?.characters ?? null, error }));
    };
    font.build(recipe, edits).then(
      ({ bytes }) => settle(psfCharacters(bytes), ""),
      (error: unknown) => settle(null, message(error)),
    );
    return () => void (late = true);
  }, [font, recipe, edits, wanted]);
  if (!wanted) return { characters: null, counted: true, error: "" };
  const done = tried?.recipe === recipe && tried.edits === edits;
  const error = done ? tried.error : "";
  return { characters: tried?.characters ?? null, counted: done && !error, error };
}
