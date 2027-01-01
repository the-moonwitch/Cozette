import { useState } from "preact/hooks";
import { useMedia } from "./media.ts";
import { repaint } from "./pixels.ts";
import { recall, remember } from "./stored.ts";

export type Theme = "light" | "dark";

/** Null follows the system. */
const chosen = (): Theme | null => {
  const theme = recall<unknown>("theme", null);
  return theme === "light" || theme === "dark" ? theme : null;
};

export function applyTheme(theme = chosen()) {
  document.documentElement.style.colorScheme = theme ?? "light dark";
}

export function useTheme(): [Theme, () => void] {
  const [picked, pick] = useState(chosen);
  const system = useMedia("(prefers-color-scheme: dark)") ? "dark" : "light";
  const current = picked ?? system;
  const toggle = () => {
    const next = current === "dark" ? "light" : "dark";
    // Going back to what the system says means following it again.
    const kept = next === system ? null : next;
    remember("theme", kept);
    pick(kept);
    applyTheme(kept);
    repaint();
  };
  return [current, toggle];
}
