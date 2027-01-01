import { useEffect, useRef, useState } from "preact/hooks";
import { useFont } from "./font.ts";
import { Pix } from "./Pix.tsx";

interface ChoicesProps<T extends string | number> {
  label: string;
  options: [value: T, label: string][];
  value: T;
  /** The one it starts with. */
  usual: NoInfer<T>;
  onChange(value: NoInfer<T>): void;
}

export function Choices<T extends string | number>({ label, options, value, usual, onChange }: ChoicesProps<T>) {
  return (
    <fieldset class="choices">
      <legend class="sr">{label}</legend>
      {options.map(([option, text]) => (
        <label key={option} class="choice" data-usual={option === usual || undefined}>
          <input
            type="radio"
            name={label}
            checked={option === value}
            onChange={() => onChange(option)}
          />
          <Pix text={text} />
        </label>
      ))}
    </fieldset>
  );
}

interface ToggleProps {
  label: string;
  checked: boolean;
  /** Marks what's on if nobody changes anything. */
  usual?: boolean;
  onChange(checked: boolean): void;
}

export function Toggle({ label, checked, usual, onChange }: ToggleProps) {
  return (
    <label class="toggle" data-usual={usual}>
      <input
        type="checkbox"
        checked={checked}
        onChange={(event) => onChange(event.currentTarget.checked)}
      />
      <Pix silent text={checked ? "[x]" : "[ ]"} />
      <Pix text={label} />
    </label>
  );
}

interface AlternatesProps {
  chosen: string[];
  onChange(chosen: string[]): void;
}

/** A toggle for each of the font's alternates. */
export function Alternates({ chosen, onChange }: AlternatesProps) {
  const font = useFont();
  return (
    <>
      {font.alternates.map((name) => (
        <Toggle
          key={name}
          label={name}
          checked={chosen.includes(name)}
          onChange={(on) => onChange(on ? [...chosen, name] : chosen.filter((other) => other !== name))}
        />
      ))}
    </>
  );
}

interface CopyProps {
  text: string;
  label: string;
  disabled?: boolean;
}

export function Copy({ text, label, disabled }: CopyProps) {
  const [said, say] = useState("");
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(text);
      say("copied");
    } catch {
      say("couldn't copy");
    }
    clearTimeout(timer.current);
    timer.current = setTimeout(() => say(""), 1600);
  };
  return (
    <button type="button" class="button" disabled={disabled} onClick={copy}>
      <Pix text={said || label} />
      <span class="sr" role="status">{said}</span>
    </button>
  );
}

export function save(fileName: string, content: Uint8Array<ArrayBuffer>) {
  const url = URL.createObjectURL(new Blob([content], { type: "application/octet-stream" }));
  Object.assign(document.createElement("a"), { href: url, download: fileName }).click();
  // Safari reads the blob after the click returns.
  setTimeout(() => URL.revokeObjectURL(url), 60_000);
}

export function sizeOf(bytes: number): string {
  if (bytes < 1000) return `${bytes} bytes`;
  if (bytes < 1_000_000) return `${Math.round(bytes / 1000)} kB`;
  return `${(bytes / 1_000_000).toFixed(1)} MB`;
}
