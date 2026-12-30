import { useContext, useLayoutEffect, useRef } from "preact/hooks";
import { Font } from "./font.ts";
import { CELL, LINE } from "./glyph.ts";
import { inkOf, labelSize, pixelSize, Raster, usePaint } from "./pixels.ts";
import { layout } from "./text.ts";

interface Props {
  text: string;
  /** In font pixels at 1x. Without it, the text is as big as a label. */
  scale?: number;
  /** For ornaments and symbols whose meaning is given some other way. */
  silent?: boolean;
}

/** A line of text drawn in Cozette, in whatever color css gives it. */
export function Pix({ text, scale, silent }: Props) {
  const font = useContext(Font);
  const canvas = useRef<HTMLCanvasElement>(null);
  usePaint();

  // Runs every time, because the color may have changed along with whatever is around this.
  useLayoutEffect(() => {
    if (!font || !canvas.current) return;
    const { placed, columns, rows } = layout(font, text);
    const raster = new Raster(columns * CELL, rows * LINE);
    const color = inkOf(canvas.current);
    for (const { codepoint, column, row } of placed) {
      const glyph = font.glyphs.get(codepoint)?.glyph;
      if (glyph) raster.glyph(glyph, column * CELL, row * LINE, color);
    }
    raster.show(canvas.current, scale ? pixelSize() * scale : labelSize());
  });

  if (!font) return silent ? null : <span>{text}</span>;
  return (
    <span class="pix">
      <canvas ref={canvas} aria-hidden="true" />
      {!silent && <span class="sr">{text}</span>}
    </span>
  );
}
