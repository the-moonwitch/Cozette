import type { TargetedPointerEvent } from "preact";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "preact/hooks";
import { BOLD, type Glyph } from "../builder.ts";
import { SmallGlyph } from "./BigGlyph.tsx";
import { Toggle } from "./controls.tsx";
import { change, changed, close, type Doc, glyphOf, open, reopen, sourceOf, step, useDocs } from "./edits.ts";
import { Export } from "./Export.tsx";
import { useFont } from "./font.ts";
import {
  CELL, character, flipAcross, flipDown, fromPoints, has, hex, MAX_WIDTH, move, type Point, points,
  roomFor, same,
} from "./glyph.ts";
import { drawGrid, extent, type View, viewOf } from "./grid.ts";
import { lookupFor } from "./lookup.ts";
import { narrowerThan, pixelSize, Raster, usePaint } from "./pixels.ts";
import { Pix } from "./Pix.tsx";
import { link, replaceRoute, useRoute } from "./route.ts";
import { Screen } from "./Screen.tsx";
import { search, sections } from "./search.ts";
import { restyle, type Styled } from "./text.ts";

const WIDEST = 24;

export function Editor() {
  const font = useFont();
  const route = useRoute();
  const { docs, kept } = useDocs();
  const [closed, setClosed] = useState<Doc | null>(null);
  const { variant, codepoint } = route;

  const doc =
    docs.find((other) => other.codepoint === codepoint && other.variant === variant) ??
    (codepoint === null ? docs[0] : undefined);
  const missing = codepoint !== null && !sourceOf(font, { variant, codepoint });

  useEffect(() => {
    if (codepoint !== null) open(font, { variant, codepoint });
  }, [font, variant, codepoint]);

  const shut = (gone: Doc) => {
    const index = docs.indexOf(gone);
    const next = docs[index + 1] ?? docs[index - 1];
    if (gone === doc) replaceRoute({ view: "edit", ...(next && { variant: next.variant, codepoint: next.codepoint }) });
    close(gone);
    setClosed(gone.history.length > 1 ? gone : null);
  };

  const edits = useMemo(() => changed(font, docs), [font, docs]);

  return (
    <div class="editor">
      <div class="bar">
        <h1><Pix text="edit" scale={3} /></h1>
        <Opener />
      </div>
      {missing && (
        <p class="error" role="alert">Cozette has no glyph at U+{hex(codepoint)} to edit.</p>
      )}
      {!kept && (
        <p class="error" role="alert">
          this browser couldn't save your edits. download them before you leave.
        </p>
      )}
      {!!docs.length && (
        <nav class="tabs" aria-label="open glyphs">
          {docs.map((other) => {
            const name = `${character(other.codepoint) ?? ""} ${hex(other.codepoint)}`.trim();
            const edited = edits.some((edit) => edit.codepoint === other.codepoint && edit.variant === other.variant);
            return (
              <span class="tab" key={`${other.variant}/${other.codepoint}`} data-open={other === doc || undefined}>
                <a
                  href={link({ view: "edit", variant: other.variant, codepoint: other.codepoint })}
                  aria-current={other === doc ? "page" : undefined}
                >
                  <SmallGlyph glyph={glyphOf(other)} scale={2} />
                  <span>
                    <Pix text={`${hex(other.codepoint)}${edited ? " *" : ""}`} />
                    {other.variant && <span class="sr">{other.variant}</span>}
                    {edited && <span class="sr">changed</span>}
                  </span>
                </a>
                <button type="button" class="button quiet" aria-label={`close ${name}`} onClick={() => shut(other)}>
                  <Pix silent text="×" />
                </button>
              </span>
            );
          })}
        </nav>
      )}
      <p class="aside" role="status">
        {closed && (
          <>
            closed U+{hex(closed.codepoint)}.{" "}
            <button
              type="button"
              class="button"
              onClick={() => {
                reopen(closed);
                setClosed(null);
                replaceRoute({ view: "edit", variant: closed.variant, codepoint: closed.codepoint });
              }}
            >
              <Pix text="bring it back" />
            </button>
          </>
        )}
      </p>
      {doc && <Workbench key={`${doc.variant}/${doc.codepoint}`} doc={doc} docs={docs} />}
      {!doc && !missing && <Suggestions />}
      <Export edits={edits} />
    </div>
  );
}

