import { useMemo, useState } from "preact/hooks";
import type { Edit, Format, Recipe } from "../builder.ts";
import { Copy, save, sizeOf } from "./controls.tsx";
import { useFont } from "./font.ts";
import { LINE } from "./glyph.ts";
import { Pix } from "./Pix.tsx";
import { Print } from "./Print.tsx";
import { emptyRange, writeRanges } from "./ranges.ts";
import { type Making, message } from "./recipe.ts";
import { SHOWN } from "./samples.ts";
import { markup } from "./text.ts";
import { zip } from "./zip.ts";

/** What to do with the file. */
const NEXT: Record<Format, string> = {
  otb: "copy the font to ~/.local/share/fonts/ and set your terminal’s font size to ",
  ttf: "open each font file and choose install.",
  ttc: "open the collection to install both weights.",
  otf: "open each font file and choose install.",
  psf: "load it with setfont.",
  bdf: "add its folder to your x11 font path.",
  woff2: "load it with @font-face.",
  flf: "run figlet -C utf8 -f with the path to the font.",
};

const PACKAGES: [system: string, command: string][] = [
  ["arch", "yay -S cozette-otb"],
  ["void", "sudo xbps-install font-cozette"],
  ["freebsd", "pkg install cozette"],
];

/** How a build went, and what it was of. The settings can change while it runs. */
interface Outcome {
  recipes: Recipe[];
  edits: Edit[];
  error?: string;
  saved?: string;
}

/** What the font looks like, and the ways to get it. */
export function Download({ making }: { making: Making }) {
  const font = useFont();
  const { settings, set, recipes, problem, suggested, released, edits, usable, characters, counted, faces } = making;
  const [building, setBuilding] = useState(false);
  const [outcome, setOutcome] = useState<Outcome | null>(null);
  const current = outcome?.recipes === recipes && outcome.edits === edits ? outcome : null;

  const zipped = recipes.length > 1;
  const sample = useMemo(() => {
    if ([...SHOWN.style.text].some((c) => c !== " " && characters.has(c.codePointAt(0)!))) return SHOWN.style;
    const drawable = [...characters].filter((codepoint) => font.glyphs.get(codepoint)?.glyph.rows.length);
    return markup(String.fromCodePoint(...drawable.slice(0, 15)));
  }, [font, characters]);

  const build = async () => {
    setBuilding(true);
    setOutcome(null);
    try {
      const files = await Promise.all(recipes.map((recipe) => font.build(recipe, edits)));
      let { fileName, bytes } = files[0]!;
      if (zipped) {
        fileName = `${fileName.replace(/\.(\w+)$/, "-$1")}.zip`;
        bytes = zip(files.map((file) => ({ path: file.fileName, content: file.bytes })));
      }
      save(fileName, bytes);
      setOutcome({ recipes, edits, saved: `saved ${fileName}, ${sizeOf(bytes.length)}.` });
    } catch (error) {
      setOutcome({ recipes, edits, error: message(error) });
    }
    setBuilding(false);
  };

  const { ranges } = recipes[0]!;
  const empty = ranges && emptyRange(font, ranges);
  const commands = problem ? [] : recipes.map((recipe) => font.command(recipe));
  const trouble = problem || current?.error || (empty && `Cozette has no glyphs in ${writeRanges([empty])}.`);

  return (
    <div class="result">
      {faces.map(({ bold, lookup, ligatures }) => (
        <Print key={bold} content={sample} scale={settings.scale} lookup={lookup} ligatures={ligatures} />
      ))}
      <label class="field">
        <span>name</span>
        <input
          value={settings.family ?? suggested}
          placeholder={released}
          spellcheck={false}
          autocomplete="off"
          onInput={(event) => set({ family: event.currentTarget.value })}
          onBlur={() => !settings.family?.trim() && set({ family: null })}
        />
      </label>
      <button type="button" class="button strong" disabled={building || !!problem} onClick={build}>
        {building ? <Pix text="building..." /> : settings.weight === "both" ? (
          <><Pix text={`download ${settings.format}, `} /><Pix text="regular + bold" /></>
        ) : <Pix text={`download ${settings.format}`} />}
      </button>
      <p>
        {counted && (
          <>
            <span data-testid="count">
              {characters.size.toLocaleString("en")} {settings.format === "psf" ? "characters" : "glyphs"}
            </span>
            .{" "}
          </>
        )}
        {zipped ? "unzip first. " : ""}{NEXT[settings.format]}{settings.format === "otb" && `${settings.scale * LINE} px.`}
      </p>
      <p role="status">{current?.saved}</p>
      {trouble ? <p class="error" role="alert">{trouble}</p> : (
        <div class="command">
          <p>build from source with these settings</p>
          {!!edits.length && !!usable.length && <p>unzip cozette-edits.zip from “save as text files” into the checkout first.</p>}
          <code>
            {commands.map((command) => (
              // Lines may break between words, but not after the dashes of an option.
              <span key={command}>{command.split(" ").flatMap((word) => [" ", <b>{word}</b>]).slice(1)}</span>
            ))}
          </code>
          <Copy text={commands.join("\n")} label="copy" />
        </div>
      )}
      {settings.format === "otb" && (
        <div class="packages">
          <p>install the standard release instead</p>
          <dl>
            {PACKAGES.map(([system, command]) => (
              <div key={system}><dt>{system}</dt><dd><code>{command}</code></dd></div>
            ))}
          </dl>
        </div>
      )}
    </div>
  );
}
