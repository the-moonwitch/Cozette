import { save, Toggle } from "./controls.tsx";
import { type Place, sourceOf } from "./edits.ts";
import { useFont } from "./font.ts";
import { hex } from "./glyph.ts";
import { Pix } from "./Pix.tsx";
import type { Making } from "./recipe.ts";
import { REPO } from "./repo.ts";
import { SmallGlyph } from "./SmallGlyph.tsx";
import { zip } from "./zip.ts";

/** Every drawing, and whether they go into the font. */
export function Drawings({ making, onPick }: { making: Making; onPick(place: Place): void }) {
  const font = useFont();
  const { settings, set, drawn, usable } = making;
  const yours = drawn.length === 1 ? "your drawing" : `your ${drawn.length} drawings`;
  return (
    <div class="drawn">
      {usable.length ? (
        <Toggle
          label={usable.length === drawn.length ? `with ${yours}` : `with ${usable.length} of ${yours}`}
          usual
          checked={settings.edits}
          onChange={(edits) => set({ edits })}
        />
      ) : <span>these settings don't use {yours}.</span>}
      <ul aria-label="your drawings">
        {drawn.map((edit) => {
          const { variant, codepoint, glyph } = edit;
          const used = usable.includes(edit);
          return (
            <li key={`${variant}/${codepoint}`}>
              <button
                type="button"
                class={used ? "button" : "button hint"}
                aria-label={`U+${hex(codepoint)}${variant ? `, ${variant}` : ""}${used ? "" : ", not used"}`}
                title={used ? undefined : "not used with these settings"}
                onClick={() => onPick({ variant, codepoint })}
              >
                <SmallGlyph glyph={glyph} scale={1} />
              </button>
            </li>
          );
        })}
      </ul>
      <button
        type="button"
        class="button"
        onClick={() =>
          save("cozette-edits.zip", zip(drawn.map((edit) => ({
            path: sourceOf(font, edit)!.path,
            content: font.draw(edit.glyph),
          }))))
        }
      >
        <Pix text="save as text files" />
      </button>
      <a href={`${REPO}/blob/main/CONTRIBUTING.md`}>send them in</a>
    </div>
  );
}
