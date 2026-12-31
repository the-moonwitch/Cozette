import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "preact/hooks";
import type { Glyph } from "../builder.ts";
import { fade } from "./dither.ts";
import { sameplace, type Place } from "./edits.ts";
import { useFont } from "./font.ts";
import { hex, LINE } from "./glyph.ts";
import { type Ink, ink, pixelSize, Raster, usePaint } from "./pixels.ts";
import { Pix } from "./Pix.tsx";
import { type Entry, search, sections } from "./search.ts";
import { SmallGlyph } from "./SmallGlyph.tsx";
import { pointAt, reveal, Stage } from "./Stage.tsx";
import { FADE, ROW, SLOT, tagWidth, Wall } from "./wall.ts";

interface Props {
  picked: Place;
  onPick(place: Place): void;
  /** What a glyph looks like in the font that's being made, and whether it's in there. */
  look(entry: Entry): { glyph: Glyph; ink: Ink };
}

const placeOf = ({ info, variant }: Entry): Place => ({ variant, codepoint: info.codepoint });

const describe = ({ info, variant }: Entry) =>
  `${info.name.toLowerCase() || "no name"}, U+${hex(info.codepoint)}${variant ? `, ${variant}` : ""}`;

/** The whole font at its real size. */
export function GlyphWall({ picked, onPick, look }: Props) {
  const font = useFont();
  const paint = usePaint();
  const all = useMemo(() => sections(font), [font]);
  const everything = useMemo(() => all.flatMap(({ entries }) => entries), [all]);
  const [query, setQuery] = useState("");
  const found = useMemo(() => (query.trim() ? search(everything, query) : null), [everything, query]);

  const scroller = useRef<HTMLDivElement>(null);
  const [columns, setColumns] = useState(0);
  const [hovered, hover] = useState<{ index: number; x: number; y: number } | null>(null);
  useLayoutEffect(() => {
    const measure = () =>
      setColumns(Math.max(24, Math.floor(scroller.current!.clientWidth / pixelSize() / SLOT)));
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(scroller.current!);
    return () => observer.disconnect();
  }, [paint]);

  const wall = useMemo(() => new Wall(all, columns || 24), [all, columns]);
  const active = Math.max(0, wall.spots.findIndex(({ entry }) => sameplace(placeOf(entry), picked)));
  const spot = wall.spots[active]!;

  // Thousands of glyphs take a moment to draw, so scrolling and hovering reuse this.
  const picture = useMemo(() => {
    const raster = new Raster(wall.width, wall.rows * ROW);
    if (!columns) return raster;
    const matches = found && new Set(found);
    for (const { title, x, row } of wall.tags) {
      const color = ink("select");
      const width = tagWidth(title) - FADE;
      raster.rect(x, row * ROW, width, LINE, color);
      fade(raster, x + width, row * ROW, FADE, LINE, color);
      [...title].forEach((character, index) => {
        const glyph = font.glyphs.get(character.codePointAt(0)!)?.glyph;
        if (glyph) raster.glyph(glyph, x + 3 + index * 6, row * ROW, ink(found ? "faint" : "accent"));
      });
    }
    for (const { entry, x, row, width } of wall.spots) {
      const shown = look(entry);
      const lit = matches?.has(entry);
      if (lit) raster.rect(x, row * ROW, width, ROW, ink("select"));
      draw(raster, shown.glyph, x, row * ROW, width, ink(!matches || lit ? shown.ink : "faint"));
    }
    return raster;
  }, [font, wall, columns, look, found, paint]);

  useEffect(() => {
    reveal(scroller.current!, spot.x, spot.row * ROW, spot.width, ROW, 3 * ROW);
  }, [active, wall]);

  const pick = (index: number) => {
    const next = wall.spots[Math.max(0, Math.min(wall.spots.length - 1, index))];
    if (next) onPick(placeOf(next.entry));
  };

  const type = (text: string) => {
    setQuery(text);
    const first = text.trim() ? search(everything, text)[0] : undefined;
    if (first) onPick(placeOf(first));
  };

  /** Goes through the matches, in the order of how good they are. */
  const next = (by: number) => {
    if (!found?.length) return;
    const at = found.findIndex((entry) => sameplace(placeOf(entry), picked));
    onPick(placeOf(found[(at + by + found.length) % found.length]!));
  };

  const keyDown = (event: KeyboardEvent) => {
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    const page = Math.max(1, Math.floor(scroller.current!.clientHeight / pixelSize() / ROW) - 1);
    const moves: Record<string, () => number> = {
      ArrowLeft: () => active - 1,
      ArrowRight: () => active + 1,
      ArrowUp: () => wall.step(active, -1),
      ArrowDown: () => wall.step(active, 1),
      PageUp: () => wall.step(active, -page),
      PageDown: () => wall.step(active, page),
      Home: () => 0,
      End: () => wall.spots.length - 1,
    };
    const move = moves[event.key];
    if (!move) return;
    event.preventDefault();
    pick(move());
  };

  const unit = pixelSize();
  const under = hovered && wall.spots[hovered.index];

  return (
    <section class="pane wall" aria-labelledby="glyphs">
      <div class="head">
        <h2 id="glyphs"><Pix text={`${font.glyphs.size.toLocaleString("en")} glyphs`} /></h2>
        <label class="search">
          <span class="sr">search</span>
          <input
            type="search"
            value={query}
            placeholder="search: moon, 263E, or paste a character"
            spellcheck={false}
            autocapitalize="off"
            onInput={(event) => type(event.currentTarget.value)}
            onKeyDown={(event) => {
              if (event.key !== "Enter") return;
              event.preventDefault();
              next(event.shiftKey ? -1 : 1);
            }}
          />
        </label>
        <p role="status">
          {found && (found.length ? (
            `${found.length.toLocaleString("en")} ${found.length === 1 ? "match" : "matches"}`
          ) : (
            <>no matches. <a href="https://github.com/the-moonwitch/Cozette/issues/new">ask for it</a></>
          ))}
        </p>
      </div>
      <div class="fill">
        <Stage
          scroller={scroller}
          width={wall.width}
          height={wall.rows * ROW}
          draw={(raster, _, top) => {
            raster.copy(picture, top);
            const [x, y] = [spot.x, spot.row * ROW - top];
            raster.rect(x - 1, y - 1, spot.width + 1, ROW + 1, ink("lamp"));
            draw(raster, look(spot.entry).glyph, x, y, spot.width, ink("screen"));
          }}
          role="listbox"
          tabIndex={0}
          aria-label="all glyphs"
          aria-activedescendant="picked"
          onKeyDown={keyDown}
          onClick={(event) => {
            const index = wall.at(...pointAt(scroller.current!, event));
            if (index !== undefined) pick(index);
          }}
          onPointerMove={(event: PointerEvent) => {
            const index = event.pointerType === "mouse" ? wall.at(...pointAt(scroller.current!, event)) : undefined;
            if (index === hovered?.index) return;
            const edge = scroller.current!.getBoundingClientRect();
            hover(index === undefined ? null : { index, x: event.clientX - edge.left, y: event.clientY - edge.top });
          }}
          onPointerLeave={() => hover(null)}
        >
          <div
            id="picked"
            class="picked"
            role="option"
            aria-selected="true"
            aria-setsize={wall.spots.length}
            aria-posinset={active + 1}
            aria-label={describe(spot.entry)}
            style={{
              left: `${spot.x * unit}px`,
              top: `${spot.row * ROW * unit}px`,
              width: `${spot.width * unit}px`,
              height: `${ROW * unit}px`,
            }}
          />
        </Stage>
        {hovered && under && (
          <div
            class="loupe"
            aria-hidden="true"
            style={{
              [hovered.x > scroller.current!.clientWidth / 2 ? "right" : "left"]:
                `${hovered.x > scroller.current!.clientWidth / 2 ? scroller.current!.clientWidth - hovered.x + 14 : hovered.x + 14}px`,
              [hovered.y > scroller.current!.clientHeight / 2 ? "bottom" : "top"]:
                `${hovered.y > scroller.current!.clientHeight / 2 ? scroller.current!.clientHeight - hovered.y + 14 : hovered.y + 14}px`,
            }}
          >
            <SmallGlyph glyph={look(under.entry).glyph} scale={4} />
            <span>
              <Pix text={`U+${hex(under.entry.info.codepoint)}`} />
              {under.entry.info.name.toLowerCase() || "no name"}
            </span>
          </div>
        )}
      </div>
    </section>
  );
}

function draw(raster: Raster, glyph: Glyph, x: number, y: number, width: number, color: number) {
  if (!glyph.rows.length) {
    // Blank glyphs get a dot so they don't look like something failed to load.
    raster.rect(x + (width >> 1) - 1, y + 6, 1, 1, ink("faint"));
    return;
  }
  // Combining marks don't have a cell to sit in, so they go in the middle.
  const left = glyph.advance ? x : x + ((width - glyph.width) >> 1) - glyph.left;
  raster.glyph(glyph, left, y, color);
}
