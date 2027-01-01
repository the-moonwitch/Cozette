import { useMemo, useState } from "preact/hooks";
import type { Glyph } from "../builder.ts";
import { Copy } from "./controls.tsx";
import { change, glyphAt, type Place, sourceOf, step, stepsAt, useDocs } from "./edits.ts";
import { useFont } from "./font.ts";
import {
  CELL, character, flipAcross, flipDown, hex, inReach, MAX_WIDTH, move, roomFor, same,
} from "./glyph.ts";
import type { Making } from "./recipe.ts";
import { Pad, WIDEST } from "./Pad.tsx";
import { Pix } from "./Pix.tsx";
import { REPO } from "./repo.ts";
import { Screen } from "./Screen.tsx";
import type { Lookup, Styled } from "./text.ts";

/** One glyph, big enough to draw on. */
export function GlyphPane({ place, making }: { place: Place; making: Making }) {
  const font = useFont();
  const { kept } = useDocs();
  const source = sourceOf(font, place)!;
  const glyph = glyphAt(font, place)!;
  const original = source.glyph;
  const [note, setNote] = useState("");
  const [back, forward] = stepsAt(place);
  const symbol = character(place.codepoint);

  /** Returns false if the ink got too wide or too far away to keep. */
  const apply = (next: Glyph | null, ongoing = false) => {
    const fits = next !== null && inReach(next);
    setNote(fits ? "" : next ? "that's too far from the cell." : `ink can be at most ${MAX_WIDTH} pixels wide.`);
    if (fits) change(font, place, next, ongoing);
    return fits;
  };
  /** Moves the left edge while the ink stays where it is. */
  const slide = (by: number, ongoing = false) => {
    const moved = Math.max(glyph.advance - WIDEST, Math.min(glyph.advance, by));
    return apply({ ...move(glyph, -moved, 0), advance: glyph.advance - moved }, ongoing) ? moved : 0;
  };

  const widths = source.drawn.map((cells) => cells * CELL);
  // A few glyphs have an unusual width for a good reason, so this only speaks up about new ones.
  const odd = widths.length > 0 && !widths.includes(glyph.advance) && glyph.advance !== original.advance;
  const name = source.name.toLowerCase();
  const reaches = source.drawn.length > 1 && glyph.advance > CELL;

  return (
    <section class="glyph" aria-labelledby="glyph">
      <div class="bar">
        <h3 id="glyph"><Pix text={`U+${hex(place.codepoint)}`} /></h3>
        <p class="name">{name || "no name"}{place.variant && `, ${place.variant}`}</p>
      </div>
      <div class="bench">
        <Pad
          glyph={glyph}
          original={original}
          name={name}
          onDraw={apply}
          onResize={(advance, ongoing) => apply({ ...glyph, advance }, ongoing)}
          onSlide={slide}
          onStep={(by) => step(place, by)}
          onFlip={(down) => apply(down ? flipDown(glyph) : flipAcross(glyph))}
        />
        <div class="about">
          <Company symbol={symbol} place={place} cells={source.cells ?? 1} reaches={reaches} making={making} />
          <p>
            {source.block.toLowerCase()}<br />
            <span data-testid="width">{glyph.advance} px wide</span>
            {source.drawn.length > 0 && `, ${roomFor(source.drawn)}`}
            {reaches && <><br />ghostty shrinks it to 1 cell unless there's a space after it</>}
          </p>
          <div class="tools">
            <Tool text="undo" disabled={!back} onClick={() => step(place, -1)} />
            <Tool text="redo" disabled={!forward} onClick={() => step(place, 1)} />
            <Tool text="reset" disabled={same(glyph, original)} onClick={() => apply(original)} />
          </div>
          <div class="tools">
            <Tool text="←" label="shift left" onClick={() => apply(move(glyph, -1, 0))} />
            <Tool text="↑" label="shift up" onClick={() => apply(move(glyph, 0, 1))} />
            <Tool text="↓" label="shift down" onClick={() => apply(move(glyph, 0, -1))} />
            <Tool text="→" label="shift right" onClick={() => apply(move(glyph, 1, 0))} />
            <Tool text="↔" label="flip left to right" onClick={() => apply(flipAcross(glyph))} />
            <Tool text="↕" label="flip upside down" onClick={() => apply(flipDown(glyph))} />
          </div>
          <p class="hint">
            draw with the mouse, or <kbd>arrows</kbd> and <kbd>space</kbd>. <kbd>[</kbd> <kbd>]</kbd> change
            the width.
          </p>
          <div class="tools">
            <Copy text={symbol ?? ""} label="copy" disabled={!symbol} />
            <Copy text={font.draw(glyph)} label="as text" />
            <a class="button" href={`${REPO}/edit/main/${source.path}`}><Pix text="on github" /></a>
          </div>
          {(note || odd) && (
            <p class="error" role="alert">
              {note || `Cozette allows ${roomFor(source.drawn)} for this glyph. try ${widths.join(" or ")} px.`}
            </p>
          )}
          {!kept && (
            <p class="error" role="alert">
              this browser couldn't save your drawings. download them before you leave.
            </p>
          )}
        </div>
      </div>
    </section>
  );
}

function Tool({ text, label = text, ...rest }: { text: string; label?: string; disabled?: boolean; onClick(): void }) {
  return (
    <button type="button" class="button" aria-label={label} title={label === text ? undefined : label} {...rest}>
      <Pix silent text={text} />
    </button>
  );
}

/** Text to see the glyph in, picked for where it's likely to be used. */
function company(c: string, codepoint: number, cells: number, reaches: boolean): string {
  if (reaches) return `${c} a ${c} b ${c}\n(${c}) a${c}b`;
  if (cells === 0) return `a${c} e${c} n${c} o${c} u${c}\nA${c} E${c} N${c} O${c} U${c}`;
  if (codepoint >= 0x2500 && codepoint < 0x2600) return `${c.repeat(12)}\n${c.repeat(12)}`;
  if (/\p{N}/u.test(c)) return `0${c}0 1${c}1 ${c}${c}\n20${c}6-0${c}-1${c}`;
  if (/\p{L}/u.test(c)) return `n${c}n o${c}o H${c}H\n(${c}) ${c}, ${c}${c}.`;
  return `${c}${c}${c} a${c}b\nn ${c} n (${c})`;
}

interface CompanyProps {
  symbol: string | null;
  place: Place;
  cells: number;
  /** Whether it can use a space after it. */
  reaches: boolean;
  making: Making;
}

function Company({ symbol, place, cells, reaches, making: { face: { lookup }, settings } }: CompanyProps) {
  const font = useFont();
  const content = useMemo((): Styled => {
    const text = company(symbol ?? "\ufffd", place.codepoint, cells, reaches);
    // The glyph itself stands out from its neighbors.
    const styles = [...text].flatMap((c) =>
      Array.from({ length: c.length }, () => ({ ink: c === symbol ? "lamp" : "dim" }) as const),
    );
    return { text, styles };
  }, [symbol, place.codepoint, cells, reaches]);
  // It's here to be looked at, even if the font that's being made leaves it out.
  const look: Lookup = (codepoint) => {
    const isPlace = codepoint === place.codepoint;
    if (isPlace && (place.variant !== null || !settings.edits)) return glyphAt(font, place)!;
    return lookup(codepoint) ?? (isPlace ? glyphAt(font, place)! : (font.glyphs.get(codepoint)?.glyph ?? null));
  };
  return <Screen content={content} lookup={look} scale={1} label="next to its neighbors" />;
}
