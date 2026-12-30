import { Pix } from "./Pix.tsx";

const github = (name: string): [string, string] => [name, `https://github.com/${name}`];

const CONTRIBUTORS: [name: string, url: string][] = [
  ["autumn", "https://github.com/auctumnus"],
  ...[
    "cpkio", "dariof4", "klinegareth", "sungodmoth", "yoshiyoshyosh", "bluetoad07", "PhMajerus",
    "theridane", "supersurviveur", "breitnw", "kachick", "Eejit43", "WhyNotHugo", "Mogwump",
  ].map(github),
  ["estradiol enantate", "https://en.wikipedia.org/wiki/Estradiol_enantate"],
];

export function Footer() {
  return (
    <footer>
      <div>
        <h2><Pix text="made by" /></h2>
        <p>
          <a href="https://github.com/the-moonwitch">samhain</a>, with contributions from{" "}
          {CONTRIBUTORS.map(([name, url], index) => (
            <span key={name}>
              {index > 0 && (index === CONTRIBUTORS.length - 1 ? " and " : ", ")}
              <a href={url}>{name}</a>
            </span>
          ))}
          . massive thanks to <a href="https://github.com/ym1234">ym1234</a> for help with the font tables.
        </p>
      </div>
      <div>
        <h2><Pix text="based on" /></h2>
        <p>
          <a href="https://www.dcmembers.com/jibsen/download/61/">Dina</a>, which is based on{" "}
          <a href="https://github.com/bluescan/proggyfonts">Proggy</a>, and heavily inspired by{" "}
          <a href="https://github.com/romeovs/creep">Creep</a>.
        </p>
      </div>
      <div>
        <h2><Pix text="license" /></h2>
        <p>
          <a href="https://github.com/the-moonwitch/Cozette/blob/main/LICENSE">MIT</a>, © 2020
          Samhain and contributors. everything is{" "}
          <a href="https://github.com/the-moonwitch/Cozette">on github</a>, this page too.
        </p>
      </div>
    </footer>
  );
}
