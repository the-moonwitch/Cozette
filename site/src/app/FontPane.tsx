import type { ComponentChildren } from "preact";
import { useMemo } from "preact/hooks";
import type { Format } from "../builder.ts";
import { Download } from "./Download.tsx";
import { Drawings } from "./Drawings.tsx";
import type { Place } from "./edits.ts";
import { useFont } from "./font.ts";
import { ASCENT, CELL, DESCENT, LINE } from "./glyph.ts";
import { looksOf } from "./lookup.ts";
import { Option, Usual } from "./Option.tsx";
import { Pix } from "./Pix.tsx";
import { Print } from "./Print.tsx";
import { covers, PRESETS, type Range, tidy, without, writeRanges } from "./ranges.ts";
import { DEFAULTS, type Making } from "./recipe.ts";
import { SHOWN } from "./samples.ts";
import { Section } from "./Section.tsx";
import { markup } from "./text.ts";

const FORMATS: { format: Format; where: string; about: string }[] = [
  {
    format: "otb",
    where: "linux and bsd terminals",
    about: "the original bitmaps, at 13, 26, 39 or 52 px.",
  },
  {
    format: "ttf",
    where: "mac, windows, vs code",
    about: "for apps that need a scalable font. sharpest at multiples of 13 px.",
  },
  {
    format: "ttc",
    where: "regular and bold in one file",
    about: "a truetype collection. some apps require separate ttf files.",
  },
  {
    format: "otf",
    where: "if ttf doesn't work",
    about: "the same outlines as ttf, in cff format.",
  },
  {
    format: "psf",
    where: "linux virtual console",
    about: "limited to 512 glyphs. use otb or ttf in a terminal emulator.",
  },
  {
    format: "bdf",
    where: "older x11 programs, font tools",
    about: "the same bitmaps as otb, in plain text.",
  },
  {
    format: "woff2",
    where: "websites",
    about: "a compressed web font for use in css.",
  },
  {
    format: "flf",
    where: "figlet and toilet banners",
    about: "big letters made of block characters, 4 lines high.",
  },
];

/** What the variants change. */
const VARIANTS: Record<string, string> = {
  "crossed-seven": "adds a crossbar to 7.",
  "double-story": "gives a and g a second loop.",
  "empty-zero": "takes the dot out of 0. it looks just like a capital O.",
  "slashed-zero": "puts a slash through 0 instead of a dot.",
};

const SCALES = [1, 2, 3, 4];
/** Consoles before linux 6.3 only take characters up to this many pixels high. */
const OLD_CONSOLE = 32;

function aboutSize(format: Format, scale: number): string {
  const [width, height] = [scale * CELL, scale * LINE];
  if (format === "flf") {
    // A character is 2 pixels wide and 4 high, and the baseline is between two lines.
    const lines = Math.ceil((scale * ASCENT) / 4) + Math.ceil((scale * DESCENT) / 4);
    const needs = scale % 2 ? "your terminal font needs octants, like cozette’s." : "works with any terminal font.";
    return `${width / 2} characters × ${lines} lines. ${needs}`;
  }
  return `${scale}x, ${width} × ${height} px cells.${format === "psf" && height > OLD_CONSOLE ? " needs linux 6.3 or newer." : ""}`;
}

const [WORD, OPERATORS] = [markup("cozy"), markup("-> != =>")];

