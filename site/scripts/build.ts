import { Glob } from "bun";
import { stat } from "node:fs/promises";
import { join } from "node:path";
import { buildFont, bundle, dist } from "./bundle.ts";

await bundle(await buildFont());

let total = 0;
for (const file of [...new Glob("**/*").scanSync(dist)].sort()) {
  const { size } = await stat(join(dist, file));
  const zipped = Bun.gzipSync(await Bun.file(join(dist, file)).bytes()).length;
  total += zipped;
  console.log(`${file}: ${kilobytes(size)}, ${kilobytes(zipped)} zipped`);
}
console.log(`everything: ${kilobytes(total)} zipped`);

function kilobytes(bytes: number): string {
  return `${Math.ceil(bytes / 1024)} KB`;
}
