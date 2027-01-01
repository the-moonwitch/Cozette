import type { RefObject } from "preact";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "preact/hooks";
import { useFont } from "./font.ts";
import { CELL } from "./glyph.ts";
import { Guide } from "./Guide.tsx";
import { useMedia } from "./media.ts";
import { type Box, Moon, paintHaze, paintStars, phaseOf, scatter, typeCase } from "./night.ts";
import { Pix } from "./Pix.tsx";
import { ink, pixelSize, Raster, usePaint } from "./pixels.ts";
import { useStored } from "./stored.ts";

const NAME = "Cozette";
/** Room for the name, a cursor and some air. */
const COLUMNS = (NAME.length + 1) * CELL;
/** Everything up there moves so slowly that this is plenty. */
const TICKS = 10;

/** The sky, which goes on behind the whole page, and the title in front of it. */
export function Night() {
  const [chosen, choose] = useStored<boolean | null>("still", null);
  const reduced = useMedia("(prefers-reduced-motion: reduce)");
  const still = chosen ?? reduced;
  return (
    <>
      <Sky still={still} />
      <Guide />
      <Hero still={still} onStill={choose} />
    </>
  );
}

/** Calls `tick` again and again while the element can be seen, with the seconds that took so far. */
function useTicks(element: RefObject<HTMLElement | null>, still: boolean, tick: (seconds: number) => void) {
  const latest = useRef(tick);
  latest.current = tick;
  const seconds = useRef(0);
  useEffect(() => {
    if (still) return;
    let frame = 0;
    let last = 0;
    const run = (now: number) => {
      frame = requestAnimationFrame(run);
      const passed = (now - last) / 1000;
      if (passed < 1 / TICKS) return;
      last = now;
      // Nothing moved while the tab was in the background.
      seconds.current += Math.min(passed, 2 / TICKS);
      latest.current(seconds.current);
    };
    const observer = new IntersectionObserver(([entry]) => {
      cancelAnimationFrame(frame);
      if (entry!.isIntersecting) frame = requestAnimationFrame(run);
    });
    observer.observe(element.current!);
    return () => {
      observer.disconnect();
      cancelAnimationFrame(frame);
    };
  }, [still]);
  return seconds;
}

