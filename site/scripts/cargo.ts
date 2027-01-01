import { $ } from "bun";
import { join } from "node:path";

export const root = join(import.meta.dir, "../..");

/** Where cargo puts what it builds. That's not always `target`. */
export const target: string =
  (await $`cargo metadata --format-version 1 --no-deps`.cwd(root).json()).target_directory;
