import { createContext } from "preact";
import { useContext } from "preact/hooks";
import type { Cozette } from "../builder.ts";

/** Null while the glyphs are still downloading. */
export const Font = createContext<Cozette | null>(null);

export function useFont(): Cozette {
  const font = useContext(Font);
  if (!font) throw new Error("this view needs the font");
  return font;
}