function Opener() {
  const font = useFont();
  const everything = useMemo(() => sections(font).flatMap(({ entries }) => entries), [font]);
  const [text, setText] = useState("");
  const [lost, setLost] = useState(false);
  const submit = (event: Event) => {
    event.preventDefault();
    const found = text.trim() ? search(everything, text)[0] : undefined;
    setLost(!found);
    if (!found) return;
    location.hash = link({ view: "edit", variant: found.variant, codepoint: found.info.codepoint });
    setText("");
  };
  return (
    <form class="field" onSubmit={submit}>
      <label for="open-glyph"><Pix text="open a glyph" /></label>
      <input
        id="open-glyph"
        value={text}
        placeholder="g, 0067, or a name"
        spellcheck={false}
        autocapitalize="off"
        onInput={(event) => setText(event.currentTarget.value)}
      />
      <button type="submit" class="button"><Pix text="open" /></button>
      <span role="status">{lost && "no matches"}</span>
    </form>
  );
}

function Suggestions() {
  return (
    <div class="suggestions">
      <p>
        pick a glyph below or <a href={link({ view: "glyphs" })}>browse the whole font</a>.
        this browser keeps your edits until you close the glyph in the editor.
      </p>
      <div class="buttons">
        {[..."gGa&@7"].map((symbol) => (
          <a key={symbol} class="button big" href={link({ view: "edit", codepoint: symbol.codePointAt(0)! })}>
            <Pix text={symbol} scale={4} />
          </a>
        ))}
      </div>
    </div>
  );
}

