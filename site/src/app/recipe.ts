import { useCallback, useEffect, useMemo, useRef, useState } from "preact/hooks";
import type { Edit, Format, Glyph, GlyphInfo, Recipe } from "../builder.ts";
import { changed, glyphAt, useDocs } from "./edits.ts";
import { useFont } from "./font.ts";
import { ligaturesFor, lookupFor, NO_EDITS } from "./lookup.ts";
import type { Ink } from "./pixels.ts";
import { psfCharacters } from "./psf.ts";
import { inRanges, readRanges, tidy } from "./ranges.ts";
import type { Entry } from "./search.ts";
import { useStored } from "./stored.ts";
import type { Ligatures, Lookup } from "./text.ts";

export interface Settings {
  format: Format;
  /** Null until someone types one. */
  family: string | null;
  bold: boolean;
  doubled: boolean;
  alternates: string[];
  ligatures: boolean;
  /** Empty is everything. Kept as typed, so a typo stays there to be fixed. */
  ranges: string;
  emoji: boolean;
  icons: boolean;
  edits: boolean;
}

const DEFAULTS: Settings = {
  format: "otb", family: null, bold: false, doubled: false, alternates: [], ligatures: false,
  ranges: "", emoji: true, icons: true, edits: true,
};

const canBeBold = (format: Format) => format !== "psf";
const canJoin = (format: Format) => format !== "psf" && format !== "bdf";

/** The name a release has. */
const releaseName = ({ format, doubled }: Settings) =>
  ["ttf", "otf", "woff2"].includes(format) ? "CozetteVector" : doubled ? "CozetteHiDpi" : "Cozette";

/** A font that's different from the release needs its own name, or it clashes with one that's installed. */
function suggestedName(settings: Settings, edited: boolean): string {
  const { format, doubled, alternates, ranges, emoji, icons } = settings;
  const custom = (canBeBold(format) && settings.bold) || (canJoin(format) && settings.ligatures);
  if (!custom && !doubled && !alternates.length && !ranges.trim() && emoji && icons && !edited) return "";
  return doubled ? "Cozette Custom HiDpi" : "Cozette Custom";
}

function familyProblem(family: string, bold: boolean): string {
  if (!/^[a-z\d ]*$/i.test(family)) return "use only letters (a to z), digits and spaces in the name.";
  // Fonts have 31 characters for the family and the style together.
  const most = bold ? 26 : 23;
  return family.length > most ? `this name is ${family.length} characters long. the limit is ${most}.` : "";
}

export const message = (error: unknown) => (error instanceof Error ? error.message : String(error));

function recipeOf(settings: Settings, suggested: string): { recipe: Recipe; problem: string } {
  const { format, doubled, alternates, emoji, icons } = settings;
  const recipe: Recipe = { format };
  const bold = settings.bold && canBeBold(format);
  const family = settings.family?.trim() || suggested;
  if (family) recipe.family = family;
  if (bold) recipe.bold = true;
  if (doubled) recipe.doubled = true;
  if (alternates.length) recipe.alternates = alternates;
  if (settings.ligatures && canJoin(format)) recipe.ligatures = true;
  if (!emoji) recipe.emoji = false;
  if (!icons) recipe.icons = false;
  let problem = familyProblem(family, bold);
  if (settings.ranges.trim()) {
    try {
      recipe.ranges = tidy(readRanges(settings.ranges));
    } catch (error) {
      problem = message(error);
    }
  }
  return { recipe, problem };
}

export interface Making {
  settings: Settings;
  set(change: Partial<Settings>): void;
  recipe: Recipe;
  /** What's wrong with the settings, if anything. */
  problem: string;
  /** What to call the font if nobody picks a name. */
  suggested: string;
  released: string;
  boldable: boolean;
  joinable: boolean;
  /** All drawings that are different from the font's, and the ones that go in. */
  drawn: Edit[];
  edits: Edit[];
  /** The characters the font will have. */
  characters: Set<number>;
  lookup: Lookup;
  ligatures: Ligatures | undefined;
  look(entry: Entry): { glyph: Glyph; ink: Ink };
}

/** The font that's being made. Everything on the page shows this one. */
export function useMaking(): Making {
  const font = useFont();
  const { docs } = useDocs();
  const [stored, store] = useStored<Partial<Settings>>("recipe", {});
  const settings: Settings = { ...DEFAULTS, ...stored };
  const key = JSON.stringify(settings);

  const drawn = useMemo(() => changed(font, docs), [font, docs]);
  const edits = settings.edits ? drawn : NO_EDITS;
  const suggested = suggestedName(settings, edits.length > 0);
  const { recipe, problem } = useMemo(() => recipeOf(settings, suggested), [key, suggested]);
  /** What's shown stays with the last recipe that made sense. */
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
  const look = useCallback(
    ({ info, variant }: Entry): { glyph: Glyph; ink: Ink } => {
      const { codepoint } = info;
      const edited = drawn.some((edit) => edit.codepoint === codepoint && edit.variant === variant);
      const glyph = (variant === null && lookup(codepoint)) || glyphAt(font, { variant, codepoint })!;
      return { glyph, ink: edited ? "leaf" : variant !== null || characters.has(codepoint) ? "ink" : "faint" };
    },
    [font, lookup, characters, drawn],
  );

  return {
    settings,
    set: (change) => store({ ...settings, ...change }),
    recipe,
    problem: problem || console.error,
    suggested,
    released: releaseName(settings),
    boldable: canBeBold(settings.format),
    joinable: canJoin(settings.format),
    drawn, edits, characters, lookup, ligatures, look,
  };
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