/** The name under tonight's moon. */
function Hero({ still, onStill }: { still: boolean; onStill(still: boolean): void }) {
  const font = useFont();
  const type = useMemo(() => typeCase(font), [font]);
  const box = useRef<HTMLDivElement>(null);
  const title = useRef<HTMLDivElement>(null);
  const [haze, sky, face] = [useRef<HTMLCanvasElement>(null), useRef<HTMLCanvasElement>(null), useRef<HTMLCanvasElement>(null)];
  const [scale, setScale] = useState(6);
  const version = usePaint();
  const scene = useRef<{ moon: Moon; stars: ReturnType<typeof scatter>; words: Box[] } | null>(null);

  const seconds = useTicks(box, still, (now) => {
    const { moon, stars, words } = scene.current!;
    moon.move(now);
    moon.raster.show(face.current!);
    paintStars(sky.current!, stars, now, { near: "dim", far: "faint", twinkle: "ink" }, words);
  });

  useLayoutEffect(() => {
    const measure = () => {
      const room = title.current!.clientWidth * (box.current!.clientWidth < 700 ? 1 : 0.72);
      setScale(Math.max(1, Math.min(8, Math.floor(room / pixelSize() / COLUMNS))));
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(box.current!);
    return () => observer.disconnect();
  }, [version]);

  useLayoutEffect(() => {
    const paint = () => {
      const unit = pixelSize();
      const { clientWidth, clientHeight } = box.current!;
      const raster = new Raster(Math.ceil(clientWidth / unit), Math.ceil(clientHeight / unit));
      const { width, height } = raster;
      new Raster(width, height).show(sky.current!);

      const radius = Math.round(Math.min(height * 0.34, width * 0.3));
      // Over the title and not the whole sky, so they stay together on very wide screens.
      const { offsetLeft, clientWidth: room } = title.current!;
      const x = Math.round((offsetLeft + room * (width > 900 ? 0.74 : 0.66)) / unit);
      const y = Math.round(height * 0.4);
      paintHaze(raster, { x, y, radius });
      raster.show(haze.current!);

      const moon = new Moon(type, radius, phaseOf(new Date()), (ink("desk") & 0xff) < 0x80);
      moon.raster.show(face.current!);
      face.current!.style.translate = `${(x - radius) * unit}px ${(y - radius) * unit}px`;

      const edge = box.current!.getBoundingClientRect();
      const words = [...document.querySelectorAll(".guide li, .links, .title > *, .motion")].map((element): Box => {
        const { left, top, right, bottom } = element.getBoundingClientRect();
        return [(left - edge.left) / unit, (top - edge.top) / unit, (right - edge.left) / unit, (bottom - edge.top) / unit];
      });
      scene.current = { moon, words, stars: scatter(font, width, height, 90) };
      paintStars(sky.current!, scene.current.stars, seconds.current, { near: "dim", far: "faint", twinkle: "ink" }, words);
    };
    paint();
    let last = box.current!.clientWidth;
    const observer = new ResizeObserver(() => {
      // Phones change the height all the time while scrolling.
      if (box.current!.clientWidth !== last) paint();
      last = box.current!.clientWidth;
    });
    observer.observe(box.current!);
    return () => observer.disconnect();
  }, [font, type, version, scale]);

  return (
    <header class="hero" id="top" data-still={still || undefined}>
      <div class="night" ref={box} aria-hidden="true">
        <canvas ref={haze} />
        <canvas ref={sky} />
        <canvas ref={face} class="moon" />
      </div>
      <div class="title" ref={title}>
        <h1 style={{ marginLeft: `${-scale * pixelSize()}px` }}>
          <Echo scale={scale} still={still} />
          <span class="cursor" aria-hidden="true"><Pix silent text="_" scale={scale} /></span>
        </h1>
        <p>a bitmap programming font optimized for coziness</p>
        <div class="tools">
          <a class="button strong" href="#get"><Pix text="get it" /></a>
          <a class="button" href="#try"><Pix text="try it" /></a>
          <button type="button" class="link motion" onClick={() => onStill(!still)}>
            <Pix text={`motion: ${still ? "off" : "on"}`} />
          </button>
        </div>
      </div>
    </header>
  );
}

/** The same night behind the rest of the page, only quieter. */
function Sky({ still }: { still: boolean }) {
  const font = useFont();
  const canvas = useRef<HTMLCanvasElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const stars = useRef<ReturnType<typeof scatter>>([]);
  const version = usePaint();
  const show = (now: number) =>
    paintStars(canvas.current!, stars.current, now, { near: "grid", far: "grid", twinkle: "faint" });
  const seconds = useTicks(box, still, show);
  useLayoutEffect(() => {
    const paint = () => {
      const unit = pixelSize();
      // As tall as the screen, so phones can hide their address bar without a gap.
      const [width, height] = [Math.ceil(innerWidth / unit), Math.ceil(Math.max(innerHeight, screen.height) / unit)];
      new Raster(width, height).show(canvas.current!);
      stars.current = scatter(font, width, height, 220);
      show(seconds.current);
    };
    paint();
    addEventListener("resize", paint);
    return () => removeEventListener("resize", paint);
  }, [font, version]);
  return <div class="sky" ref={box} aria-hidden="true"><canvas ref={canvas} /></div>;
}

/** Now and then the name is in katakana for a moment. */
function Echo({ scale, still }: { scale: number; still: boolean }) {
  const [echo, setEcho] = useState(false);
  useEffect(() => {
    if (still) {
      setEcho(false);
      return;
    }
    const timer = setTimeout(() => setEcho(!echo), echo ? 260 : 9000);
    return () => clearTimeout(timer);
  }, [echo, still]);
  return (
    <span class="echo" style={{ width: `${NAME.length * CELL * scale * pixelSize()}px` }}>
      <span class="sr">{NAME}</span>
      <Pix silent text={echo ? "ｺｾﾞｯﾄ" : NAME} scale={scale} />
    </span>
  );
}