function Workbench({ doc, docs }: { doc: Doc; docs: Doc[] }) {
  const font = useFont();
  const source = sourceOf(font, doc)!;
  const glyph = glyphOf(doc);
  const original = source.glyph;
  const [compare, setCompare] = useState(true);
  const [note, setNote] = useState("");
  const tooWide = `ink can be at most ${MAX_WIDTH} pixels wide.`;

  /** Returns false if the ink got too wide to keep. */
  const apply = (next: Glyph | null, ongoing = false) => {
    setNote(next ? "" : tooWide);
    if (next) change(doc, next, ongoing);
    return !!next;
  };
  const resize = (by: number) =>
    apply({ ...glyph, advance: Math.max(0, Math.min(WIDEST, glyph.advance + by)) });
  /** Moves the left edge while the ink stays where it is. */
  const slide = (by: number, ongoing = false) => {
    const moved = Math.max(glyph.advance - WIDEST, Math.min(glyph.advance, by));
    if (moved) apply({ ...move(glyph, -moved, 0), advance: glyph.advance - moved }, ongoing);
    return moved;
  };

  const widths = source.drawn.map((cells) => cells * CELL);
  // A few glyphs have an unusual width for a good reason, so this only speaks up about new ones.
  const odd = widths.length > 0 && !widths.includes(glyph.advance) && glyph.advance !== original.advance;

  return (
    <div class="workbench">
      <div class="drawing">
        <h2>{source.name.toLowerCase() || "no name"}{doc.variant && `, ${doc.variant}`}</h2>
        <Pad
          glyph={glyph}
          original={compare ? original : undefined}
          name={source.name.toLowerCase()}
          onDraw={apply}
          onResize={(advance, ongoing) => apply({ ...glyph, advance }, ongoing)}
          onSlide={slide}
          onStep={(by) => step(doc, by)}
          onFlip={(down) => apply(down ? flipDown(glyph) : flipAcross(glyph))}
        />
        <div class="tools">
          <div class="buttons" role="group" aria-label="history">
            <Tool text="undo" disabled={doc.at === 0} onClick={() => step(doc, -1)} />
            <Tool text="redo" disabled={doc.at === doc.history.length - 1} onClick={() => step(doc, 1)} />
            <Tool text="back to original" disabled={same(glyph, original)} onClick={() => apply(original)} />
          </div>
          <div class="buttons" role="group" aria-label="shift">
            <Pix silent text="shift" />
            <Tool text="←" label="shift left" onClick={() => apply(move(glyph, -1, 0))} />
            <Tool text="↑" label="shift up" onClick={() => apply(move(glyph, 0, 1))} />
            <Tool text="↓" label="shift down" onClick={() => apply(move(glyph, 0, -1))} />
            <Tool text="→" label="shift right" onClick={() => apply(move(glyph, 1, 0))} />
          </div>
          <div class="buttons" role="group" aria-label="flip">
            <Pix silent text="flip" />
            <Tool text="↔" label="flip left to right" onClick={() => apply(flipAcross(glyph))} />
            <Tool text="↕" label="flip upside down" onClick={() => apply(flipDown(glyph))} />
          </div>
          <div class="buttons" role="group" aria-label="left edge">
            <Pix silent text="left edge" />
            <Tool text="←" label="left edge one pixel out" disabled={glyph.advance >= WIDEST} onClick={() => slide(-1)} />
            <Tool text="→" label="left edge one pixel in" disabled={glyph.advance === 0} onClick={() => slide(1)} />
          </div>
          <div class="buttons" role="group" aria-label="right edge">
            <Pix silent text="right edge" />
            <Tool text="←" label="right edge one pixel in" disabled={glyph.advance === 0} onClick={() => resize(-1)} />
            <Tool text="→" label="right edge one pixel out" disabled={glyph.advance >= WIDEST} onClick={() => resize(1)} />
          </div>
        </div>
        <p>
          <span data-testid="width">{glyph.advance} px wide</span>
          {odd && (
            <>. Cozette allows {roomFor(source.drawn)} for this glyph. try {widths.join(" or ")} px</>
          )}
          .
        </p>
        <p class="error" role="alert">{note}</p>
        <details>
          <summary>keys</summary>
          <p>
            focus the drawing and move with the <kbd>arrows</kbd>. <kbd>space</kbd> toggles a pixel.{" "}
            <kbd>shift</kbd> + <kbd>arrows</kbd> moves the whole glyph. use <kbd>[</kbd> and <kbd>]</kbd> to
            change its width, <kbd>h</kbd> and <kbd>v</kbd> to flip it. undo with <kbd>ctrl</kbd> or <kbd>cmd</kbd>{" "}
            + <kbd>z</kbd>. add <kbd>shift</kbd> to redo. to move one cell edge, drag the tab above
            it or focus the tab and use the arrows.
          </p>
        </details>
      </div>
      <div class="context">
        <Trial doc={doc} docs={docs} />
        <div class="compare">
          <Toggle label="mark what changed" checked={compare} onChange={setCompare}>
            green pixels are additions, outlines are deletions
          </Toggle>
          <Sizes title="before" glyph={original} />
          <Sizes title="now" glyph={glyph} />
        </div>
        <Source glyph={glyph} path={source.path} onGlyph={apply} />
      </div>
    </div>
  );
}

function Tool({ text, label = text, ...rest }: { text: string; label?: string; disabled?: boolean; onClick(): void }) {
  return (
    <button type="button" class="button" aria-label={label} title={label === text ? undefined : label} {...rest}>
      <Pix silent text={text} />
    </button>
  );
}

function Sizes({ title, glyph }: { title: string; glyph: Glyph }) {
  return (
    <div class="sizes">
      <Pix text={title} />
      {[1, 2, 3].map((scale) => <SmallGlyph key={scale} glyph={glyph} scale={scale} />)}
    </div>
  );
}

interface PadProps {
  glyph: Glyph;
  original: Glyph | undefined;
  name: string;
  onDraw(glyph: Glyph | null, ongoing: boolean): boolean;
  onResize(advance: number, ongoing: boolean): void;
  /** Returns how far the edge really went. */
  onSlide(by: number, ongoing: boolean): number;
  onStep(by: number): void;
  onFlip(down: boolean): void;
}

