import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import { sourceStamp } from "../../scripts/web-tv/sources.mjs";

test("les ressources pour les anciens téléviseurs correspondent aux sources web", async () => {
  const stamp = await sourceStamp();
  for (const name of ["tv-compat.js", "tv-compat.css"]) {
    const resource = await readFile(new URL("../../web/" + name, import.meta.url), "utf8");
    assert.ok(resource.startsWith(stamp), "Régénérer les ressources avec cd scripts/web-tv && npm ci && npm run build");
  }
});
