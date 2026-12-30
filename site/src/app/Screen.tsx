import type { TargetedKeyboardEvent, TargetedPointerEvent } from "preact";
import { useEffect, useMemo, useRef, useState } from "preact/hooks";
import { useFont } from "./font.ts";
import { CELL, LINE } from "./glyph.ts";
import { ink, type Raster } from "./pixels.ts";
import { pointAt, reveal, Stage } from "./Stage.tsx";
import { join, layout, type Layout, type Ligatures, type Lookup, restyle, type Styled } from "./text.ts";

interface Props {
  content: Styled;
  /** Makes the text editable. */
  onContent?(content: Styled): void;
  /** Which glyph to draw for a character, or null if there is none. */
  lookup: Lookup;
  ligatures?: Ligatures;
  scale: number;
  label: string;
}

const PAD = 8;
const NO_LIGATURES: Ligatures = new Map();

/** Text laid out like a terminal does it, drawn from the glyphs' own pixels. */
export function Screen({ content, onContent, lookup, ligatures = NO_LIGATURES, scale, label }: Props) {
  const font = useFont();
  const { text, styles } = content;
  const grid = useMemo(() => layout(font, text), [font, text]);
  const joined = useMemo(() => join(font, text, ligatures), [font, text, ligatures]);
  const scroller = useRef<HTMLDivElement>(null);
  const field = useRef<HTMLTextAreaElement>(null);
  const [selected, select] = useState<{ start: number; end: number; focused: boolean }>();
  // The text can get shorter before the browser says where the selection went.
  const selection = selected && {
    start: Math.min(selected.start, text.length),
    end: Math.min(selected.end, text.length),
    focused: selected.focused,
  };
  /** The column to return to when moving up and down past shorter lines. */
  const goal = useRef<number | null>(null);
  const anchor = useRef(0);
  const touched = useRef(false);

  const [cell, line] = [CELL * scale, LINE * scale];

  const draw = (raster: Raster, left: number, top: number) => {
    const x = (column: number) => PAD + column * cell - left;
    const y = (row: number) => PAD + row * line - top;
    const seen = ({ row }: { row: number }) => y(row + 1) > 0 && y(row) < raster.height;
    const visible = grid.placed.filter(seen);
    const fill = (column: number, row: number, cells: number, color: number) =>
      raster.rect(x(column), y(row), cells * cell, line, color);

    // All backgrounds go first, so ink that hangs out of its cell lands on top of the next one.
    for (const { index, column, row, cells } of visible) {
      const back = styles[index]?.back;
      if (back) fill(column, row, cells, ink(back));
    }
    if (selection && selection.end > selection.start) {
      for (let index = selection.start; index < selection.end; index++) {
        const spot = grid.spots[index]!;
        const next = grid.spots[index + 1]!;
        if (seen(spot)) {
          const cells = next.row === spot.row ? next.column - spot.column : 1;
          fill(spot.column, spot.row, cells, ink("select"));
        }
      }
    }
    const caret = selection?.start === selection?.end ? selection : undefined;
    const spot = onContent && grid.spots[caret?.start ?? text.length];
    if (spot && caret?.focused) fill(spot.column, spot.row, 1, ink("lamp"));

    for (const { codepoint, index, column, row, cells } of visible) {
      const glyph = joined.get(index) ?? lookup(codepoint);
      const under = caret?.focused && spot?.column === column && spot.row === row;
      const color = ink(under ? "screen" : (styles[index]?.ink ?? "ink"));
      if (glyph) {
        raster.glyph(glyph, x(column), y(row), color, scale);
      } else if (cells) {
        const faint = ink("faint");
        const [w, h] = [cells * cell - 2 * scale, line - 4 * scale];
        const [l, t] = [x(column) + scale, y(row) + 2 * scale];
        raster.rect(l, t, w, scale, faint);
        raster.rect(l, t + h - scale, w, scale, faint);
        raster.rect(l, t, scale, h, faint);
        raster.rect(l + w - scale, t, scale, h, faint);
      }
    }
  };

  const read = () => {
    const input = field.current;
    if (!input) return;
    select({
      start: input.selectionStart,
      end: input.selectionEnd,
      focused: document.activeElement === input,
    });
  };

  useEffect(() => {
    if (!onContent) return;
    const changed = () => document.activeElement === field.current && read();
    document.addEventListener("selectionchange", changed);
    return () => document.removeEventListener("selectionchange", changed);
  }, [!onContent]);

  const head = () => {
    const input = field.current!;
    return input.selectionDirection === "backward" ? input.selectionStart : input.selectionEnd;
  };

  useEffect(() => {
    if (!selection?.focused) return;
    const spot = grid.spots[Math.min(head(), text.length)]!;
    reveal(scroller.current!, PAD + spot.column * cell, PAD + spot.row * line, cell, line, PAD);
  }, [selection?.start, selection?.end, selection?.focused, scale]);

  const extend = (to: number) => {
    const from = anchor.current;
    field.current!.setSelectionRange(
      Math.min(from, to), Math.max(from, to), to < from ? "backward" : "forward",
    );
    read();
  };

  const place = (event: MouseEvent) => {
    const [x, y] = pointAt(scroller.current!, event);
    return nearest(grid, (x - PAD) / cell, Math.floor((y - PAD) / line));
  };

  const pointerDown = (event: TargetedPointerEvent<HTMLDivElement>) => {
    const box = event.currentTarget;
    const edge = box.getBoundingClientRect();
    const onScrollbar =
      event.clientX - edge.left >= box.clientWidth || event.clientY - edge.top >= box.clientHeight;
    touched.current = event.pointerType === "touch";
    // A finger may be about to scroll, so touch waits for the click.
    if (touched.current || event.button !== 0 || onScrollbar) return;
    event.preventDefault();
    const at = place(event);
    if (!event.shiftKey) anchor.current = at;
    field.current!.focus({ preventScroll: true });
    extend(at);
    goal.current = null;
    box.setPointerCapture(event.pointerId);
  };

  const keyDown = (event: TargetedKeyboardEvent<HTMLTextAreaElement>) => {
    const step = { ArrowUp: -1, ArrowDown: 1 }[event.key];
    if (!step || event.altKey || event.metaKey || event.ctrlKey) {
      goal.current = null;
      return;
    }
    // The textarea underneath wraps and measures text its own way, so up and down are ours.
    event.preventDefault();
    const input = event.currentTarget;
    const at = head();
    const spot = grid.spots[at]!;
    goal.current ??= spot.column;
    const row = spot.row + step;
    const to = row < 0 ? 0 : row >= grid.rows ? text.length : nearest(grid, goal.current, row);
    if (!event.shiftKey) anchor.current = to;
    else if (input.selectionStart === input.selectionEnd) anchor.current = at;
    extend(to);
  };

  return (
    <div class="screen" data-focused={selection?.focused || undefined}>
      {onContent ? (
        <textarea
          ref={field}
          class="ghost"
          aria-label={label}
          value={text}
          wrap="off"
          spellcheck={false}
          autocapitalize="off"
          autocomplete="off"
          onInput={(event) => onContent(restyle(content, event.currentTarget.value))}
          onKeyDown={keyDown}
          onFocus={read}
          onBlur={read}
        />
      ) : (
        <pre class="sr">{`${label}:\n${text}`}</pre>
      )}
      <Stage
        scroller={scroller}
        width={grid.columns * cell + 2 * PAD}
        height={grid.rows * line + 2 * PAD}
        draw={draw}
        // Scrolling by keyboard goes through the text field where there is one.
        tabIndex={onContent ? -1 : 0}
        aria-label={onContent ? undefined : label}
        role={onContent ? undefined : "group"}
        {...(onContent && {
          onPointerDown: pointerDown,
          onPointerMove: (event: PointerEvent) => {
            if (scroller.current!.hasPointerCapture(event.pointerId)) extend(place(event));
          },
          onClick: (event: MouseEvent) => {
            if (event.detail === 2) {
              const [start, end] = word(text, place(event));
              anchor.current = start;
              extend(end);
            } else if (touched.current) {
              anchor.current = place(event);
              field.current!.focus({ preventScroll: true });
              extend(anchor.current);
            }
          },
        })}
      />
    </div>
  );
}

/** The index whose left edge is closest to a spot on the grid. */
function nearest(grid: Layout, column: number, row: number): number {
  const wanted = Math.max(0, Math.min(grid.rows - 1, row));
  let [best, distance] = [0, Infinity];
  grid.spots.forEach((spot, index) => {
    const off = Math.abs(spot.column - column);
    if (spot.row === wanted && off < distance) [best, distance] = [index, off];
  });
  return best;
}

function word(text: string, at: number): [start: number, end: number] {
  const inWord = (index: number) => /[\p{L}\p{N}_]/u.test(text[index] ?? "");
  let [start, end] = [at, at];
  while (start > 0 && inWord(start - 1)) start--;
  while (end < text.length && inWord(end)) end++;
  return [start, end];
}
