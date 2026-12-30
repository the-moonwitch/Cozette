import { useState } from "preact/hooks";
import { repaint } from "./pixels.ts";
import { recall, remember } from "./stored.ts";

export type Theme = "light" | "dark";

const system = matchMedia("(prefers-color-scheme: dark)");

/** Null follows the system. */
const chosen = (): Theme | null => {
  const theme = recall<unknown>("theme", null);
  return theme === "light" || theme === "dark" ? theme : null;
};

const currentTheme = (): Theme => chosen() ?? (system.matches ? "dark" : "light");

export function applyTheme() {
  const theme = chosen();
  document.documentElement.style.colorScheme = theme ?? "light dark";
}

export function useTheme(): [Theme, () => void] {
  const [, render] = useState(0);
  const toggle = () => {
    const next = currentTheme() === "dark" ? "light" : "dark";
    // Going back to what the system says means following it again.
    remember("theme", next === (system.matches ? "dark" : "light") ? null : next);
    applyTheme();
    repaint();
    render((count) => count + 1);
  };
  return [currentTheme(), toggle];
}
