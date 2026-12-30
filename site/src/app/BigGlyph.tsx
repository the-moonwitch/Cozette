import { useLayoutEffect, useRef } from "preact/hooks";
import type { Glyph } from "../builder.ts";
import { drawGrid, extent, viewOf } from "./grid.ts";
import { inkOf, Raster, usePaint } from "./pixels.ts";

interface Props {
  glyph: Glyph;
  label: string;
  pitch: number;
}

export function BigGlyph({ glyph, label, pitch }: Props) {
  const canvas = useRef<HTMLCanvasElement>(null);
  usePaint();
  useLayoutEffect(() => {
    const view = viewOf([glyph], 2);
    const { width, height } = extent(view, pitch);
    const raster = new Raster(width, height);
    drawGrid(raster, glyph, { view, pitch });
    raster.show(canvas.current!);
  });
  return <canvas ref={canvas} role="img" aria-label={label} />;
}

/** A glyph on its own, at a size it's really used at. */
export function SmallGlyph({ glyph, scale }: { glyph: Glyph; scale: number }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  usePaint();
  useLayoutEffect(() => {
    const view = viewOf([glyph], 0);
    const raster = new Raster(view.columns * scale, 15 * scale);
    raster.glyph(glyph, -view.x0 * scale, scale, inkOf(canvas.current!), scale);
    raster.show(canvas.current!);
  });
  return <canvas ref={canvas} aria-hidden="true" />;
}
