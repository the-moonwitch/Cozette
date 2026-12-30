import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { useFont } from "./font.ts";
import { CELL, LINE } from "./glyph.ts";
import { fitting, ink, pixelSize, Raster, usePaint } from "./pixels.ts";
import { layout, markup } from "./text.ts";
import type { Theme } from "./theme.ts";

// The lamp's shade is made of two powerline separators and some full blocks.
const [LEFT, RIGHT] = ["\u{e0ba}", "\u{e0b8}"];

const night = (tick: boolean) => {
  const [star, dot] = tick ? ["✦", "·"] : ["✧", "˙"];
  const steam = tick ? "⢄ " : " ⡠";
  return `
$LINE$╭────────────┬────────────╮
│ $DIM$·$LINE$      $ROSE$${star}$LINE$   │  $DIM$${dot}$LINE$       $DIM$·$LINE$ │     $LAMP$${LEFT}██${RIGHT}$LINE$
│    $DIM$${dot}$LINE$     $DIM$·$LINE$ │ $DIM$·$LINE$     $LAMP$🌙$LINE$   │    $LAMP$${LEFT}████${RIGHT}$LINE$
├────────────┼────────────┤   $FAINT$░░░$DIM$││$FAINT$░░░$LINE$
│ $DIM$·$LINE$     $DIM$·$LINE$    │    $ROSE$${star}$LINE$    $DIM$·$LINE$  │   $FAINT$░░░$DIM$││$FAINT$░░░$LINE$
│$LEAF$🌲  🌲$LAMP$🏠$LEAF$🌲$LINE$  │ $LEAF$🌲🌲  🌲🌲$LINE$ │   $FAINT$░░░$DIM$││$FAINT$░░░$LINE$
╰────────────┴────────────╯ $DIM$${steam}$FAINT$░░░$DIM$││$FAINT$░░░$LINE$
  $LEAF$🌵$LINE$   $HEART$📚$SKY$📚$LINE$      $VIOLET$🐈$LINE$         $ROSE$🍵$FAINT$░░$DIM$▂▟▙▂$FAINT$░░
$ROSE$${"▀".repeat(40)}`;
};

const day = (tick: boolean) => {
  const steam = tick ? "⢄ " : " ⡠";
  const bird = tick ? "🐦 " : " 🐦";
  return `
$LINE$╭────────────┬────────────╮
│   $SKY$☁$LINE$        │  $LAMP$🌞$LINE$     $SKY$☁$LINE$  │     $DIM$${LEFT}██${RIGHT}$LINE$
│        $SKY$☁$LINE$   │            │    $DIM$${LEFT}████${RIGHT}$LINE$
├────────────┼────────────┤      $DIM$││$LINE$
│  $HEART$${bird}$LINE$       │      $SKY$☁$LINE$     │      $DIM$││$LINE$
│$LEAF$🌲  🌲$ROSE$🏠$LEAF$🌲$LINE$  │ $LEAF$🌲🌲  🌲🌲$LINE$ │      $DIM$││$LINE$
╰────────────┴────────────╯ $DIM$${steam}$LINE$   $DIM$││$LINE$
  $LEAF$🌵$LINE$   $HEART$📚$SKY$📚$LINE$      $VIOLET$🐈$LINE$         $ROSE$🍵$LINE$  $DIM$▂▟▙▂$LINE$
$ROSE$${"▀".repeat(40)}`;
};

/** A desk by a window, in nothing but Cozette's own characters. */
export function Scene({ theme, onLamp }: { theme: Theme; onLamp(): void }) {
  const font = useFont();
  const canvas = useRef<HTMLCanvasElement>(null);
  const [tick, setTick] = useState(true);
  usePaint();

  useEffect(() => {
    const still = matchMedia("(prefers-reduced-motion: reduce)");
    const timer = setInterval(() => {
      if (!still.matches && !document.hidden) setTick((tick) => !tick);
    }, 1600);
    return () => clearInterval(timer);
  }, []);

  useLayoutEffect(() => {
    const { text, styles } = markup((theme === "dark" ? night(tick) : day(tick)).slice(1));
    const { placed, columns, rows } = layout(font, text);
    const raster = new Raster(columns * CELL, rows * LINE);
    for (const { codepoint, index, column, row } of placed) {
      const glyph = font.glyphs.get(codepoint)?.glyph;
      const color = ink(styles[index]!.ink);
      if (glyph) raster.glyph(glyph, column * CELL, row * LINE, color);
    }
    const room = canvas.current!.parentElement!.parentElement!.clientWidth;
    raster.show(canvas.current!, fitting(raster.width, room, 2 * pixelSize()));
  });

  const what =
    theme === "dark"
      ? "a cactus, some books, a cat and a steaming cup of tea on a desk. the lamp is on. it's night outside the window."
      : "a cactus, some books, a cat and a steaming cup of tea on a desk. the lamp is off. the sun is out.";
  return (
    <div class="scene">
      <canvas ref={canvas} role="img" aria-label={what} />
      {/* The button in the header does the same for everyone who isn't pointing at things. */}
      <div class="lamp" aria-hidden="true" onClick={onLamp} />
    </div>
  );
}
