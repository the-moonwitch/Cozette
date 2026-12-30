import { useEffect, useState } from "preact/hooks";
import type { Cozette, Edit, Glyph, GlyphInfo } from "../builder.ts";
import { same } from "./glyph.ts";
import { recall, remember } from "./stored.ts";

/** A glyph open in the editor. */
export interface Doc {
  variant: string | null;
  codepoint: number;
  /** Every state since it was opened, oldest first. */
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

type Place = Pick<Doc, "variant" | "codepoint">;

const isAt = (place: Place) => (doc: Doc) =>
  doc.variant === place.variant && doc.codepoint === place.codepoint;

export const glyphOf = (doc: Doc): Glyph => doc.history[doc.at]!;

export function sourceOf(font: Cozette, { variant, codepoint }: Place): GlyphInfo | undefined {
  return (variant === null ? font.glyphs : font.variants.get(variant))?.get(codepoint);
}

export function open(font: Cozette, place: Place) {
  const source = sourceOf(font, place);
  if (!source || docs.some(isAt(place))) return;
  const { variant, codepoint } = place;
  set([...docs, { variant, codepoint, history: [source.glyph], at: 0 }]);
}

export const close = (place: Place) => set(docs.filter((doc) => !isAt(place)(doc)));

export const reopen = (doc: Doc) => set([...docs.filter((other) => !isAt(doc)(other)), doc]);

const update = (place: Place, change: (doc: Doc) => Doc) =>
  set(docs.map((doc) => (isAt(place)(doc) ? change(doc) : doc)));

/** `ongoing` folds the change into the one before it, so undo takes back a whole stroke. */
export function change(place: Place, glyph: Glyph, ongoing = false) {
  update(place, (doc) => {
    if (same(glyphOf(doc), glyph)) return doc;
    const history = [...doc.history.slice(0, ongoing ? doc.at : doc.at + 1), glyph].slice(-STEPS);
    return { ...doc, history, at: history.length - 1 };
  });
}

export const step = (place: Place, by: number) =>
  update(place, (doc) => ({
    ...doc,
    at: Math.max(0, Math.min(doc.history.length - 1, doc.at + by)),
  }));

export function useDocs(): { docs: Doc[]; kept: boolean } {
  const [, render] = useState(0);
  useEffect(() => {
    const listener = () => render((count) => count + 1);
    listeners.add(listener);
    return () => void listeners.delete(listener);
  }, []);
  return { docs, kept };
}

/** The open glyphs that are different from the font's. */
export function changed(font: Cozette, all: Doc[]): Edit[] {
  return all.flatMap((doc) => {
    const source = sourceOf(font, doc);
    const glyph = glyphOf(doc);
    if (!source || same(source.glyph, glyph)) return [];
    return [{ variant: doc.variant, codepoint: doc.codepoint, glyph }];
  });
}
