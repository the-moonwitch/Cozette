import { useMemo, useState } from "preact/hooks";
import { Choices, Toggle } from "./controls.tsx";
import { useFont } from "./font.ts";
import { ligaturesFor, lookupFor } from "./lookup.ts";
import { Pix } from "./Pix.tsx";
import { narrowerThan } from "./pixels.ts";
import { SAMPLES } from "./samples.ts";
import { Screen } from "./Screen.tsx";
import { useStored } from "./stored.ts";
import type { Styled } from "./text.ts";

export function Demo() {
  const font = useFont();
  const [open, setOpen] = useState(SAMPLES[0]!.id);
  const [typed, setTyped] = useState<Record<string, Styled>>({});
  const [scale, setScale] = useStored("scale", narrowerThan(44) ? 1 : 2);
  const [bold, setBold] = useState(false);
  const [alternates, setAlternates] = useState<string[]>([]);
  const [joined, setJoined] = useState(false);
  const lookup = useMemo(() => lookupFor(font, { bold, alternates }), [font, bold, alternates]);
  const ligatures = useMemo(
    () => (joined ? ligaturesFor(font, lookup, bold) : undefined),
    [font, lookup, bold, joined],
  );

  const sample = SAMPLES.find(({ id }) => id === open)!;
  const content = typed[open] ?? sample.start;

  return (
    <section class="demo" aria-labelledby="try">
      <div class="bar">
        <h2 id="try"><Pix text="try it" scale={2} /></h2>
        <p class="aside">type anything, it's a real text field.</p>
      </div>
      <div class="bar">
        <Choices
          label="sample"
          options={SAMPLES.map(({ id, title }): [string, string] => [id, title])}
          value={open}
          onChange={setOpen}
        />
        <Choices
          label="size"
          options={[1, 2, 3, 4].map((size): [number, string] => [size, `${size}x`])}
          value={scale}
          onChange={setScale}
        />
      </div>
      <Screen
        content={content}
        onContent={(next) => setTyped({ ...typed, [open]: sample.edit(content, next.text) })}
        lookup={lookup}
        ligatures={ligatures}
        scale={scale}
        label="text to try cozette with"
      />
      <div class="bar">
        <Choices
          label="weight"
          options={[["regular", "regular"], ["bold", "bold"]]}
          value={bold ? "bold" : "regular"}
          onChange={(weight) => setBold(weight === "bold")}
        />
        {font.alternates.map((name) => (
          <Toggle
            key={name}
            label={name}
            checked={alternates.includes(name)}
            onChange={(on) =>
              setAlternates(on ? [...alternates, name] : alternates.filter((other) => other !== name))
            }
          />
        ))}
        <Toggle label="ligatures" checked={joined} onChange={setJoined} />
        <button
          type="button"
          class="button quiet"
          disabled={!typed[open]}
          onClick={() => setTyped(Object.fromEntries(Object.entries(typed).filter(([id]) => id !== open)))}
        >
          <Pix text="start over" />
        </button>
      </div>
    </section>
  );
}
