import { useState } from "preact/hooks";

const PREFIX = "cozette.";

export function recall<T>(key: string, fallback: T): T {
  try {
    const text = localStorage.getItem(PREFIX + key);
    return text === null ? fallback : (JSON.parse(text) as T);
  } catch {
    // Storage can be blocked, and that shouldn't cost anyone the page.
    return fallback;
  }
}

/** Returns whether the browser kept it. */
export function remember(key: string, value: unknown): boolean {
  try {
    localStorage.setItem(PREFIX + key, JSON.stringify(value));
    return true;
  } catch {
    return false;
  }
}

/** The keys of everything that's kept. */
export function remembered(): string[] {
  try {
    return Object.keys(localStorage).filter((key) => key.startsWith(PREFIX)).map((key) => key.slice(PREFIX.length));
  } catch {
    return [];
  }
}

/** Hears about what the same page changes in other tabs. */
export function onRemembered(listener: (key: string) => void) {
  window.addEventListener("storage", ({ key }) => {
    if (key?.startsWith(PREFIX)) listener(key.slice(PREFIX.length));
  });
}

/** State that survives a reload. */
export function useStored<T>(key: string, fallback: T): [T, (value: T) => void] {
  const [value, setValue] = useState(() => recall(key, fallback));
  return [
    value,
    (next) => {
      setValue(next);
      remember(key, next);
    },
  ];
}
