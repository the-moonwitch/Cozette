import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "preact/hooks";
import { BOLD, type Cozette, type Glyph } from "../builder.ts";
import { Alternates, Toggle } from "./controls.tsx";
import { glyphAt, sameplace, type Place } from "./edits.ts";
import { useFont } from "./font.ts";
import { CELL, embolden, hex } from "./glyph.ts";
import { type Ink, ink, pixelSize, Raster, usePaint } from "./pixels.ts";
import { Pix } from "./Pix.tsx";
import type { Making } from "./recipe.ts";
import { type Entry, search, sections } from "./search.ts";
import { SmallGlyph } from "./SmallGlyph.tsx";
import { pointAt } from "./Stage.tsx";
import { ROW, SLOT, Wall } from "./wall.ts";

interface Props {
  picked: Place;
  onPick(place: Place): void;
  making: Making;
}

/** How the wall shows the glyphs. The font that's being made has its own settings for this. */
interface Look {
  bold: boolean;
  alternates: string[];
}

const placeOf = ({ info, variant }: Entry): Place => ({ variant, codepoint: info.codepoint });

const describe = ({ info, variant }: Entry) =>
  `${info.name.toLowerCase() || "no name"}, U+${hex(info.codepoint)}${variant ? `, ${variant}` : ""}`;

/** The variants to take glyphs from, best one first. */
const variantsOf = ({ bold, alternates }: Look) => [...alternates.toReversed(), ...(bold ? [BOLD] : [])];

/** The drawing a font with this look has for a character. */
function drawingFor(font: Cozette, look: Look, entry: Entry): Entry {
  for (const variant of variantsOf(look)) {
    const info = font.variants.get(variant)?.get(entry.info.codepoint);
    if (info) return { info, variant };
  }
  return entry;
}

