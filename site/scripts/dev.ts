// Serves the site and bundles it again when something in site/ changes. Reload the page to see it.
// Changes to the glyphs or the rust code need a restart.

import { watch } from "node:fs";
import { join } from "node:path";
import { buildFont, bundle } from "./bundle.ts";
import { serve } from "./serve.ts";

const font = await buildFont();
await bundle(font);
console.log(`the site is at ${serve(Number(process.env.PORT ?? 6014)).url}`);

let running = Promise.resolve();
let timer: Timer | undefined;
function changed() {
  // Editors save in several steps.
  clearTimeout(timer);
  timer = setTimeout(() => {
    running = running.then(() => bundle(font)).then(
      () => console.log("bundled again"),
      (error) => console.error(error),
    );
  }, 50);
}

const site = join(import.meta.dir, "..");
watch(join(site, "src"), { recursive: true }, changed);
watch(site, (_, file) => {
  if (file?.endsWith(".html")) changed();
});
