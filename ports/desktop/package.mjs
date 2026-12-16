import { packager } from "@electron/packager";
import fs from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
const here = path.dirname(fileURLToPath(import.meta.url));
const [platform, arch = "x64", output = "out"] = process.argv.slice(2);
if (!["win32", "linux", "darwin"].includes(platform) || !["x64", "arm64"].includes(arch))
  throw new Error("Usage: npm run package -- win32|linux|darwin x64|arm64 [dossier]");
const pkg = JSON.parse(await fs.readFile(path.join(here, "package.json")));
const temp = await fs.mkdtemp(path.join(os.tmpdir(), "flux-desktop-"));
try {
  const { devDependencies, scripts, ...release } = pkg;
  await fs.writeFile(path.join(temp, "package.json"), JSON.stringify(release));
  await fs.copyFile(path.join(here, "main.cjs"), path.join(temp, "main.cjs"));
  if (platform === "win32") {
    for (const file of ["preload.cjs", "history.cjs"])
      await fs.copyFile(path.join(here, file), path.join(temp, file));
  }
  // The files of the site stay out of the application, and so do the 1920 pictures made for the
  // televisions (« c lourd comme app , on doit l'alleger », David, 10/12).
  const web = path.resolve(here, "../../web");
  const unused = new Set((await fs.readFile(path.resolve(here, "../hors-paquet.txt"), "utf8")).split("\n")
    .map(line => line.trim()).filter(line => line && !line.startsWith("#")));
  unused.add(path.join("assets", "walls-tv"));
  await fs.cp(web, path.join(temp, "web"), {recursive:true, filter: source => !unused.has(path.relative(web, source))});
  await packager({ dir: temp, out: path.resolve(output), platform, arch, name: "Dock IPTV",
    electronVersion: devDependencies.electron, asar: true, prune: false,
    win32metadata: {CompanyName: "M4D135", ProductName: "Dock IPTV"},

  });
} finally { await fs.rm(temp, {recursive:true, force:true}); }
