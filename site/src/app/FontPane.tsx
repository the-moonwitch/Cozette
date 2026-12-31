import { useEffect, useState } from "preact/hooks";
import type { Format } from "../builder.ts";
import { Copy, save, sizeOf, Toggle } from "./controls.tsx";
import type { Place } from "./edits.ts";
import { sourceOf } from "./edits.ts";
import { useFont } from "./font.ts";
import { hex } from "./glyph.ts";
import { Pix } from "./Pix.tsx";
import { covers, emptyRange, PRESETS, type Range, tidy, without, writeRanges } from "./ranges.ts";
import { type Making, message } from "./recipe.ts";
import { REPO } from "./repo.ts";
import { SmallGlyph } from "./SmallGlyph.tsx";
import { zip } from "./zip.ts";

const FORMATS: [kind: string, formats: [Format, string][]][] = [
  ["bitmap", [
    ["otb", "linux, bsd terminals"],
    ["bdf", "x11, font tools"],
    ["psf", "console, 512 glyphs"],
  ]],
  ["vector", [
    ["ttf", "mac, windows, vs code"],
    ["otf", "if ttf doesn't work"],
    ["woff2", "web pages"],
  ]],
];

/** The font the rest of the page shows, to change and download. */
export function FontPane({ making, onPick }: { making: Making; onPick(place: Place): void }) {
  const font = useFont();
  const { settings, set, recipe, problem, drawn, edits, characters } = making;
  const [building, setBuilding] = useState(false);
  const [outcome, setOutcome] = useState<{ error?: string; saved?: string }>({});
  const key = JSON.stringify(recipe);
  useEffect(() => setOutcome({}), [key, edits]);

  const build = async () => {
    setBuilding(true);
    setOutcome({});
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
  const empty = ranges && emptyRange(font, ranges);
  const command = problem ? "" : font.command(recipe);
  const trouble = problem || outcome.error || (empty && `Cozette has no glyphs in ${writeRanges([empty])}.`);

  return (
    <section class="pane font" aria-labelledby="font">
      <div class="head">
        <h2 id="font"><Pix text="your font" /></h2>
        <p data-testid="count">
          {characters.size.toLocaleString("en")} {settings.format === "psf" ? "characters" : "glyphs"}
        </p>
        <p role="status">{outcome.saved}</p>
        <button type="button" class="button strong" disabled={building || !!problem} onClick={build}>
          <Pix text={building ? "building..." : `download ${settings.format}`} />
        </button>
      </div>
      <form onSubmit={(event) => event.preventDefault()}>
        <fieldset class="formats">
          <legend class="sr">format</legend>
          {FORMATS.map(([kind, formats]) => (
            <div key={kind}>
              <p><Pix text={kind} /></p>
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
        </fieldset>
        <fieldset class="chips">
          <legend class="sr">style</legend>
          <Toggle label="bold" checked={settings.bold && making.boldable} disabled={!making.boldable} onChange={(bold) => set({ bold })} />
          <Toggle label="2x" checked={settings.doubled} onChange={(doubled) => set({ doubled })} />
          <Toggle label="ligatures" checked={settings.ligatures && making.joinable} disabled={!making.joinable} onChange={(ligatures) => set({ ligatures })} />
          {font.alternates.map((name) => (
            <Toggle
              key={name}
              label={name}
              checked={settings.alternates.includes(name)}
              onChange={(on) =>
                set({ alternates: on ? [...settings.alternates, name] : settings.alternates.filter((other) => other !== name) })
              }
            />
          ))}
          <Toggle label="emoji" checked={settings.emoji} onChange={(emoji) => set({ emoji })} />
          <Toggle label="icons" checked={settings.icons} onChange={(icons) => set({ icons })} />
        </fieldset>
        <fieldset class="chips">
          <legend class="sr">characters</legend>
          <Toggle label="everything" checked={!settings.ranges.trim()} onChange={(all) => set({ ranges: all ? "" : writeRanges(PRESETS[0]![1]) })} />
          {PRESETS.map(([name, preset]) => (
            <Toggle
              key={name}
              label={name}
              checked={!!ranges && covers(ranges, preset)}
              onChange={(on) => toggleRange(preset, on)}
            />
          ))}
        </fieldset>
        <div class="fields">
          <label>
            <Pix text="ranges" />
            <input
              value={settings.ranges}
              placeholder="everything, or 0020-007E, 2500-257F"
              spellcheck={false}
              autocomplete="off"
              aria-invalid={!!problem}
              onInput={(event) => set({ ranges: event.currentTarget.value })}
            />
          </label>
          <label>
            <Pix text="name" />
            <input
              value={settings.family ?? making.suggested}
              placeholder={making.released}
              spellcheck={false}
              autocomplete="off"
              onInput={(event) => set({ family: event.currentTarget.value })}
              onBlur={() => !settings.family?.trim() && set({ family: null })}
            />
          </label>
        </div>
        {!!drawn.length && (
          <div class="drawn">
            <Toggle
              label={drawn.length === 1 ? "with your drawing" : `with your ${drawn.length} drawings`}
              checked={settings.edits}
              onChange={(on) => set({ edits: on })}
            />
            <ul aria-label="your drawings">
              {drawn.map(({ variant, codepoint, glyph }) => (
                <li key={`${variant}/${codepoint}`}>
                  <button
                    type="button"
                    class="button"
                    aria-label={`U+${hex(codepoint)}${variant ? `, ${variant}` : ""}`}
                    onClick={() => onPick({ variant, codepoint })}
                  >
                    <SmallGlyph glyph={glyph} scale={1} />
                  </button>
                </li>
              ))}
            </ul>
            <button
              type="button"
              class="button"
              onClick={() =>
                save("cozette-edits.zip", zip(drawn.map((edit) => ({
                  path: sourceOf(font, edit)!.path,
                  text: font.draw(edit.glyph),
                }))))
              }
            >
              <Pix text="save as text files" />
            </button>
            <a href={`${REPO}/blob/main/CONTRIBUTING.md`}>send them in</a>
          </div>
        )}
        {trouble && <p class="error" role="alert">{trouble}</p>}
        {!trouble && (
          <div class="command">
            <code tabIndex={0}>{command}</code>
            <Copy text={command} label="copy" />
          </div>
        )}
      </form>
    </section>
  );
}
