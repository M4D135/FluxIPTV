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
  await fs.cp(path.resolve(here, "../../web"), path.join(temp, "web"), {recursive:true});
  await packager({ dir: temp, out: path.resolve(output), platform, arch, name: "Dock IPTV",
    electronVersion: devDependencies.electron, asar: true, prune: false,
    win32metadata: {CompanyName: "M4D135", ProductName: "Dock IPTV"},

  });
} finally { await fs.rm(temp, {recursive:true, force:true}); }
