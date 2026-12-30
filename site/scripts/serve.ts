import { join, normalize } from "node:path";
import { dist } from "./bundle.ts";

/** Serves the built site from a subfolder, the way it will be hosted. Port 0 picks a free one. */
export function serve(port: number) {
  const folder = "/cozette/";
  const server = Bun.serve({
    port,
    hostname: "127.0.0.1",
    async fetch(request) {
      const { pathname } = new URL(request.url);
      if (!pathname.startsWith(folder)) return Response.redirect(folder);
      const path = normalize(decodeURIComponent(pathname.slice(folder.length)));
      const file = Bun.file(join(dist, path === "." ? "index.html" : path));
      if (path.startsWith("..") || !(await file.exists())) {
        return new Response("not found", { status: 404 });
      }
      return new Response(file, { headers: { "cache-control": "no-store" } });
    },
  });
  return { url: new URL(folder, server.url).href, stop: () => server.stop(true) };
}
