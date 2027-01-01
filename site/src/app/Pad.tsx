import type { TargetedPointerEvent } from "preact";
import { useLayoutEffect, useRef, useState } from "preact/hooks";
import type { Glyph } from "../builder.ts";
import { fromPoints, has, move, type Point, points } from "./glyph.ts";
import { drawGrid, extent, type View, viewOf } from "./grid.ts";
import { pixelSize, Raster, usePaint } from "./pixels.ts";
import { Pix } from "./Pix.tsx";

export const WIDEST = 24;

interface PadProps {
  glyph: Glyph;
  original: Glyph;
  name: string;
  /** This and `onFlip` return false if the font can't have the result. */
  onDraw(glyph: Glyph | null, ongoing: boolean): boolean;
  onResize(advance: number, ongoing: boolean): void;
  /** Returns how far the edge really went. */
  onSlide(by: number, ongoing: boolean): number;
  onStep(by: number): void;
  onFlip(down: boolean): boolean;
}

/** The square grid that's drawn on, with a handle for each cell edge. */
export function Pad({ glyph, original, name, onDraw, onResize, onSlide, onStep, onFlip }: PadProps) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const box = useRef<HTMLDivElement>(null);
  usePaint();
  const [room, setRoom] = useState(0);
  const [spot, setCursor] = useState<{ x: number; y: number }>();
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

  const view = held ?? viewOf([glyph, original], 4);
  // The grid can get smaller while the cursor is near its edge.
  const cursor = spot && {
    x: Math.max(view.x0, Math.min(view.x0 + view.columns - 1, spot.x)),
    y: Math.max(view.y0 - view.rows + 1, Math.min(view.y0, spot.y)),
  };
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
      release();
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
        if (onDraw(move(glyph, dx, dy), false)) say(`shifted ${name.slice(5)}`);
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
      if (stroke.current.started) say(`${where(spot)}, ${on ? "ink" : "blank"}`);
      stroke.current = null;
    } else if (name === "[" || name === "]") {
      const advance = Math.max(0, Math.min(WIDEST, glyph.advance + (name === "]" ? 1 : -1)));
      onResize(advance, false);
      say(`${advance} pixels wide`);
    } else if (name === "h" || name === "v") {
      if (onFlip(name === "v")) say("flipped");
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

