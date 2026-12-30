import type { ComponentChildren, HTMLAttributes, RefObject } from "preact";
import { useLayoutEffect, useRef } from "preact/hooks";
import { pixelSize, Raster, usePaint } from "./pixels.ts";

interface Props extends Omit<HTMLAttributes<HTMLDivElement>, "width" | "height"> {
  /** Size of everything that can be scrolled to, in font pixels. */
  width: number;
  height: number;
  /** Paints the part starting at `left`, `top`. The raster is as big as what's visible. */
  draw(raster: Raster, left: number, top: number): void;
  scroller: RefObject<HTMLDivElement | null>;
  label?: string;
  children?: ComponentChildren;
}

/**
 * A scrollable drawing that only ever paints what's on screen. The canvas stays put behind the
 * scrolling element and moves its contents by whole font pixels.
 */
export function Stage({ width, height, draw, scroller, label, children, ...rest }: Props) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const latest = useRef(draw);
  latest.current = draw;
  usePaint();

  const paint = () => {
    const box = scroller.current;
    if (!box || !canvas.current) return;
    const unit = pixelSize();
    const raster = new Raster(
      Math.ceil(box.clientWidth / unit),
      Math.ceil(box.clientHeight / unit),
    );
    latest.current(raster, ...scrolled(box));
    raster.show(canvas.current);
  };

  useLayoutEffect(paint);
  useLayoutEffect(() => {
    const observer = new ResizeObserver(paint);
    observer.observe(scroller.current!);
    return () => observer.disconnect();
  }, []);

  const unit = pixelSize();
  return (
    <div class="stage">
      <canvas ref={canvas} aria-hidden={label ? undefined : "true"} role={label ? "img" : undefined} aria-label={label} />
      <div {...rest} ref={scroller} class="scroller" onScroll={paint}>
        <div class="sizer" style={{ width: `${width * unit}px`, height: `${height * unit}px` }}>
          {children}
        </div>
      </div>
    </div>
  );
}

export function scrolled(box: HTMLElement): [left: number, top: number] {
  const unit = pixelSize();
  return [Math.round(box.scrollLeft / unit), Math.round(box.scrollTop / unit)];
}

/** Where a pointer is, in font pixels from the top left of the drawing. */
export function pointAt(box: HTMLElement, event: MouseEvent): [x: number, y: number] {
  const unit = pixelSize();
  const edge = box.getBoundingClientRect();
  const [left, top] = scrolled(box);
  return [
    Math.floor((event.clientX - edge.left) / unit) + left,
    Math.floor((event.clientY - edge.top) / unit) + top,
  ];
}

/** Scrolls just enough to show a rectangle given in font pixels. */
export function reveal(
  box: HTMLElement, x: number, y: number, width: number, height: number, margin = 0,
) {
  const unit = pixelSize();
  const fit = (at: number, from: number, size: number, room: number) =>
    Math.max(Math.min(at, (from - margin) * unit), (from + size + margin) * unit - room);
  box.scrollLeft = fit(box.scrollLeft, x, width, box.clientWidth);
  box.scrollTop = fit(box.scrollTop, y, height, box.clientHeight);
}
