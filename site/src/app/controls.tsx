import type { ComponentChildren } from "preact";
import { useEffect, useRef, useState } from "preact/hooks";
import { Pix } from "./Pix.tsx";

interface ChoicesProps<T extends string | number> {
  label: string;
  options: [value: T, label: string][];
  value: T;
  onChange(value: NoInfer<T>): void;
}

export function Choices<T extends string | number>({ label, options, value, onChange }: ChoicesProps<T>) {
  return (
    <fieldset class="choices">
      <legend class="sr">{label}</legend>
      {options.map(([option, text]) => (
        <label key={option} class="choice">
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
  onChange(checked: boolean): void;
  disabled?: boolean;
  children?: ComponentChildren;
}

export function Toggle({ label, checked, onChange, disabled, children }: ToggleProps) {
  return (
    <label class="toggle" data-disabled={disabled || undefined}>
      <input
        type="checkbox"
        checked={checked}
        disabled={disabled}
        onChange={(event) => onChange(event.currentTarget.checked)}
      />
      <Pix silent text={checked ? "[x]" : "[ ]"} />
      <span>
        <Pix text={label} />
        {children && <small>{children}</small>}
      </span>
    </label>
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

export function save(fileName: string, content: Uint8Array | string) {
  const type = typeof content === "string" ? "text/plain" : "application/octet-stream";
  const url = URL.createObjectURL(new Blob([content as BlobPart], { type }));
  Object.assign(document.createElement("a"), { href: url, download: fileName }).click();
  // Safari reads the blob after the click returns.
  setTimeout(() => URL.revokeObjectURL(url), 60_000);
}

export function sizeOf(bytes: number): string {
  if (bytes < 1000) return `${bytes} bytes`;
  if (bytes < 1_000_000) return `${Math.round(bytes / 1000)} kB`;
  return `${(bytes / 1_000_000).toFixed(1)} MB`;
}
