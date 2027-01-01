import { useState } from "preact/hooks";
import { Alternates, Choices, Toggle } from "./controls.tsx";
import type { Making } from "./recipe.ts";
import { SAMPLES } from "./samples.ts";
import { Screen } from "./Screen.tsx";
import { Section } from "./Section.tsx";

/** Something to read in the font, or to type over. */
export function TextPane({ making }: { making: Making }) {
  const { settings, choices, set, face } = making;
  const [content, setContent] = useState(SAMPLES[0]![1]);
  const [scale, setScale] = useState(1);
  const sample = SAMPLES.find(([, sample]) => sample === content)?.[0] ?? "";
  return (
    <Section id="try" title="try it" about="type or paste your own text.">
      <div class="text">
        <div class="bar">
          <Choices
            label="sample"
            options={SAMPLES.map(([name]): [string, string] => [name, name])}
            value={sample}
            usual={SAMPLES[0]![0]}
            onChange={(name) => setContent(SAMPLES.find(([other]) => other === name)![1])}
          />
          <Choices
            label="size"
            options={[1, 2, 3].map((size): [number, string] => [size, `${size}x`])}
            value={scale}
            usual={1}
            onChange={setScale}
          />
        </div>
        <Screen
          content={content}
          onContent={setContent}
          lookup={face.lookup}
          ligatures={face.ligatures}
          scale={settings.doubled ? 2 * scale : scale}
          label="sample text in your font"
        />
        <fieldset class="chips">
          <legend class="sr">style</legend>
          {(choices.weight || settings.weight === "both") && (
            <Toggle label="bold" checked={face.bold} onChange={making.setBold} />
          )}
          {choices.ligatures && (
            <Toggle label="ligatures" usual checked={settings.ligatures} onChange={(ligatures) => set({ ligatures })} />
          )}
          <Alternates chosen={settings.alternates} onChange={(alternates) => set({ alternates })} />
        </fieldset>
      </div>
    </Section>
  );
}
