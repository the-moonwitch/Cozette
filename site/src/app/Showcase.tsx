import type { ComponentChildren } from "preact";
import { useMemo } from "preact/hooks";
import { useFont } from "./font.ts";
import { looksOf } from "./lookup.ts";
import { Print } from "./Print.tsx";
import { SHOWN } from "./samples.ts";
import { Section } from "./Section.tsx";

/** What the font looks like, before anyone has to touch anything. */
export function Showcase() {
  const font = useFont();
  const looks = useMemo(() => looksOf(font), [font]);

  return (
    <Section
      id="look"
      title="see it"
      about={`6 × 13 px per cell · ${font.glyphs.size.toLocaleString("en")} glyphs`}
    >
      <div class="shows">
        <div class="duo">
          <Show about="ascii"><Print content={SHOWN.letters} scale={2} /></Show>
          <Show about="powerline, apl, box drawing, braille"><Print content={SHOWN.shell} scale={1} /></Show>
        </div>
        <div class="duo">
          <Show about="code"><Print content={SHOWN.code} scale={1} /></Show>
          <div class="stack">
            <Show about="latin, cyrillic, greek, ipa, kana"><Print content={SHOWN.languages} scale={1} /></Show>
            <Show about="emoji and icons"><Print content={SHOWN.pictures} scale={1} /></Show>
          </div>
        </div>
        <div class="styles">
          <Show about="regular"><Print content={SHOWN.style} scale={2} /></Show>
          <Show about="bold"><Print content={SHOWN.style} scale={2} lookup={looks.bold} /></Show>
          <Show about="ligatures"><Print content={SHOWN.style} scale={2} ligatures={looks.ligatures} /></Show>
          {looks.alternates.map(({ name, lookup }) => (
            <Show key={name} about={name}><Print content={SHOWN.style} scale={2} lookup={lookup} /></Show>
          ))}
        </div>
      </div>
    </Section>
  );
}

function Show({ about, children }: { about: string; children: ComponentChildren }) {
  return (
    <figure>
      {children}
      <figcaption>{about}</figcaption>
    </figure>
  );
}