/** The square grid that's drawn on, with a handle for each cell edge. */
function Pad({ glyph, original, name, onDraw, onResize, onSlide, onStep, onFlip }: PadProps) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const box = useRef<HTMLDivElement>(null);
  usePaint();
  const [room, setRoom] = useState(0);
  const [cursor, setCursor] = useState<{ x: number; y: number }>();
  const [focused, setFocused] = useState(false);
  const [said, say] = useState("");
  /** While something is being dragged the view must not move under the pointer. */
  const [held, hold] = useState<View | null>(null);
  const stroke = useRef<{ on: boolean; last: Point; started: boolean } | null>(null);
  const edge = useRef<{ from: number; moved: number; started: boolean } | null>(null);

  useLayoutEffect(() => {
    const measure = () => setRoom(box.current!.parentElement!.clientWidth);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(box.current!.parentElement!);
    return () => observer.disconnect();
  }, []);

  const view = held ?? viewOf(original ? [glyph, original] : [glyph], 4);
  const unit = pixelSize();
  const pitch = Math.max(6, Math.min(26, Math.floor((room / unit - 1) / view.columns)));
  const { width } = extent(view, pitch);
  const column = (x: number) => (x - view.x0) * pitch * unit;

  useLayoutEffect(() => {
    if (!room) return;
    const size = extent(view, pitch);
    const raster = new Raster(size.width, size.height);
    drawGrid(raster, glyph, { view, pitch, original, cursor: focused ? cursor : undefined });
    raster.show(canvas.current!);
  });

  const at = (event: PointerEvent): Point => {
    const { left, top } = canvas.current!.getBoundingClientRect();
    return [
      view.x0 + Math.floor((event.clientX - left) / unit / pitch),
      view.y0 - Math.floor((event.clientY - top) / unit / pitch),
    ];
  };
  const inside = ([x, y]: Point) =>
    x >= view.x0 && x < view.x0 + view.columns && y <= view.y0 && y > view.y0 - view.rows;

  const paintLine = (to: Point) => {
    const { on, last, started } = stroke.current!;
    const spots = line(last, to).filter(inside);
    stroke.current!.last = to;
    const changes = spots.filter(([x, y]) => has(glyph, x, y) !== on);
    if (!changes.length) return;
    const same = ([a, b]: Point) => ([x, y]: Point) => x === a && y === b;
    const ink = on
      ? [...points(glyph), ...changes]
      : points(glyph).filter((point) => !changes.some(same(point)));
    if (onDraw(fromPoints(glyph.advance, ink), started)) stroke.current!.started = true;
  };

  const down = (event: TargetedPointerEvent<HTMLDivElement>) => {
    if (event.button !== 0 || !event.isPrimary) return;
    const spot = at(event);
    if (!inside(spot)) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    hold(view);
    setCursor({ x: spot[0], y: spot[1] });
    stroke.current = { on: !has(glyph, ...spot), last: spot, started: false };
    paintLine(spot);
  };

  const release = () => {
    stroke.current = null;
    edge.current = null;
    hold(null);
  };

  const key = (event: KeyboardEvent) => {
    const command = event.ctrlKey || event.metaKey;
    const name = event.key.toLowerCase();
    if (command && (name === "z" || name === "y")) {
      event.preventDefault();
      onStep(name === "y" || event.shiftKey ? 1 : -1);
      return;
    }
    if (command || event.altKey) return;
    const spot = cursor ?? { x: 0, y: 0 };
    const arrows: Record<string, Point> = {
      arrowleft: [-1, 0], arrowright: [1, 0], arrowup: [0, 1], arrowdown: [0, -1],
    };
    const arrow = arrows[name];
    if (arrow) {
      const [dx, dy] = arrow;
      if (event.shiftKey) {
        onDraw(move(glyph, dx, dy), false);
        say(`shifted ${name.slice(5)}`);
      } else {
        const next = { x: spot.x + dx, y: spot.y + dy };
        if (!inside([next.x, next.y])) return event.preventDefault();
        setCursor(next);
        say(`${where(next)}, ${has(glyph, next.x, next.y) ? "ink" : "blank"}`);
      }
    } else if (name === " " || name === "enter") {
      setCursor(spot);
      const on = !has(glyph, spot.x, spot.y);
      stroke.current = { on, last: [spot.x, spot.y], started: false };
      paintLine([spot.x, spot.y]);
      stroke.current = null;
      say(`${where(spot)}, ${on ? "ink" : "blank"}`);
    } else if (name === "[" || name === "]") {
      const advance = Math.max(0, Math.min(WIDEST, glyph.advance + (name === "]" ? 1 : -1)));
      onResize(advance, false);
      say(`${advance} pixels wide`);
    } else if (name === "h" || name === "v") {
      onFlip(name === "v");
      say("flipped");
    } else return;
    event.preventDefault();
  };

  /** What both edge handles share. `go` moves its edge and returns how far it went. */
  const handle = (go: (by: number, ongoing: boolean) => number) => ({
    onPointerDown: (event: TargetedPointerEvent<HTMLDivElement>) => {
      if (event.button !== 0) return;
      event.currentTarget.setPointerCapture(event.pointerId);
      hold(view);
      edge.current = { from: event.clientX, moved: 0, started: false };
    },
    onPointerMove: (event: PointerEvent) => {
      const drag = edge.current;
      if (!drag) return;
      const by = Math.round((event.clientX - drag.from) / unit / pitch) - drag.moved;
      const went = by && go(by, drag.started);
      if (!went) return;
      drag.moved += went;
      drag.started = true;
    },
    onPointerUp: release,
    onPointerCancel: release,
    onKeyDown: (event: KeyboardEvent) => {
      const by = { ArrowLeft: -1, ArrowDown: -1, ArrowRight: 1, ArrowUp: 1 }[event.key];
      if (!by || event.ctrlKey || event.metaKey || event.altKey) return;
      event.preventDefault();
      go(by, false);
    },
  });

  const slideLeft = handle((by, ongoing) => {
    const went = onSlide(by, ongoing);
    // Coordinates count from this edge, so staying put on screen means moving the other way.
    if (ongoing || edge.current) hold((held) => held && { ...held, x0: held.x0 - went });
    return went;
  });
  const slideRight = handle((by, ongoing) => {
    const advance = Math.max(0, Math.min(WIDEST, glyph.advance + by));
    onResize(advance, ongoing);
    return advance - glyph.advance;
  });

  return (
    <div class="pad-room">
      <div class="pad" ref={box} style={{ width: `${width * unit}px` }}>
        <div class="handles">
          <div
            class="handle left"
            role="slider"
            tabIndex={0}
            aria-label="left cell edge"
            aria-valuemin={-WIDEST}
            aria-valuemax={WIDEST}
            aria-valuenow={0}
            aria-valuetext={`${glyph.advance} pixels wide`}
            style={{ left: `${column(0)}px` }}
            {...slideLeft}
          >
            <Pix silent text="◂" />
          </div>
          <div
            class="handle right"
            role="slider"
            tabIndex={0}
            aria-label="right cell edge"
            aria-valuemin={0}
            aria-valuemax={WIDEST}
            aria-valuenow={glyph.advance}
            aria-valuetext={`${glyph.advance} pixels wide`}
            style={{ left: `${column(glyph.advance)}px` }}
            {...slideRight}
          >
            <Pix silent text="▸" />
          </div>
        </div>
        <div
          class="surface"
          role="application"
          aria-label={`drawing of ${name || "the glyph"}. arrows move, space paints`}
          tabIndex={0}
          onPointerDown={down}
          onPointerMove={(event) => {
            if (stroke.current) paintLine(at(event));
          }}
          onPointerUp={release}
          onPointerCancel={release}
          onKeyDown={key}
          onFocus={() => {
            setFocused(true);
            setCursor((spot) => spot ?? { x: 0, y: 0 });
          }}
          onBlur={() => setFocused(false)}
        >
          <canvas ref={canvas} />
        </div>
        <p class="sr" role="status">{said}</p>
      </div>
    </div>
  );
}

