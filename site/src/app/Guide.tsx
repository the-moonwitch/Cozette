import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { Pix } from "./Pix.tsx";

/** Every part of the page, with a moon that's fuller the further down it is. */
const PARTS: [id: string, name: string, moon: string][] = [
  ["top", "cozette", "○"],
  ["look", "see it", "◔"],
  ["try", "try it", "◑"],
  ["get", "get it", "◕"],
  ["glyphs", "glyphs", "●"],
];

export const isPart = (id: string) => PARTS.some(([part]) => part === id);

/** Says where on the page you are, and gets you elsewhere. */
export function Guide() {
  const nav = useRef<HTMLElement>(null);
  const [current, setCurrent] = useState(0);
  // On narrow screens it stays at the top, in as many rows as it needs. The page keeps clear of that.
  useLayoutEffect(() => {
    const measure = () =>
      document.documentElement.style.setProperty("--guide", `${nav.current!.clientHeight}px`);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(nav.current!);
    return () => observer.disconnect();
  }, []);
  useEffect(() => {
    const look = () => {
      const line = innerHeight * 0.4;
      const tops = PARTS.map(([id]) => document.getElementById(id)!.getBoundingClientRect().top - line);
      const atEnd = Math.ceil(scrollY + innerHeight) >= document.documentElement.scrollHeight;
      const at = atEnd ? PARTS.length - 1 : Math.max(0, tops.findLastIndex((top) => top <= 0));
      const next = tops[at + 1];
      const within = next === undefined || atEnd ? 0 : -tops[at]! / (next - tops[at]!);
      nav.current!.style.setProperty("--at", String((at + Math.max(0, within)) / (PARTS.length - 1)));
      setCurrent(at);
    };
    look();
    addEventListener("scroll", look, { passive: true });
    const observer = new ResizeObserver(look);
    observer.observe(document.body);
    return () => {
      removeEventListener("scroll", look);
      observer.disconnect();
    };
  }, []);
  return (
    <nav class="guide" aria-label="on this page" ref={nav}>
      <ol>
        {PARTS.map(([id, name, moon], index) => (
          <li key={id}>
            <a href={`#${id}`} aria-current={index === current ? "location" : undefined}>
              {/* They're wider than a cell, so they need the space. */}
              <Pix silent text={`${moon} `} scale={2} />
              <Pix text={name} />
            </a>
          </li>
        ))}
      </ol>
    </nav>
  );
}
