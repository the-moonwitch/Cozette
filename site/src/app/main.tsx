import { type FunctionComponent, render } from "preact";
import { useEffect, useLayoutEffect, useState } from "preact/hooks";
import { Cozette } from "../builder.ts";
import { Browser } from "./Browser.tsx";
import { Customizer } from "./Customizer.tsx";
import { Editor } from "./Editor.tsx";
import { Font } from "./font.ts";
import { Footer } from "./Footer.tsx";
import { Home } from "./Home.tsx";
import { Pix } from "./Pix.tsx";
import { narrowerThan, startPainting } from "./pixels.ts";
import { link, type Route, useRoute } from "./route.ts";
import { Scene } from "./Scene.tsx";
import { applyTheme, useTheme } from "./theme.ts";

const VIEWS: [view: Route["view"], name: string, View: FunctionComponent][] = [
  ["home", "try", Home],
  ["glyphs", "glyphs", Browser],
  ["build", "build", Customizer],
  ["edit", "edit", Editor],
];

function App() {
  const { view } = useRoute();
  const [theme, toggleTheme] = useTheme();
  const [font, setFont] = useState<Cozette | null>(null);
  const [problem, setProblem] = useState("");
  const [, name, View] = VIEWS.find(([other]) => other === view)!;

  useEffect(() => {
    Cozette.load().then(setFont, (error: unknown) =>
      setProblem(error instanceof Error ? error.message : String(error)),
    );
  }, []);
  useLayoutEffect(() => {
    document.title = view === "home" ? "Cozette, a cozy bitmap font" : `${name} · Cozette`;
    scrollTo(0, 0);
  }, [view]);

  return (
    <Font.Provider value={font}>
      <a class="skip" href="#main" onClick={(event) => {
        // The hash is taken by the views.
        event.preventDefault();
        document.getElementById("main")!.focus();
      }}>
        skip to the content
      </a>
      <header>
        <nav aria-label="site">
          {view !== "home" && (
            <a class="home" href={link({})}><Pix silent text="♡  " /><Pix text="Cozette" /></a>
          )}
          {VIEWS.map(([other, name]) => (
            <a key={other} href={link({ view: other })} aria-current={other === view ? "page" : undefined}>
              <Pix text={name} />
            </a>
          ))}
        </nav>
        <button
          type="button"
          class="button quiet"
          aria-label={theme === "dark" ? "turn the lamp off (light theme)" : "turn the lamp on (dark theme)"}
          onClick={toggleTheme}
        >
          <Pix silent text={theme === "dark" ? "☀  day" : "☾  night"} />
        </button>
      </header>
      <main id="main" tabIndex={-1} data-view={view}>
        {view === "home" && (
          <div class="desk">
            <div class="intro">
              <h1><Pix text="Cozette" scale={narrowerThan(60) ? 6 : 8} /></h1>
              <p>a bitmap programming font optimized for coziness.</p>
            </div>
            {font && <Scene theme={theme} onLamp={toggleTheme} />}
          </div>
        )}
        {font && <View />}
        {!font && !problem && <p role="status">fetching the glyphs…</p>}
        {problem && (
          <p class="error" role="alert">
            the font didn't load: {problem}. try again, or get it from{" "}
            <a href="https://github.com/the-moonwitch/Cozette/releases">the releases page</a>.
          </p>
        )}
      </main>
      <Footer />
    </Font.Provider>
  );
}

applyTheme();
startPainting();
render(<App />, document.getElementById("app")!);
