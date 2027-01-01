import { useLayoutEffect, useMemo, useRef } from "preact/hooks";
import { useFont } from "./font.ts";
import { CELL, LINE } from "./glyph.ts";
import { ink, pixelSize, Raster, usePaint } from "./pixels.ts";
import { join, layout, type Ligatures, type Lookup, type Styled } from "./text.ts";

interface Props {
  content: Styled;
  /** How big it is if there's room. */
  scale: number;
  /** The release's glyphs without it. */
  lookup?: Lookup;
  ligatures?: Ligatures;
  /** For previews of something that has a name next to it. */
  silent?: boolean;
}

const NO_LIGATURES: Ligatures = new Map();

/** Text to look at, as big as fits. */
export function Print({ content: { text, styles }, scale: most, lookup: given, ligatures = NO_LIGATURES, silent }: Props) {
  const font = useFont();
  const lookup = useMemo(
    (): Lookup => given ?? ((codepoint) => font.glyphs.get(codepoint)?.glyph ?? null),
    [font, given],
  );
  const room = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const grid = useMemo(() => layout(font, text), [font, text]);
  const joined = useMemo(() => join(font, text, ligatures, lookup), [font, text, ligatures, lookup]);
  // Ink can hang out of the last cell a little.
  const wide = grid.columns * CELL + 2;
  usePaint();

  const paint = () => {
    const unit = pixelSize();
    const fits = room.current!.clientWidth / wide;
    const scale = Math.max(1, Math.min(most, Math.floor(fits / unit)));
    const raster = new Raster(wide * scale, grid.rows * LINE * scale);
    const [cell, line] = [CELL * scale, LINE * scale];
    for (const { index, column, row, cells } of grid.placed) {
      const back = styles[index]?.back;
      if (back) raster.rect(column * cell, row * line, cells * cell, line, ink(back));
    }
    for (const { codepoint, index, column, row, room } of grid.placed) {
      const glyph = joined.get(index) ?? lookup(codepoint);
      if (glyph) raster.fitted(glyph, column * cell, row * line, ink(styles[index]?.ink ?? "ink"), scale, room);
    }
    // Where even that's too wide, its pixels are smaller than everywhere else on the page.
    const smaller = Math.max(1, Math.floor(fits * devicePixelRatio)) / devicePixelRatio;
    raster.show(canvas.current!, Math.min(unit, smaller));
  };

  const latest = useRef(paint);
  latest.current = paint;
  useLayoutEffect(paint);
  useLayoutEffect(() => {
    const observer = new ResizeObserver(() => latest.current());
    observer.observe(room.current!);
    return () => observer.disconnect();
  }, []);

  return (
    // The extra pixel is for browsers that round the width down.
    <div class="print" ref={room} style={{ width: `calc(${wide * most} * var(--p) + 1px)` }}>
      <canvas ref={canvas} aria-hidden="true" />
      {!silent && <pre class="sr">{text}</pre>}
    </div>
  );
}
