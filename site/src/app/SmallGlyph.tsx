import { useLayoutEffect, useRef } from "preact/hooks";
import type { Glyph } from "../builder.ts";
import { viewOf } from "./grid.ts";
import { inkOf, Raster, usePaint } from "./pixels.ts";

/** A glyph on its own, in the color css gives it. */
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
