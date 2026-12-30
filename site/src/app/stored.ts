import { useState } from "preact/hooks";

export function recall<T>(key: string, fallback: T): T {
  try {
    const text = localStorage.getItem(`cozette.${key}`);
    return text === null ? fallback : (JSON.parse(text) as T);
  } catch {
    // Storage can be blocked, and that shouldn't cost anyone the page.
    return fallback;
  }
}

/** Returns whether the browser kept it. */
export function remember(key: string, value: unknown): boolean {
  try {
    localStorage.setItem(`cozette.${key}`, JSON.stringify(value));
    return true;
  } catch {
    return false;
  }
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
