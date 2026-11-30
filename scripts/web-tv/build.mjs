// Rebuild the files served to older browsers with npm ci && npm run build in this directory.
import { build } from "esbuild";
import { transform } from "lightningcss";
import { appendFile, readFile, readdir, writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { sourceStamp } from "./sources.mjs";

const local = name => fileURLToPath(new URL(name, import.meta.url));
const web = "../../web/";
const stamp = await sourceStamp();
const { metafile } = await build({
  entryPoints: [local("entry.mjs")],
  outfile: local(web + "tv-compat.js"),
  format: "iife", bundle: true, target: "chrome68", minify: true, charset: "utf8",
  supported: { "template-literal": false },
  // The source modules, downloaded vendors, translations and assets share a directory.
  define: { "import.meta.url": "document.baseURI" },
  external: ["./vendor/*"],
  legalComments: "eof", banner: { js: stamp }, metafile: true,
});
const dependencies = new Set(Object.keys(metafile.inputs).map(name =>
  name.match(/(?:^|\/)node_modules\/((?:@[^/]+\/)?[^/]+)/)?.[1]).filter(Boolean));
const notices = new Map();
for (const name of [...dependencies].sort()) {
  const folder = local("node_modules/" + name + "/");
  const files = (await readdir(folder)).filter(f => /^(licen[sc]e|copyrightnotice)(\.\w+)?$/i.test(f));
  if (!files.length) throw new Error("Missing license for " + name);
  const content = (await Promise.all(files.sort().map(f => readFile(folder + f, "utf8"))))
    .join("\n").split(/\r?\n/).map(line => line.trimEnd()).join("\n").trim();
  notices.set(content, [...(notices.get(content) || []), name]);
}
for (const [notice, names] of notices) {
  await appendFile(local(web + "tv-compat.js"), "\n/*! " + names.join(", ") + "\n" + notice.replaceAll("*/", "* /") + "\n*/\n");
}
// Older TV browsers use a fixed viewport and do not recognize dynamic viewport units.
const css = (await readFile(local(web + "style.css"), "utf8")).replace(/(\d)dvh\b/g, "$1vh");
const extra = await readFile(local("compat.css"), "utf8");
const { code } = transform({ filename: "tv-compat.css", code: Buffer.from(css + "\n" + extra),
  minify: true, targets: { chrome: 68 << 16 } });
await writeFile(local(web + "tv-compat.css"), stamp + "\n" + code);
