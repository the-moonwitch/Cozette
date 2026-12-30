import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "preact/hooks";
import { BigGlyph, SmallGlyph } from "./BigGlyph.tsx";
import { Copy } from "./controls.tsx";
import { useFont } from "./font.ts";
import { ASCENT, CELL, character, hex, LINE } from "./glyph.ts";
import { ink, narrowerThan, pixelSize, type Raster, usePaint } from "./pixels.ts";
import { Pix } from "./Pix.tsx";
import { link, replaceRoute, useRoute } from "./route.ts";
import { type Entry, search, type Section, sections } from "./search.ts";
import { pointAt, reveal, Stage } from "./Stage.tsx";
import { layout } from "./text.ts";

const TILE = 40;
const HEADER = 34;

interface Shelf extends Section {
  /** Index of the first entry among all entries. */
  first: number;
  top: number;
}

/** Stacks sections on top of each other and finds things in them. */
class Shelves {
  readonly shelves: Shelf[] = [];
  readonly entries: Entry[] = [];
  readonly height: number;

  constructor(
    found: Section[],
    readonly columns: number,
  ) {
    let top = 0;
    for (const section of found) {
      this.shelves.push({ ...section, first: this.entries.length, top });
      // Spreading thousands of entries into push would overflow the stack in some browsers.
      for (const entry of section.entries) this.entries.push(entry);
      top += HEADER + Math.ceil(section.entries.length / columns) * TILE;
    }
    this.height = top + TILE / 2;
  }

  shelfAt(y: number): Shelf | undefined {
    return this.shelves.findLast(({ top }) => top <= y);
  }

  place(index: number): [x: number, y: number] {
    const shelf = this.shelves.findLast(({ first }) => first <= index)!;
    const at = index - shelf.first;
    return [
      (at % this.columns) * TILE,
      shelf.top + HEADER + Math.floor(at / this.columns) * TILE,
    ];
  }

  /** The entry drawn at a point, or the closest one in its row when `loose`. */
  at(x: number, y: number, loose = false): number | undefined {
    const shelf = this.shelfAt(Math.max(0, y));
    if (!shelf) return undefined;
    let column = Math.floor(x / TILE);
    let row = Math.floor((y - shelf.top - HEADER) / TILE);
    if (loose) {
      row = Math.max(0, row);
      column = Math.min(column, this.columns - 1);
    }
    if (row < 0 || column < 0 || column >= this.columns) return undefined;
    const at = row * this.columns + column;
    const last = shelf.entries.length - 1;
    return at > last && !loose ? undefined : shelf.first + Math.min(at, last);
  }
}

const describe = ({ info, variant }: Entry) =>
  `${info.name.toLowerCase() || "unnamed"}, U+${hex(info.codepoint)}${variant ? `, ${variant}` : ""}`;

