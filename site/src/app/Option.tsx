import type { ComponentChildren } from "preact";
import { useId } from "preact/hooks";
import { Pix } from "./Pix.tsx";

interface Props {
  type: "radio" | "checkbox";
  /** Radio buttons with the same one belong together. */
  name?: string;
  label: string;
  checked: boolean;
  /** Marks what a font has if nobody changes anything. */
  usual?: boolean;
  /** What it's for. */
  about?: string;
  onChange(checked: boolean): void;
  /** What it looks like. */
  children: ComponentChildren;
}

/** Something to choose, with a preview. */
export function Option({ type, name, label, checked, usual, about, onChange, children }: Props) {
  const [on, off] = type === "radio" ? ["(•)", "( )"] : ["[x]", "[ ]"];
  const id = useId();
  return (
    <label class="option" data-usual={usual}>
      <input
        type={type}
        name={name}
        checked={checked}
        aria-label={usual ? `${label}, default` : label}
        aria-describedby={about && id}
        onChange={(event) => onChange(event.currentTarget.checked)}
      />
      <span class="title">
        <Pix silent text={checked ? on! : off!} />
        <Pix text={label} />
        {usual && <Usual />}
      </span>
      {children}
      {about && <small id={id}>{about}</small>}
    </label>
  );
}

export const Usual = () => <small class="usual">default</small>;
