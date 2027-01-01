import { useEffect, useState } from "preact/hooks";
import type { Cozette, Edit, Glyph, GlyphInfo } from "../builder.ts";
import { isGlyph, same } from "./glyph.ts";
import { onRemembered, recall, remember, remembered } from "./stored.ts";

export interface Place {
  /** Null for the base font. */
  variant: string | null;
  codepoint: number;
}

/** A glyph someone has drawn on. */
interface Doc extends Place {
  /** Every state since the font's own, oldest first. Null is whatever the font has. */
  history: (Glyph | null)[];
  /** Which of those is current; the ones after it can be redone. */
  at: number;
}

/** By what they're stored as. */
type Docs = ReadonlyMap<string, Doc>;

const STEPS = 100;

// One for each drawing, so that two tabs can draw on different glyphs at the same time.
const keyOf = ({ variant, codepoint }: Place) => `edit/${variant ?? ""}/${codepoint}`;

let docs: Docs = new Map(remembered().flatMap((key) => {
  const doc = load(key);
  return doc ? [[key, doc]] : [];
}));
/** The keys of what the browser didn't keep. */
let unsaved = new Set<string>();
const listeners = new Set<() => void>();

/** Null if there's no drawing there, or one that this page couldn't have made. */
function load(key: string): Doc | null {
  const doc = recall<Doc | null>(key, null);
  return Number.isInteger(doc?.codepoint) && keyOf(doc!) === key && Number.isInteger(doc!.at) &&
    Array.isArray(doc!.history) && doc!.history.every((glyph) => glyph === null || isGlyph(glyph)) &&
    doc!.history[doc!.at] !== undefined
    ? doc
    : null;
}

function save(doc: Doc) {
  const key = keyOf(doc);
  docs = new Map(docs).set(key, doc);
  // What there was no room for earlier gets another chance.
  unsaved = new Set([...unsaved, key].filter((key) => !remember(key, docs.get(key))));
  listeners.forEach((listener) => listener());
}

onRemembered((key) => {
  const next = new Map(docs);
  const doc = load(key);
  if (doc) next.set(key, doc);
  else if (!next.delete(key)) return;
  docs = next;
  unsaved.delete(key);
  listeners.forEach((listener) => listener());
});

export const sameplace = (a: Place, b: Place) => a.variant === b.variant && a.codepoint === b.codepoint;

const docAt = (place: Place) => docs.get(keyOf(place));

export function sourceOf(font: Cozette, { variant, codepoint }: Place): GlyphInfo | undefined {
  return (variant === null ? font.glyphs : font.variants.get(variant))?.get(codepoint);
}

/** The glyph the way it's drawn now. */
export function glyphAt(font: Cozette, place: Place): Glyph | undefined {
  const doc = docAt(place);
  return doc?.history[doc.at] ?? sourceOf(font, place)?.glyph;
}

/** How many steps there are to undo and to redo. */
export function stepsAt(place: Place): [back: number, forward: number] {
  const doc = docAt(place);
  return doc ? [doc.at, doc.history.length - 1 - doc.at] : [0, 0];
}

/**
 * `ongoing` folds the change into the one before it, so undo takes back a whole stroke. If that one
 * is already undone, this is a new one.
 */
export function change(font: Cozette, { variant, codepoint }: Place, glyph: Glyph, ongoing = false) {
  const place = { variant, codepoint };
  const source = sourceOf(font, place);
  if (!source) return;
  const doc = docAt(place) ?? { ...place, history: [null], at: 0 };
  if (same(doc.history[doc.at] ?? source.glyph, glyph)) return;
  const fold = ongoing && doc.at === doc.history.length - 1;
  const state = same(source.glyph, glyph) ? null : glyph;
  const history = [...doc.history.slice(0, fold ? doc.at : doc.at + 1), state].slice(-STEPS);
  save({ ...doc, history, at: history.length - 1 });
}

export function step(place: Place, by: number) {
  const doc = docAt(place);
  if (doc) save({ ...doc, at: Math.max(0, Math.min(doc.history.length - 1, doc.at + by)) });
}

export function useDocs(): { docs: Docs; kept: boolean } {
  const [, render] = useState(0);
  useEffect(() => {
    const listener = () => render((count) => count + 1);
    listeners.add(listener);
    return () => void listeners.delete(listener);
  }, []);
  return { docs, kept: !unsaved.size };
}

/** The drawings that are different from the font's. */
export function changed(font: Cozette, all: Docs): Edit[] {
  return [...all.values()].flatMap(({ variant, codepoint, history, at }) => {
    const source = sourceOf(font, { variant, codepoint });
    const glyph = history[at];
    return source && glyph && !same(source.glyph, glyph) ? [{ variant, codepoint, glyph }] : [];
  });
}
