import { useEffect, useState } from "preact/hooks";
import type { Cozette, Edit, Glyph, GlyphInfo } from "../builder.ts";
import { same } from "./glyph.ts";
import { recall, remember } from "./stored.ts";

export interface Place {
  /** Null for the base font. */
  variant: string | null;
  codepoint: number;
}

/** A glyph someone has drawn on. */
interface Doc extends Place {
  /** Every state since the font's own, oldest first. */
  history: Glyph[];
  /** Which of those is current; the ones after it can be redone. */
  at: number;
}

const KEY = "edits";
const STEPS = 100;

let docs = load();
let kept = true;
const listeners = new Set<() => void>();

function load(): Doc[] {
  const saved = recall<unknown>(KEY, []);
  const whole = (value: unknown) => Number.isInteger(value);
  const isGlyph = (glyph: Glyph | null) =>
    whole(glyph?.advance) && whole(glyph?.left) && whole(glyph?.top) && whole(glyph?.width) &&
    Array.isArray(glyph?.rows) && glyph.rows.every(whole);
  const isDoc = (doc: Doc | null) =>
    whole(doc?.codepoint) && Array.isArray(doc?.history) && doc.history.every(isGlyph) &&
    doc.history[doc.at] !== undefined;
  // Written by an older version of the page, or by hand.
  return Array.isArray(saved) ? saved.filter(isDoc) : [];
}

function set(next: Doc[]) {
  docs = next;
  kept = remember(KEY, docs);
  listeners.forEach((listener) => listener());
}

// The same page in another tab shouldn't overwrite what's drawn in this one, or the reverse.
window.addEventListener("storage", ({ key }) => {
  if (key !== `cozette.${KEY}`) return;
  docs = load();
  listeners.forEach((listener) => listener());
});

export const sameplace = (a: Place, b: Place) => a.variant === b.variant && a.codepoint === b.codepoint;

const docAt = (place: Place) => docs.find((doc) => sameplace(doc, place));

export function sourceOf(font: Cozette, { variant, codepoint }: Place): GlyphInfo | undefined {
  return (variant === null ? font.glyphs : font.variants.get(variant))?.get(codepoint);
}

/** The glyph the way it's drawn now. */
export function glyphAt(font: Cozette, place: Place): Glyph | undefined {
  const doc = docAt(place);
  return doc ? doc.history[doc.at] : sourceOf(font, place)?.glyph;
}

/** How many steps there are to undo and to redo. */
export function stepsAt(place: Place): [back: number, forward: number] {
  const doc = docAt(place);
  return doc ? [doc.at, doc.history.length - 1 - doc.at] : [0, 0];
}

/** `ongoing` folds the change into the one before it, so undo takes back a whole stroke. */
export function change(font: Cozette, { variant, codepoint }: Place, glyph: Glyph, ongoing = false) {
  const place = { variant, codepoint };
  const source = sourceOf(font, place);
  if (!source) return;
  const doc = docAt(place) ?? { ...place, history: [source.glyph], at: 0 };
  if (same(doc.history[doc.at]!, glyph)) return;
  const history = [...doc.history.slice(0, ongoing ? doc.at : doc.at + 1), glyph].slice(-STEPS);
  const next = { ...doc, history, at: history.length - 1 };
  set([...docs.filter((other) => !sameplace(other, place)), next]);
}

export const step = (place: Place, by: number) =>
  set(docs.map((doc) =>
    sameplace(doc, place)
      ? { ...doc, at: Math.max(0, Math.min(doc.history.length - 1, doc.at + by)) }
      : doc,
  ));

export function useDocs(): { docs: Doc[]; kept: boolean } {
  const [, render] = useState(0);
  useEffect(() => {
    const listener = () => render((count) => count + 1);
    listeners.add(listener);
    return () => void listeners.delete(listener);
  }, []);
  return { docs, kept };
}

/** The drawings that are different from the font's. */
export function changed(font: Cozette, all: Doc[]): Edit[] {
  return all.flatMap(({ variant, codepoint, history, at }) => {
    const source = sourceOf(font, { variant, codepoint });
    const glyph = history[at]!;
    return source && !same(source.glyph, glyph) ? [{ variant, codepoint, glyph }] : [];
  });
}
