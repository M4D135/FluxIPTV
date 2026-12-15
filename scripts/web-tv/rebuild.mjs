// Run the unchanged compiler on a snapshot. A late license or CSS error must
// never leave an apparently up-to-date bundle in the application.
import { copyFileSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, realpathSync,
  renameSync, rmSync, symlinkSync, unlinkSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { sourceStamp } from "./sources.mjs";

const tools = fileURLToPath(new URL("./", import.meta.url));
const web = fileURLToPath(new URL("../../web/", import.meta.url));
const stage = mkdtempSync(join(tools, ".web-tv-"));
const sources = join(stage, "web");
const compiler = join(stage, "scripts", "web-tv");
const outputs = ["tv-compat.js", "tv-compat.css"];
let keep = false;
try {
  mkdirSync(sources);
  mkdirSync(compiler, { recursive: true });
  for (const name of readdirSync(web)) {
    if (name.endsWith(".mjs") || name === "style.css") copyFileSync(join(web, name), join(sources, name));
  }
  for (const name of ["entry.mjs", "compat.css", "build.mjs", "sources.mjs", "package-lock.json"]) {
    copyFileSync(join(tools, name), join(compiler, name));
  }
  symlinkSync(realpathSync(join(tools, "node_modules")), join(compiler, "node_modules"), "junction");
  await import(pathToFileURL(join(compiler, "build.mjs")));
  const stamp = await sourceStamp();
  for (const name of outputs) {
    if (!readFileSync(join(sources, name), "utf8").startsWith(stamp)) {
      throw new Error("Sources changed during build: " + name);
    }
  }
  // Only the first rename can require rollback. Keep its original until the second succeeds.
  const [js, css] = outputs;
  const previous = join(stage, js);
  let hadJS = true;
  try {
    copyFileSync(join(web, js), previous);
  } catch (error) {
    if (error.code !== "ENOENT") throw error;
    hadJS = false;
  }
  renameSync(join(sources, js), join(web, js));
  try {
    renameSync(join(sources, css), join(web, css));
  } catch (error) {
    try {
      if (hadJS) renameSync(previous, join(web, js));
      else unlinkSync(join(web, js));
    } catch (failure) {
      keep = true;
      console.error("Could not restore " + js + ", backup in " + stage, failure);
    }
    throw error;
  }
} finally {
  if (!keep) rmSync(stage, { recursive: true, force: true });
}
