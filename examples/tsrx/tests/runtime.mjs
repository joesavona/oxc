import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

export function load(t, code) {
  // Let Node resolve the generated module's runtime imports in this package.
  const dir = mkdtempSync(join(import.meta.dirname, "render-"));
  t.after(() => rmSync(dir, { recursive: true }));
  const file = join(dir, "output.mjs");
  writeFileSync(file, code);
  return import(pathToFileURL(file));
}