export function Browser() {
  const font = useFont();
  const route = useRoute();
  const paint = usePaint();
  const all = useMemo(() => sections(font), [font]);
  const everything = useMemo(() => all.flatMap(({ entries }) => entries), [all]);
  const { query } = route;

  const scroller = useRef<HTMLDivElement>(null);
  const [columns, setColumns] = useState(1);
  const [block, setBlock] = useState("");
  useLayoutEffect(() => {
    const measure = () =>
      setColumns(Math.max(1, Math.floor(scroller.current!.clientWidth / pixelSize() / TILE)));
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(scroller.current!);
    return () => observer.disconnect();
  }, [paint]);

  const shelves = useMemo(() => {
    if (!query.trim()) return new Shelves(all, columns);
    const entries = search(everything, query);
    const title = `${entries.length.toLocaleString("en")} ${entries.length === 1 ? "match" : "matches"}`;
    return new Shelves(entries.length ? [{ title, id: "found", entries }] : [], columns);
  }, [all, everything, query, columns]);

  const { entries } = shelves;
  const routed = entries.findIndex(
    ({ info, variant }) => info.codepoint === route.codepoint && variant === route.variant,
  );
  // Until something is picked, a wide window still has a glyph to show off.
  const active = routed >= 0 ? routed : query.trim() ? 0 : Math.max(0, entries.findIndex(({ info }) => info.codepoint === 0x26));
  const entry = entries[active];

  const pick = (index: number) => {
    const next = entries[Math.max(0, Math.min(entries.length - 1, index))];
    if (!next) return;
    replaceRoute({ view: "glyphs", variant: next.variant, codepoint: next.info.codepoint, query });
  };

  useEffect(() => {
    if (routed < 0) {
      if (query.trim()) scroller.current!.scrollTop = 0;
      return;
    }
    const box = scroller.current!;
    const [x, y] = shelves.place(routed);
    const middle = y * pixelSize() - box.clientHeight / 2;
    // Steps with the arrow keys scroll a little. Anything further away deserves a good view.
    if (Math.abs(middle - box.scrollTop) > box.clientHeight / 2 + 3 * TILE) box.scrollTop = middle;
    else reveal(box, x, y, TILE, TILE, TILE);
  }, [routed, shelves]);

  const titles = useMemo(
    () => new Map(shelves.shelves.map(({ id, title, entries: { length } }) => {
      const count = query.trim() ? "" : `  ${length}`;
      const name = title.toLowerCase();
      return [id, { placed: layout(font, name + count).placed, name: name.length }];
    })),
    [font, shelves],
  );

  const draw = (raster: Raster, _: number, top: number) => {
    for (const shelf of shelves.shelves) {
      const y = shelf.top - top;
      const rows = Math.ceil(shelf.entries.length / columns);
      if (y > raster.height || y + HEADER + rows * TILE < 0) continue;
      const title = titles.get(shelf.id)!;
      for (const { codepoint, column } of title.placed) {
        const glyph = font.glyphs.get(codepoint)?.glyph;
        const color = ink(column < title.name ? "lamp" : "dim");
        if (glyph) raster.glyph(glyph, 6 + column * CELL, y + HEADER - LINE - 5, color);
      }
      const from = Math.max(0, Math.floor((-y - HEADER) / TILE));
      const to = Math.min(rows, Math.ceil((raster.height - y - HEADER) / TILE));
      for (let at = from * columns; at < Math.min(to * columns, shelf.entries.length); at++) {
        const { glyph } = shelf.entries[at]!.info;
        const x = (at % columns) * TILE;
        const tileTop = y + HEADER + Math.floor(at / columns) * TILE;
        const chosen = shelf.first + at === active;
        raster.rect(x + 1, tileTop + 1, TILE - 2, TILE - 2, ink(chosen ? "select" : "screen"));
        const left = x + (TILE - 2 * glyph.advance) / 2;
        const color = ink("ink");
        if (glyph.rows.length) raster.glyph(glyph, left, tileTop + (TILE - 2 * LINE) / 2, color, 2);
        // Blank glyphs get a dot so they don't look like something failed to load.
        else raster.rect(x + TILE / 2 - 1, tileTop + TILE / 2 - 1, 2, 2, ink("faint"));
      }
    }
    const shown = shelves.shelfAt(top + HEADER)?.id ?? "";
    if (shown !== block) queueMicrotask(() => setBlock(shown));
  };

  const keyDown = (event: KeyboardEvent) => {
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    const [x, y] = shelves.place(active);
    const page = Math.max(1, Math.floor(scroller.current!.clientHeight / pixelSize() / TILE) - 1);
    const vertical = (rows: number) => {
      const start = shelves.shelves.findLast(({ first }) => first <= active)!;
      const here = Math.floor((active - start.first) / columns);
      const count = Math.ceil(start.entries.length / columns);
      // Headers are shorter than a row, so stepping across one needs its height added.
      const crosses = here + rows < 0 ? -HEADER : here + rows >= count ? HEADER : 0;
      return shelves.at(x + TILE / 2, y + TILE / 2 + rows * TILE + crosses, true) ?? active;
    };
    const moves: Record<string, () => number> = {
      ArrowLeft: () => active - 1,
      ArrowRight: () => active + 1,
      ArrowUp: () => vertical(-1),
      ArrowDown: () => vertical(1),
      PageUp: () => vertical(-page),
      PageDown: () => vertical(page),
      Home: () => 0,
      End: () => entries.length - 1,
    };
    const move = moves[event.key];
    if (!move) return;
    event.preventDefault();
    pick(move());
  };

  const jump = (id: string) => {
    const shelf = shelves.shelves.find((other) => other.id === id);
    if (shelf) scroller.current!.scrollTop = shelf.top * pixelSize();
  };

  const [x, y] = entry ? shelves.place(active) : [0, 0];
  const unit = pixelSize();

  return (
    <div class="browser">
      <div class="bar">
        <h1><Pix text="glyphs" scale={3} /></h1>
        <label class="field grow">
          <Pix text="search" />
          <input
            type="search"
            value={query}
            placeholder="moon, 263E, or paste a character"
            spellcheck={false}
            autocapitalize="off"
            onInput={(event) =>
              replaceRoute({ view: "glyphs", query: event.currentTarget.value })
            }
          />
        </label>
        <label class="field">
          <Pix text="block" />
          <select
            value={block}
            disabled={!!query.trim()}
            onChange={(event) => jump(event.currentTarget.value)}
          >
            {!!query.trim() && <option value="found">search results</option>}
            {all.map(({ id, title, entries: { length } }) => (
              <option key={id} value={id}>{`${title.toLowerCase()} (${length})`}</option>
            ))}
          </select>
        </label>
      </div>
      <p class="sr" role="status">
        {query.trim() ? `${entries.length} glyphs found` : `${entries.length} glyphs`}
      </p>
      <div class="split">
        <div class="shelves">
          <Stage
            scroller={scroller}
            width={columns * TILE}
            height={shelves.height}
            draw={draw}
            role="listbox"
            tabIndex={0}
            aria-label="glyphs"
            aria-activedescendant={entry && "active-glyph"}
            onKeyDown={keyDown}
            onClick={(event) => {
              const index = shelves.at(...pointAt(scroller.current!, event));
              if (index !== undefined) pick(index);
            }}
          >
            {entry && (
              <div
                id="active-glyph"
                class="tile"
                role="option"
                aria-selected="true"
                aria-setsize={entries.length}
                aria-posinset={active + 1}
                aria-label={describe(entry)}
                style={{
                  left: `${x * unit}px`,
                  top: `${y * unit}px`,
                  width: `${TILE * unit}px`,
                  height: `${TILE * unit}px`,
                }}
              />
            )}
          </Stage>
          {!entry && (
            <p class="nothing">
              nothing called that. is Cozette missing something you need?{" "}
              <a href="https://github.com/the-moonwitch/Cozette/issues/new">ask for it</a>.
            </p>
          )}
        </div>
        {entry && (
          <Detail
            entry={entry}
            picked={routed >= 0}
            onClose={() => replaceRoute({ view: "glyphs", query })}
          />
        )}
      </div>
    </div>
  );
}

