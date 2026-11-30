import { createHash } from "node:crypto";
import { readFile, readdir } from "node:fs/promises";

export async function sourceStamp() {
  const dir = new URL("./", import.meta.url);
  const web = new URL("../../web/", dir);
  const modules = (await readdir(web)).filter(name => name.endsWith(".mjs")).sort();
  const inputs = [
    ...modules.map(name => new URL(name, web)), new URL("style.css", web),
    ...["entry.mjs", "compat.css", "build.mjs", "sources.mjs", "package-lock.json"].map(name => new URL(name, dir)),
  ];
  const hash = createHash("sha256");
  for (const file of inputs) hash.update(await readFile(file)).update("\0");
  return "/*! FLUX web TV · " + hash.digest("hex") + " */";
}
