import { render } from "preact";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "preact/hooks";
import { Cozette } from "../builder.ts";
import { type Place, sourceOf } from "./edits.ts";
import { Font, useFont } from "./font.ts";
import { FontPane } from "./FontPane.tsx";
import { hex } from "./glyph.ts";
import { GlyphPane } from "./GlyphPane.tsx";
import { GlyphWall } from "./GlyphWall.tsx";
import { isPart } from "./Guide.tsx";
import { Night } from "./Hero.tsx";
import { Pix } from "./Pix.tsx";
import { startPainting } from "./pixels.ts";
import { useMaking } from "./recipe.ts";
import { REPO } from "./repo.ts";
import { Section } from "./Section.tsx";
import { Showcase } from "./Showcase.tsx";
import { TextPane } from "./TextPane.tsx";
import { applyTheme, useTheme } from "./theme.ts";

const CAT: Place = { variant: null, codepoint: 0x1f408 };

/** The picked glyph is in the address, so there can be links to it: `#1F408`, `#bold/0040`. */
function readPlace(font: Cozette): Place | null {
  let parts: string[];
  try {
    parts = decodeURIComponent(location.hash.slice(1)).split("/");
  } catch {
    // Anyone can write a `%` in a link.
    return null;
  }
  const digits = parts.pop() ?? "";
  const place = { variant: parts[0] ?? null, codepoint: parseInt(digits, 16) };
  return /^[\da-f]{1,6}$/i.test(digits) && sourceOf(font, place)?.glyph.rows.length ? place : null;
}

const goTo = (id: string, behavior: ScrollBehavior = "auto") =>
  document.getElementById(id)?.scrollIntoView({ behavior });

function usePlace(): [Place, (place: Place) => void] {
  const font = useFont();
  const [place, setPlace] = useState(() => readPlace(font) ?? CAT);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useLayoutEffect(() => {
    // The browser looked for the part before there was one.
    const part = location.hash.slice(1);
    if (readPlace(font)) goTo("glyphs", "instant");
    else if (isPart(part)) goTo(part, "instant");
    const listener = () => {
      clearTimeout(timer.current);
      const linked = readPlace(font);
      if (!linked) return;
      setPlace(linked);
      goTo("glyphs");
    };
    window.addEventListener("hashchange", listener);
    return () => {
      clearTimeout(timer.current);
      window.removeEventListener("hashchange", listener);
    };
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
  // None of this changes with the font that's being made, and drawing it takes a while.
  const night = useMemo(() => <Night />, []);
  const showcase = useMemo(() => <Showcase />, []);
  return (
    <>
      {night}
      <main>
        {showcase}
        <TextPane making={making} />
        <FontPane
          making={making}
          onPick={(drawing) => {
            pick(drawing);
            goTo("glyphs");
          }}
        />
        <Section
          id="glyphs"
          title="glyphs"
          about="select a glyph to edit it. the download includes your edits by default."
        >
          <div class="drawers">
            <GlyphWall picked={place} onPick={pick} making={making} />
            <GlyphPane key={`${place.variant}/${place.codepoint}`} place={place} making={making} />
          </div>
        </Section>
      </main>
    </>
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
      <nav class="links" aria-label="links">
        <a href={REPO}><Pix text="github" /></a>
        <a href={`${REPO}/blob/main/CHANGELOG.md`}><Pix text="changelog" /></a>
        <button type="button" class="link" onClick={toggleTheme}>
          <Pix text={theme === "dark" ? "day" : "night"} />
        </button>
      </nav>
      {font && <Panes />}
      {font && <Footer />}
      {!font && !problem && <p class="wait" role="status">fetching the glyphs…</p>}
      {problem && (
        <p class="wait error" role="alert">
          the font didn't load: {problem}. try again, or get it from <a href={`${REPO}/releases`}>the releases page</a>.
        </p>
      )}
    </Font.Provider>
  );
}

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
