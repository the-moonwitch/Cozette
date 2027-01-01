import { join, normalize } from "node:path";
import { dist } from "./bundle.ts";

/** Serves the built site. Port 0 picks a free one. */
export function serve(port: number) {
  const server = Bun.serve({
    port,
    hostname: "127.0.0.1",
    async fetch(request) {
      const { pathname } = new URL(request.url);
      const path = normalize(decodeURIComponent(pathname.slice(1)));
      const file = Bun.file(join(dist, path === "." ? "index.html" : path));
      if (path.startsWith("..") || !(await file.exists())) {
        return new Response("not found", { status: 404 });
      }
      return new Response(file, { headers: { "cache-control": "no-store" } });
    },
  });
  return { url: server.url.href, stop: () => server.stop(true) };
}