/** The whole font at its real size. */
export function GlyphWall({ picked, onPick, making: { drawn, characters } }: Props) {
  const font = useFont();
  const paint = usePaint();
  const [look, setLook] = useState<Look>({ bold: false, alternates: [] });
  const all = useMemo(() => {
    const variants = variantsOf(look);
    return sections(font)
      // The variants that are on are already up in the other groups.
      .filter(({ entries }) => !variants.includes(entries[0]!.variant ?? ""))
      .map(({ title, entries }) => ({
        title,
        entries: entries.map((entry) => (entry.variant === null ? drawingFor(font, look, entry) : entry)),
      }));
  }, [font, look]);
  const everything = useMemo(() => all.flatMap(({ entries }) => entries), [all]);
  const [query, setQuery] = useState("");
  const found = useMemo(() => (query.trim() ? search(everything, query) : null), [everything, query]);

  const box = useRef<HTMLDivElement>(null);
  const map = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const chosen = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  const [hovered, hover] = useState<{ index: number; x: number; y: number; left: boolean; up: boolean } | null>(null);
  useLayoutEffect(() => {
    const measure = () => setWidth(Math.floor(box.current!.clientWidth / pixelSize()));
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(box.current!);
    return () => observer.disconnect();
  }, [paint]);

  const wall = useMemo(() => {
    const longest = Math.max(...all.map(({ title }) => title.length));
    const matches = found?.length ? new Set(found) : null;
    const shown = matches
      ? all
          .map(({ title, entries }) => ({ title, entries: entries.filter((entry) => matches.has(entry)) }))
          .filter(({ entries }) => entries.length)
      : all;
    // Phones have no room for a margin.
    return new Wall(shown, width, width < 480 ? 0 : longest * CELL + 2 * SLOT);
  }, [all, found, width]);
  // Links and the drawings in the font's pane can pick a glyph that isn't a match.
  useLayoutEffect(() => {
    if (!found || found.some(({ info }) => info.codepoint === picked.codepoint)) return;
    setQuery("");
    hover(null);
  }, [picked.codepoint]);
  const active = useMemo(() => {
    const exact = wall.spots.findIndex(({ entry }) => sameplace(placeOf(entry), picked));
    // A link can go to a drawing that the look replaces with another one.
    const same = () => wall.spots.findIndex(({ entry }) => entry.info.codepoint === picked.codepoint);
    return Math.max(0, exact < 0 ? same() : exact);
  }, [wall, picked]);
  const spot = wall.spots[active]!;

  const glyphOf = (entry: Entry): Glyph => {
    const glyph = glyphAt(font, placeOf(entry))!;
    return look.bold && entry.variant !== BOLD ? embolden(glyph) : glyph;
  };

  // Thousands of glyphs take a moment to draw, so picking and hovering leave this alone.
  useLayoutEffect(() => {
    if (!width) return;
    const raster = new Raster(wall.width, wall.height);
    for (const { title, y } of wall.groups) {
      [...title].forEach((character, index) => {
        const glyph = font.glyphs.get(character.codePointAt(0)!)?.glyph;
        if (glyph) raster.glyph(glyph, index * CELL, y, ink("accent"));
      });
    }
    const edited = (entry: Entry) => drawn.some((edit) => sameplace(edit, placeOf(entry)));
    for (const { entry, x, y, width } of wall.spots) {
      const shade: Ink = edited(entry) ? "leaf" : characters.has(entry.info.codepoint) ? "dim" : "faint";
      draw(raster, glyphOf(entry), x, y, width, ink(shade));
    }
    raster.show(canvas.current!);
  }, [font, wall, width, look, drawn, characters, paint]);

  // The matches are at the top, which can be far above what's on screen.
  useLayoutEffect(() => {
    if (found && box.current!.getBoundingClientRect().top < 0) box.current!.scrollIntoView({ behavior: "instant" });
  }, [found]);

  /** Whether the page should keep up with what's picked. The mouse only picks what's in sight. */
  const follow = useRef(false);
  useEffect(() => {
    if (follow.current) chosen.current!.scrollIntoView({ block: "nearest", behavior: "instant" });
    follow.current = false;
  }, [active]);

  const pick = (index: number) => {
    const next = wall.spots[Math.max(0, Math.min(wall.spots.length - 1, index))];
    if (next) onPick(placeOf(next.entry));
  };

  const type = (text: string) => {
    setQuery(text);
    hover(null);
    const first = text.trim() ? search(everything, text)[0] : undefined;
    if (first) onPick(placeOf(first));
  };

  /** Goes through the matches, in the order of how good they are. */
  const next = (by: number) => {
    if (!found?.length) return;
    const at = found.findIndex((entry) => sameplace(placeOf(entry), picked));
    follow.current = true;
    onPick(placeOf(found[(at + by + found.length) % found.length]!));
  };

  const change = (part: Partial<Look>) => {
    const changed = { ...look, ...part };
    setLook(changed);
    hover(null);
    const info = font.glyphs.get(picked.codepoint);
    if (info) onPick(placeOf(drawingFor(font, changed, { info, variant: null })));
  };

  const keyDown = (event: KeyboardEvent) => {
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    const page = Math.max(1, Math.floor(innerHeight / pixelSize() / ROW / 2));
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
    follow.current = true;
    pick(move());
  };

  const unit = pixelSize();
  const under = hovered && wall.spots[hovered.index];

  return (
    <div class="wall" ref={box}>
      <div class="bar">
        <label class="search">
          <span class="sr">search</span>
          <input
            type="search"
            value={query}
            placeholder="search: moon, 263E or ☾"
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
        <fieldset class="chips">
          <legend class="sr">show the glyphs in</legend>
          <Toggle label="bold" checked={look.bold} onChange={(bold) => change({ bold })} />
          <Alternates chosen={look.alternates} onChange={(alternates) => change({ alternates })} />
        </fieldset>
      </div>
      <div
        class="map"
        ref={map}
        hidden={found?.length === 0}
        style={{ height: `${wall.height * unit}px` }}
        role="listbox"
        tabIndex={0}
        aria-label="all glyphs"
        aria-activedescendant="picked"
        onKeyDown={keyDown}
        onFocus={() => {
          // The mouse is already on what it's about to pick.
          if (map.current!.matches(":focus-visible")) chosen.current!.scrollIntoView({ block: "nearest", behavior: "instant" });
        }}
        onClick={(event) => {
          const index = wall.at(...pointAt(map.current!, event));
          if (index !== undefined) pick(index);
        }}
        onPointerMove={(event: PointerEvent) => {
          const index = event.pointerType === "mouse" ? wall.at(...pointAt(map.current!, event)) : undefined;
          if (index === hovered?.index) return;
          const edge = map.current!.getBoundingClientRect();
          hover(index === undefined ? null : {
            index,
            x: event.clientX - edge.left,
            y: event.clientY - edge.top,
            left: event.clientX > edge.left + edge.width / 2,
            up: event.clientY > innerHeight / 2,
          });
        }}
        onPointerLeave={() => hover(null)}
      >
        <canvas ref={canvas} aria-hidden="true" />
        <div
          id="picked"
          class="picked"
          ref={chosen}
          role="option"
          aria-selected="true"
          aria-setsize={wall.spots.length}
          aria-posinset={active + 1}
          aria-label={describe(spot.entry)}
          style={{
            left: `${spot.x * unit}px`,
            top: `${spot.y * unit}px`,
            width: `${spot.width * unit}px`,
            height: `${ROW * unit}px`,
          }}
        >
          <Lamp glyph={glyphOf(spot.entry)} width={spot.width} />
        </div>
        {hovered && under && (
          <div
            class="loupe"
            aria-hidden="true"
            style={{
              left: `${hovered.x}px`,
              top: `${hovered.y}px`,
              // Next to the pointer, on the side with more room.
              transform: `translate(${[hovered.left, hovered.up].map((far) => (far ? "calc(-100% - 14px)" : "14px")).join()})`,
            }}
          >
            <SmallGlyph glyph={glyphOf(under.entry)} scale={3} />
            <span>
              <Pix text={`U+${hex(under.entry.info.codepoint)}`} />
              {under.entry.info.name.toLowerCase() || "no name"}
            </span>
          </div>
        )}
      </div>
      <button type="button" class="peek" onClick={() => document.getElementById("glyph")!.scrollIntoView()}>
        <Pix text={`U+${hex(picked.codepoint)}`} />
        <span class="name">{spot.entry.info.name.toLowerCase() || "no name"}</span>
        <Pix text="edit ↑" />
      </button>
    </div>
  );
}

/** The picked glyph, lit up. */
function Lamp({ glyph, width }: { glyph: Glyph; width: number }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  usePaint();
  useLayoutEffect(() => {
    const raster = new Raster(width, ROW - 1);
    raster.rect(0, 0, width, ROW - 1, ink("lamp"));
    draw(raster, glyph, 1, 1, width, ink("screen"));
    raster.show(canvas.current!);
  });
  return <canvas ref={canvas} aria-hidden="true" />;
}

function draw(raster: Raster, glyph: Glyph, x: number, y: number, width: number, color: number) {
  if (!glyph.rows.length) {
    // Someone can erase all of a glyph. A dot shows where it was.
    raster.rect(x + (width >> 1) - 1, y + 6, 1, 1, ink("faint"));
    return;
  }
  // Combining marks don't have a cell to sit in, so they go in the middle.
  const left = glyph.advance ? x : x + ((width - glyph.width) >> 1) - glyph.left;
  raster.glyph(glyph, left, y, color);
}