const where = ({ x, y }: { x: number; y: number }) =>
  `column ${x + 1}, ${y < 0 ? `${-y} below the baseline` : `row ${y + 1}`}`;

/** Every pixel between two, so fast strokes have no holes. */
function line([x0, y0]: Point, [x1, y1]: Point): Point[] {
  const steps = Math.max(Math.abs(x1 - x0), Math.abs(y1 - y0), 1);
  return Array.from({ length: steps + 1 }, (_, i): Point => [
    Math.round(x0 + ((x1 - x0) * i) / steps),
    Math.round(y0 + ((y1 - y0) * i) / steps),
  ]).filter(([x, y], i, all) => !i || x !== all[i - 1]![0] || y !== all[i - 1]![1]);
}

/** Text to see the glyph in, picked for where it's likely to be used. */
function company(symbol: string, codepoint: number, cells: number): string {
  const c = symbol;
  if (cells === 0) return `a${c} e${c} n${c} o${c} u${c}\nA${c} E${c} N${c} O${c} U${c}`;
  if (codepoint >= 0x2500 && codepoint < 0x2600) return `${c.repeat(8)}\n${c.repeat(8)}\n${c.repeat(8)}`;
  if (/\p{N}/u.test(c)) return `0${c}0 1${c}1 ${c}${c}${c}\n20${c}6-0${c}-1${c} ${c}.${c}%`;
  if (/\p{L}/u.test(c)) return `n${c}n o${c}o H${c}H ${c}${c}\nthe quick brown fox jumps\nover the lazy dog. ${c}, ${c}; (${c})`;
  return `${c}${c}${c} a${c}b A${c}B\nn ${c} n (${c}) 0${c}0`;
}

