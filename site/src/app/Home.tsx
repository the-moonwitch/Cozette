import { Demo } from "./Demo.tsx";
import { Pix } from "./Pix.tsx";
import { link } from "./route.ts";
import { useFont } from "./font.ts";

const RELEASES = "https://github.com/the-moonwitch/Cozette/releases/latest";

/** What's worth knowing is in there, with a search that shows the rest of it. */
const INSIDE: [name: string, query: string, sample: string][] = [
  ["powerline", "pl", "\u{e0b0}\u{e0b1}\u{e0b2}\u{e0b3}\u{e0b4}\u{e0b6} \u{e0a0}\u{e0a1}\u{e0a2}\u{e0a3} \u{e0b8}\u{e0ba}\u{e0bc}\u{e0be}"],
  ["nerd font icons", "fa", "\u{f07b} \u{f015} \u{f0f4} \u{f1d3} \u{f188} \u{f0e7} \u{e606} \u{e7a8} \u{e7c5} \u{f17c}"],
  ["boxes", "box drawings", "┌─┬─┐╔═╦═╗╭┄┄╮┏━┳━┓"],
  ["braille", "braille", "⣀⣠⣤⣴⣶⣾⣿⣷⣶⣦⣤⣄⣀⡀⢀⣀⣠⣤⣄⣀"],
  ["cyrillic", "cyrillic", "Съешь ещё булок"],
  ["ipa", "ipa", "ðə ˈkəʊzi ˈmuːnwɪtʃ"],
  ["kana", "hiragana", "いろはにほへと"],
  ["apl, bqn, uiua", "apl", "⍋⍒⌽⊖⍟⍣⍤ ⌾⎉⚇ ⍥⊝∺⍚"],
  ["emoji", "cat", "🐈🌙🍵📚🌵🎹🐦🏮🌲🍄"],
];

export function Home() {
  const font = useFont();
  return (
    <>
      <Demo />
      <div class="split even">
        <section aria-labelledby="inside">
          <h2 id="inside"><Pix text="what's in it" scale={2} /></h2>
          <p>
            a cell is 6 by 13 pixels. wide characters get two.{" "}
            <a href={link({ view: "glyphs" })}>see all {font.glyphs.size.toLocaleString("en")} glyphs</a>.
          </p>
          <ul class="inside">
            {INSIDE.map(([name, query, sample]) => (
              <li key={name}>
                <a href={link({ view: "glyphs", query })}>
                  <Pix text={name} />
                  <Pix silent text={sample} scale={2} />
                </a>
              </li>
            ))}
          </ul>
        </section>
        <section aria-labelledby="get">
          <h2 id="get"><Pix text="get it" scale={2} /></h2>
          <p>
            <a href={RELEASES}>download Cozette</a> or{" "}
            <a href={link({ view: "build" })}>build your own</a>. there are also packages for:
          </p>
          <dl class="packages">
            <div><dt><Pix text="arch" /></dt><dd><code>yay -S cozette-otb</code></dd></div>
            <div><dt><Pix text="void" /></dt><dd><code>sudo xbps-install font-cozette</code></dd></div>
            <div><dt><Pix text="freebsd" /></dt><dd><code>pkg install cozette</code></dd></div>
          </dl>
          <p>
            if your terminal supports <code>.otb</code>, use it. you get exactly the pixels you see here.
            for vs code and other apps that can't use bitmap fonts, try CozetteVector at 13 px
            or a multiple of 13.
          </p>
          <p>
            missing a character? <a href="https://github.com/the-moonwitch/Cozette/issues/new">ask for it</a>.
            don't like how one looks? <a href={link({ view: "edit" })}>redraw it here</a>.
          </p>
        </section>
      </div>
    </>
  );
}