interface DetailProps {
  entry: Entry;
  /** False for the glyph that's only shown because nothing was picked yet. */
  picked: boolean;
  onClose(): void;
}

function Detail({ entry, picked, onClose }: DetailProps) {
  const { info, variant } = entry;
  const { glyph, codepoint } = info;
  const symbol = character(codepoint);
  const cells = info.cells === null ? "" : `, ${info.cells} ${info.cells === 1 ? "cell" : "cells"}`;
  const label = `${describe(entry)}, drawn large on a pixel grid. ${size(entry)}`;
  return (
    <aside class="detail" data-picked={picked || undefined} aria-label="glyph details">
      <button type="button" class="button close" onClick={onClose}>
        <Pix text="close" />
      </button>
      <BigGlyph glyph={glyph} pitch={narrowerThan(40) ? (glyph.advance > 6 ? 10 : 14) : glyph.advance > 6 ? 15 : 20} label={label} />
      <div class="facts">
        <h2>{info.name.toLowerCase() || "no name"}</h2>
        <div class="sizes">
          {[1, 2, 3].map((scale) => <SmallGlyph key={scale} glyph={glyph} scale={scale} />)}
        </div>
        <dl>
          <div><dt>codepoint</dt><dd>U+{hex(codepoint)}</dd></div>
          <div><dt>block</dt><dd>{info.block.toLowerCase()}</dd></div>
          <div><dt>width</dt><dd>{glyph.advance} px{cells}</dd></div>
          {variant && <div><dt>variant</dt><dd>{variant}</dd></div>}
        </dl>
        <div class="buttons">
          <Copy text={symbol ?? ""} label="copy" disabled={!symbol} />
          <a class="button" href={link({ view: "edit", variant, codepoint })}>
            <Pix text="edit" />
          </a>
        </div>
      </div>
    </aside>
  );
}

function size({ info: { glyph } }: Entry): string {
  if (!glyph.rows.length) return `${glyph.advance} pixels wide and blank.`;
  const over = [
    glyph.left < 0 && "left",
    glyph.left + glyph.width > glyph.advance && "right",
  ].filter(Boolean);
  const overhang = over.length ? `, hanging out on the ${over.join(" and ")}` : "";
  const above = glyph.top < ASCENT ? "" : ", taller than the line";
  return `${glyph.advance} pixels wide${overhang}${above}.`;
}
