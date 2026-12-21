import { packager } from "@electron/packager";
import fs from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { execFileSync } from "node:child_process";
const here = path.dirname(fileURLToPath(import.meta.url));
const [platform, arch = "x64", output = "out"] = process.argv.slice(2);
if (!["win32", "linux", "darwin"].includes(platform) || !["x64", "arm64"].includes(arch))
  throw new Error("Usage: npm run package -- win32|linux|darwin x64|arm64 [dossier]");
const pkg = JSON.parse(await fs.readFile(path.join(here, "package.json")));
const temp = await fs.mkdtemp(path.join(os.tmpdir(), "flux-desktop-"));
let helper;
try {
  const { devDependencies, scripts, ...release } = pkg;
  await fs.writeFile(path.join(temp, "package.json"), JSON.stringify(release));
  for (const file of ["main.cjs", "trailer-page.cjs", "xtream.cjs"]) await fs.copyFile(path.join(here, file), path.join(temp, file));
  if (platform === "win32") {
    if (arch !== "x64") throw new Error("Windows x64 requis pour le canal de mise à jour");
    for (const file of ["preload.cjs", "history.cjs", "pictures.cjs", "windows-update.cjs"])
      await fs.copyFile(path.join(here, file), path.join(temp, file));
    const plist = await fs.readFile(path.join(here, "../../FluxIPTVMac/Info.plist"),"utf8");
    const key = plist.match(/<key>SUPublicEDKey<\/key>\s*<string>([^<]+)<\/string>/)?.[1];
    if (!key || Buffer.from(key,"base64").length !== 32) throw new Error("Clé de vérification indisponible");
    await fs.writeFile(path.join(temp,"windows-key.json"),JSON.stringify(key));
    helper = await fs.mkdtemp(path.join(os.tmpdir(),"dock-update-"));
    execFileSync("go", ["build","-trimpath","-buildvcs=false","-ldflags=-s -w -H=windowsgui",
      "-o",path.join(helper,"DockUpdate.exe"),"."], {cwd:path.join(here,"update"),
        env:{...process.env,CGO_ENABLED:"0",GOOS:"windows",GOARCH:"amd64"}});
  }
  // The files of the site stay out of the application, and so do the 1920 pictures made for the
  // televisions (« c lourd comme app , on doit l'alleger », David, 10/12).
  const web = path.resolve(here, "../../web");
  const unused = new Set((await fs.readFile(path.resolve(here, "../hors-paquet.txt"), "utf8")).split("\n")
    .map(line => line.trim()).filter(line => line && !line.startsWith("#")));
  unused.add(path.join("assets", "walls-tv"));
  await fs.cp(web, path.join(temp, "web"), {recursive:true, filter: source => !unused.has(path.relative(web, source))});
  if (platform === "win32") await fs.copyFile(path.join(here, "../../docs/CONFIDENTIALITE-WINDOWS.md"), path.join(temp, "web", "confidentialite.md"));
  await packager({ dir: temp, out: path.resolve(output), platform, arch, name: "Dock IPTV",
    electronVersion: devDependencies.electron, asar: true, prune: false,
    ...(helper && {extraResource:[path.join(helper,"DockUpdate.exe")]}),
    win32metadata: {CompanyName: "M4D135", ProductName: "Dock IPTV"},

  });
} finally {
  await fs.rm(temp, {recursive:true, force:true});
  if (helper) await fs.rm(helper, {recursive:true,force:true});
}
