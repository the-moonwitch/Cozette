import { useEffect, useState } from "preact/hooks";

/** Views live in the hash, so links work from any folder and any static server. */
export interface Route {
  view: "home" | "glyphs" | "build" | "edit";
  /** Which glyph, in the glyph browser and the editor. */
  variant: string | null;
  codepoint: number | null;
  query: string;
}

function parseRoute(hash: string): Route {
  const [path = "", search = ""] = hash.replace(/^#?\/?/, "").split("?");
  const [view, ...rest] = path.split("/").map(decodeURIComponent);
  const digits = rest.pop() ?? "";
  return {
    view: view === "glyphs" || view === "build" || view === "edit" ? view : "home",
    variant: rest[0] ?? null,
    codepoint: /^[0-9a-f]{1,6}$/i.test(digits) ? parseInt(digits, 16) : null,
    query: new URLSearchParams(search).get("q") ?? "",
  };
}

export function link(route: Partial<Route>): string {
  const { view = "home", variant, codepoint, query } = route;
  if (view === "home") return "#/";
  const parts: string[] = [view];
  if (codepoint != null) {
    if (variant) parts.push(encodeURIComponent(variant));
    parts.push(codepoint.toString(16).toUpperCase().padStart(4, "0"));
  }
  return `#/${parts.join("/")}${query ? `?q=${encodeURIComponent(query)}` : ""}`;
}

const listeners = new Set<(route: Route) => void>();
let current = parseRoute(location.hash);
let pending: ReturnType<typeof setTimeout> | undefined;

function go(route: Route) {
  clearTimeout(pending);
  current = route;
  for (const listener of listeners) listener(route);
}

window.addEventListener("hashchange", () => go(parseRoute(location.hash)));

/** Changes the address without adding a step to the back button. */
export function replaceRoute(route: Partial<Route>) {
  const address = link(route);
  go(parseRoute(address));
  // Safari refuses more than a hundred of these in half a minute, which a held arrow key beats.
  pending = setTimeout(() => history.replaceState(null, "", address), 250);
}

export function useRoute(): Route {
  const [route, setRoute] = useState(current);
  useEffect(() => {
    listeners.add(setRoute);
    setRoute(current);
    return () => void listeners.delete(setRoute);
  }, []);
  return route;
}
