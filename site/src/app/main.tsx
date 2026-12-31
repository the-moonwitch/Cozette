import { render } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { Cozette } from "../builder.ts";
import { blend } from "./dither.ts";
import { type Place, sourceOf } from "./edits.ts";
import { Font, useFont } from "./font.ts";
import { FontPane } from "./FontPane.tsx";
import { hex } from "./glyph.ts";
import { GlyphPane } from "./GlyphPane.tsx";
import { GlyphWall } from "./GlyphWall.tsx";
import { Pix } from "./Pix.tsx";
import { pixelSize, Raster, startPainting, usePaint } from "./pixels.ts";
import { useMaking } from "./recipe.ts";
import { REPO } from "./repo.ts";
import { TextPane } from "./TextPane.tsx";
import { applyTheme, useTheme } from "./theme.ts";

const CAT: Place = { variant: null, codepoint: 0x1f408 };

/** The picked glyph is in the address, so there can be links to it: `#1F408`, `#bold/0040`. */
function readPlace(font: Cozette): Place {
  const parts = decodeURIComponent(location.hash.slice(1)).split("/");
  const digits = parts.pop() ?? "";
  const place = { variant: parts[0] ?? null, codepoint: parseInt(digits, 16) };
  return /^[\da-f]{1,6}$/i.test(digits) && sourceOf(font, place) ? place : CAT;
}

function usePlace(): [Place, (place: Place) => void] {
  const font = useFont();
  const [place, setPlace] = useState(() => readPlace(font));
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => {
    const listener = () => setPlace(readPlace(font));
    window.addEventListener("hashchange", listener);
    return () => window.removeEventListener("hashchange", listener);
  }, [font]);
  const pick = (next: Place) => {
    setPlace(next);
    clearTimeout(timer.current);
    const address = `#${next.variant ? `${encodeURIComponent(next.variant)}/` : ""}${hex(next.codepoint)}`;
    // Safari refuses more than a hundred of these in half a minute, which a held arrow key beats.
    timer.current = setTimeout(() => history.replaceState(null, "", address), 250);
  };
  return [place, pick];
}

function Panes() {
  const making = useMaking();
  const [place, pick] = usePlace();
  return (
    <main>
      <GlyphWall picked={place} onPick={pick} look={making.look} />
      <GlyphPane key={`${place.variant}/${place.codepoint}`} place={place} making={making} />
      <TextPane making={making} />
      <FontPane making={making} onPick={pick} />
    </main>
  );
}

function App() {
  const [theme, toggleTheme] = useTheme();
  const [font, setFont] = useState<Cozette | null>(null);
  const [problem, setProblem] = useState("");
  useEffect(() => {
    Cozette.load().then(setFont, (error: unknown) =>
      setProblem(error instanceof Error ? error.message : String(error)),
    );
  }, []);

  return (
    <Font.Provider value={font}>
      <header>
        <h1><Pix text="Cozette" scale={3} /></h1>
        <p>a 6x13 bitmap font for terminals and code</p>
        <nav aria-label="links">
          <a href={`${REPO}/releases/latest`}><Pix text="download" /></a>
          <a href={REPO}><Pix text="github" /></a>
          <a href={`${REPO}/blob/main/CHANGELOG.md`}><Pix text="changelog" /></a>
          <button type="button" class="link" onClick={toggleTheme}>
            <Pix text={theme === "dark" ? "day" : "night"} />
          </button>
        </nav>
      </header>
      <Band />
      <div class="sheet">
        {font && <Panes />}
        <Footer />
      </div>
      {!font && !problem && <p class="wait" role="status">fetching the glyphs…</p>}
      {problem && (
        <p class="wait error" role="alert">
          the font didn't load: {problem}. try again, or get it from <a href={`${REPO}/releases`}>the releases page</a>.
        </p>
      )}
    </Font.Provider>
  );
}

/** A line of color under the header. */
function Band() {
  const canvas = useRef<HTMLCanvasElement>(null);
  usePaint();
  useLayoutEffect(() => {
    const box = canvas.current!.parentElement!;
    const paint = () => {
      const raster = new Raster(Math.ceil(box.clientWidth / pixelSize()), 4);
      blend(raster, ["select", "accent", "lamp", "accent", "sky", "select"]);
      raster.show(canvas.current!);
    };
    paint();
    const observer = new ResizeObserver(paint);
    observer.observe(box);
    return () => observer.disconnect();
  });
  return <div class="band" aria-hidden="true"><canvas ref={canvas} /></div>;
}

const PACKAGES: [system: string, command: string][] = [
  ["arch", "yay -S cozette-otb"],
  ["void", "sudo xbps-install font-cozette"],
  ["freebsd", "pkg install cozette"],
];

const CONTRIBUTORS: [name: string, url: string][] = [
  ["autumn", "https://github.com/auctumnus"],
  ...[
    "cpkio", "dariof4", "klinegareth", "sungodmoth", "yoshiyoshyosh", "bluetoad07", "PhMajerus",
    "theridane", "supersurviveur", "breitnw", "kachick", "Eejit43", "WhyNotHugo", "Mogwump",
  ].map((name): [string, string] => [name, `https://github.com/${name}`]),
  ["estradiol enantate", "https://en.wikipedia.org/wiki/Estradiol_enantate"],
];

function Footer() {
  return (
    <footer>
      <dl>
        {PACKAGES.map(([system, command]) => (
          <div key={system}><dt><Pix text={system} /></dt><dd><code>{command}</code></dd></div>
        ))}
      </dl>
      <p>
        by <a href="https://github.com/the-moonwitch">samhain</a>, with{" "}
        {CONTRIBUTORS.map(([name, url], index) => (
          <span key={name}>
            {index > 0 && (index === CONTRIBUTORS.length - 1 ? " and " : ", ")}
            <a href={url}>{name}</a>
          </span>
        ))}
        . <a href="https://github.com/ym1234">ym1234</a> helped with the font tables. based
        on <a href="https://www.dcmembers.com/jibsen/download/61/">Dina</a>, which is based
        on <a href="https://github.com/bluescan/proggyfonts">Proggy</a>, and inspired
        by <a href="https://github.com/romeovs/creep">Creep</a>. colors
        from <a href="https://madoromi.moonwit.ch">madoromi</a>.{" "}
        <a href={`${REPO}/blob/main/LICENSE`}>MIT license</a>.
      </p>
    </footer>
  );
}

applyTheme();
startPainting();
render(<App />, document.getElementById("app")!);