/** The font to download, and everything that can be different about it. */
export function FontPane({ making, onPick }: { making: Making; onPick(place: Place): void }) {
  const font = useFont();
  const { settings, choices, set, recipes, problem } = making;
  const { weight, alternates } = settings;
  const looks = useMemo(() => looksOf(font), [font]);
  const ranges = recipes[0]!.ranges ?? null;
  const toggleRange = (preset: Range[], on: boolean) => {
    const next = on ? tidy([...(ranges ?? []), ...preset]) : without(ranges ?? [], preset);
    set({ ranges: writeRanges(next) });
  };

  return (
    <Section id="get" title="get it" about="your browser builds the font locally.">
      <form class="font" onSubmit={(event) => event.preventDefault()}>
        <div class="steps">
          <Step wide title="format">
            <fieldset class="formats">
              <legend class="sr">format</legend>
              {FORMATS.map(({ format, where, about }) => (
                <label class="format" key={format} data-usual={format === DEFAULTS.format || undefined}>
                  <input
                    type="radio"
                    name="format"
                    aria-label={`${format}, ${where}`}
                    aria-describedby={`about-${format}`}
                    checked={settings.format === format}
                    onChange={() => set({ format })}
                  />
                  <Pix text={format} />
                  <span>{where}<small id={`about-${format}`}>{about}</small></span>
                  {format === DEFAULTS.format && <Usual />}
                </label>
              ))}
            </fieldset>
          </Step>
          {choices.weight && (
            <Step title="weight">
              <fieldset class="options">
                <legend class="sr">weight</legend>
                <Option type="radio" name="weight" label="regular" about="original weight." checked={weight === "regular"} onChange={() => set({ weight: "regular" })}>
                  <Print silent content={WORD} scale={1} />
                </Option>
                <Option type="radio" name="weight" label="bold" about="thicker vertical strokes." checked={weight === "bold"} onChange={() => set({ weight: "bold" })}>
                  <Print silent content={WORD} scale={1} lookup={looks.bold} />
                </Option>
                <Option
                  type="radio"
                  name="weight"
                  label="both"
                  usual
                  about={`one file per weight, zipped.${settings.format === "ttf" ? " choose ttc for a single file." : ""}`}
                  checked={weight === "both"}
                  onChange={() => set({ weight: "both" })}
                >
                  <span class="pair">
                    <Print silent content={WORD} scale={1} />
                    <Print silent content={WORD} scale={1} lookup={looks.bold} />
                  </span>
                </Option>
              </fieldset>
            </Step>
          )}
          {choices.ligatures && (
            <Step title="ligatures" about="display operators like -> as a single symbol.">
              <fieldset class="options">
                <legend class="sr">ligatures</legend>
                <Option type="checkbox" label="ligatures" usual about="requires app support." checked={settings.ligatures} onChange={(ligatures) => set({ ligatures })}>
                  <Print silent content={OPERATORS} scale={1} ligatures={settings.ligatures ? looks.ligatures : undefined} />
                </Option>
              </fieldset>
            </Step>
          )}
          {choices.scale && (
            <Step title="size" about={settings.format === "flf" ? "how big the letters in a banner are." : "use this exact size in your terminal."}>
              <fieldset class="options">
                <legend class="sr">size</legend>
                {SCALES.map((scale) => (
                  <Option
                    key={scale}
                    type="radio"
                    name="scale"
                    label={settings.format === "flf" ? `${scale}x` : `${scale * LINE} px`}
                    usual={scale === DEFAULTS.scale || undefined}
                    about={aboutSize(settings.format, scale)}
                    checked={settings.scale === scale}
                    onChange={() => set({ scale })}
                  >
                    <Print silent content={WORD} scale={scale} />
                  </Option>
                ))}
              </fieldset>
            </Step>
          )}
          <Step title="variants">
            <fieldset class="options">
              <legend class="sr">variants</legend>
              <Option type="checkbox" label="none" usual about="standard glyphs." checked={!alternates.length} onChange={() => set({ alternates: [] })}>
                <Print silent content={looks.usual} scale={1} />
              </Option>
              {looks.alternates.map(({ name, sample, lookup }) => (
                <Option
                  key={name}
                  type="checkbox"
                  label={name}
                  about={VARIANTS[name]}
                  checked={alternates.includes(name)}
                  onChange={(on) => set({ alternates: on ? [...alternates, name] : alternates.filter((other) => other !== name) })}
                >
                  <Print silent content={sample} scale={1} lookup={lookup} />
                </Option>
              ))}
            </fieldset>
          </Step>
          <Step wide title="characters" about="for a smaller file, select the sets you need or enter unicode ranges below.">
            <fieldset class="options">
              <legend class="sr">characters</legend>
              <Option type="checkbox" label="everything" usual about="no range filter." checked={!settings.ranges.trim()} onChange={(all) => set({ ranges: all ? "" : writeRanges(PRESETS[0]![1]) })}>
                <Print silent content={SHOWN.everything} scale={1} />
              </Option>
              {PRESETS.map(([name, preset, sample, about]) => (
                <Option
                  key={name}
                  type="checkbox"
                  label={name}
                  about={about}
                  checked={!!ranges && covers(ranges, preset)}
                  onChange={(on) => toggleRange(preset, on)}
                >
                  <Print silent content={markup(sample)} scale={1} />
                </Option>
              ))}
            </fieldset>
            <div class="extra">
              <fieldset class="options">
                <legend class="sr">pictures</legend>
                <Option type="checkbox" label="emoji" usual about="match the text color." checked={settings.emoji} onChange={(emoji) => set({ emoji })}>
                  <Print silent content={SHOWN.emoji} scale={1} />
                </Option>
                <Option type="checkbox" label="icons" usual about="includes powerline symbols." checked={settings.icons} onChange={(icons) => set({ icons })}>
                  <Print silent content={SHOWN.icons} scale={1} />
                </Option>
              </fieldset>
              <label class="field">
                <span>ranges</span>
                <input
                  value={settings.ranges}
                  placeholder="everything, or 0020-007E, 2500-257F"
                  spellcheck={false}
                  autocomplete="off"
                  aria-invalid={!!problem}
                  onInput={(event) => set({ ranges: event.currentTarget.value })}
                />
              </label>
            </div>
            {!!making.drawn.length && <Drawings making={making} onPick={onPick} />}
          </Step>
        </div>
        <Download making={making} />
      </form>
    </Section>
  );
}

interface StepProps {
  title: string;
  about?: string;
  /** Takes a whole row. */
  wide?: boolean;
  children: ComponentChildren;
}

function Step({ title, about, wide, children }: StepProps) {
  return (
    <div class={wide ? "step wide" : "step"}>
      <div class="heading">
        <h3><Pix text={title} /></h3>
        {about && <p>{about}</p>}
      </div>
      {children}
    </div>
  );
}
