import type { ComponentChildren } from "preact";
import { Pix } from "./Pix.tsx";

interface Props {
  id: string;
  title: string;
  about: ComponentChildren;
  children: ComponentChildren;
}

export function Section({ id, title, about, children }: Props) {
  return (
    <section id={id} class="part" aria-labelledby={`${id}-title`}>
      <div class="opening">
        <h2 id={`${id}-title`}><Pix text={title} scale={2} /></h2>
        <p>{about}</p>
      </div>
      {children}
    </section>
  );
}