function Trial({ doc, docs }: { doc: Doc; docs: Doc[] }) {
  const font = useFont();
  const source = sourceOf(font, doc)!;
  const symbol = character(doc.codepoint);
  const start = (): Styled => {
    const text = company(symbol ?? "\ufffd", doc.codepoint, source.cells ?? 1);
    // The glyph being drawn stands out from its neighbours.
    const styles = [...text].flatMap((c) =>
      Array.from({ length: c.length }, () => ({ ink: c === symbol ? "lamp" : "ink" }) as const),
    );
    return { text, styles };
  };
  const [content, setContent] = useState(start);
  const lookup = useMemo(
    () => {
      const { variant } = doc;
      const edits = changed(font, docs);
      if (variant === BOLD) return lookupFor(font, { bold: true, edits });
      return lookupFor(font, { alternates: variant ? [variant] : [], edits });
    },
    [font, docs, doc.variant],
  );
  return (
    <div>
      <h3><Pix text="next to its neighbors" /></h3>
      <Screen
        content={content}
        onContent={(next) => setContent(restyle(content, next.text))}
        lookup={lookup}
        scale={2}
        label="sample text with this glyph"
      />
    </div>
  );
}

function Source({ glyph, path, onGlyph }: { glyph: Glyph; path: string; onGlyph(glyph: Glyph): void }) {
  const font = useFont();
  /** What's typed, while it isn't what the glyph would be drawn as. */
  const [draft, setDraft] = useState<string | null>(null);
  const [problem, setProblem] = useState("");
  const drawn = font.draw(glyph);
  const type = (text: string) => {
    setDraft(text);
    try {
      onGlyph(font.read(text));
      setProblem("");
    } catch (error) {
      setProblem(error instanceof Error ? error.message : String(error));
    }
  };
  return (
    <details class="source" open={!narrowerThan(60)}>
      <summary>as text</summary>
      <p><code>{path}</code></p>
      <textarea
        aria-label="the glyph as text"
        rows={14}
        spellcheck={false}
        value={draft ?? drawn}
        onInput={(event) => type(event.currentTarget.value)}
        onBlur={() => !problem && setDraft(null)}
      />
      {problem && (
        <p class="error" role="alert">
          {problem}{" "}
          <button type="button" class="button" onClick={() => { setDraft(null); setProblem(""); }}>
            <Pix text="put it back" />
          </button>
        </p>
      )}
    </details>
  );
}
