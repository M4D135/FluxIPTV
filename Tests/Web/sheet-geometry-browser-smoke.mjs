// The button row of each sheet, measured in a real browser: every button holds in its panel,
// no overlap between neighbours, at 960×540, 1280×720 and 1920×1080 with ?platform=androidtv,
// then in Mac layout. Their names too, and those of the bar of the player: none is cut, no word is
// broken between two letters (« carnage sur android », with « Marqu / er / comm / e vu » and
// « Langue / s », David, 18/12); the frames alone were measured until then, and they held. « android il m'a oublié la liste !!!!! » came with the photo of a row cut
// off at its panel edge (David, 5/12) ; this is the automatic geometry test the release asks for.
//   FLUX_CHROMIUM=<browser> node Tests/Web/sheet-geometry-browser-smoke.mjs <contact-sheet directory>
// No playwright here: Chrome is driven over the DevTools protocol with the node WebSocket.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { mkdtemp, mkdir, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import { localFixtureServer } from "./remote-browser-smoke.mjs";

const sleep = ms => new Promise(resolve => setTimeout(resolve, ms));

async function startChrome() {
  const port = 9300 + Math.floor(Math.random() * 200);
  const userData = await mkdtemp(path.join(tmpdir(), "flux-geometry-"));
  const child = spawn(process.env.FLUX_CHROMIUM || "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    ["--headless=new", `--remote-debugging-port=${port}`, "--no-first-run", "--no-default-browser-check",
     "--disable-gpu", "--disable-dev-shm-usage", `--user-data-dir=${userData}`, "about:blank"],
    { stdio: ["ignore", "ignore", "pipe"] });
  let stderr = "";
  child.stderr.on("data", data => { stderr += data; });
  const end = Date.now() + 20000;
  while (Date.now() < end) {
    try {
      const list = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
      const page = list.find(target => target.type === "page" && target.webSocketDebuggerUrl);
      if (page) return { child, url: page.webSocketDebuggerUrl };
    } catch {}
    await sleep(250);
  }
  child.kill("SIGKILL");
  throw new Error(`Chrome muet sur le port ${port} : ${stderr.slice(-400)}`);
}

function connect(url) {
  const ws = new WebSocket(url);
  const pending = new Map();
  let next = 1;
  const opened = new Promise((resolve, reject) => { ws.onopen = resolve; ws.onerror = () => reject(new Error("socket CDP refusée")); });
  ws.onmessage = event => {
    const message = JSON.parse(event.data);
    if (message.id && pending.has(message.id)) {
      const { resolve, reject } = pending.get(message.id);
      pending.delete(message.id);
      message.error ? reject(new Error(message.error.message)) : resolve(message.result);
    }
  };
  const send = (method, params = {}) => opened.then(() => new Promise((resolve, reject) => {
    const id = next++;
    pending.set(id, { resolve, reject });
    ws.send(JSON.stringify({ id, method, params }));
    setTimeout(() => { if (pending.delete(id)) reject(new Error(`temps écoulé : ${method}`)); }, 30000);
  }));
  return { send, close: () => ws.close() };
}

async function until(client, expression, what, timeout = 20000) {
  const end = Date.now() + timeout;
  while (Date.now() < end) {
    const answer = await client.send("Runtime.evaluate", { expression, returnByValue: true });
    if (answer.result?.value) return answer.result.value;
    await sleep(200);
  }
  throw new Error(`attente expirée : ${what}`);
}

const clickTile = title => `(() => {
  const tile = [...document.querySelectorAll("button")].find(node => node.textContent.includes(${JSON.stringify(title)}));
  if (!tile) return "";
  tile.click();
  return "clicked";
})()`;

const clickNav = label => `(() => {
  const nav = [...document.querySelectorAll("a, button")].find(node => node.textContent.trim() === ${JSON.stringify(label)});
  if (!nav) return "";
  nav.click();
  return "clicked";
})()`;

const measure = (rowSelector, panelSelector) => `(() => {
  const row = document.querySelector(${JSON.stringify(rowSelector)});
  const panel = document.querySelector(${JSON.stringify(panelSelector)});
  if (!row || !panel) return { missing: true };
  // A key changes its name: the longest one is the one that has to hold.
  for (const [key, name] of [[".favorite-control", "Dans les favoris"], [".episode-watch-toggle", "Marquer comme non vu"]]) {
    const node = row.querySelector(key);
    if (node) node.lastChild.textContent = name;
  }
  const bounds = node => { const b = node.getBoundingClientRect(); return { left: b.left, right: b.right, top: b.top, bottom: b.bottom }; };
  const panelBox = bounds(panel), rowBox = bounds(row), tolerance = 0.5;
  // The film row carries a -3px margin paid for by its padding: the row box may sit a few px
  // outside the panel without a pixel of content being cut.
  const buttons = [...row.querySelectorAll("button")].map(node => ({
    name: (node.getAttribute("aria-label") || node.textContent.trim()).replace(/\\s+/g, " ").slice(0, 40),
    ...bounds(node),
  })).filter(b => b.right - b.left > 0.5 && b.bottom - b.top > 0.5);
  const failures = [];
  const range = document.createRange(), walker = document.createTreeWalker(row, NodeFilter.SHOW_TEXT);
  for (let text; (text = walker.nextNode());) {
    const key = text.parentElement.closest("button");
    if (!key?.getClientRects().length || !text.data.trim()) continue;
    range.selectNodeContents(text);
    const name = range.getBoundingClientRect(), frame = key.getBoundingClientRect();
    if (name.left < frame.left - 1 || name.right > frame.right + 1) failures.push("le nom « " + text.data.trim() + " » est coupé");
    for (const word of text.data.matchAll(/[\\p{L}\\p{N}]{2,}/gu)) {
      range.setStart(text, word.index);
      range.setEnd(text, word.index + word[0].length);
      if (new Set([...range.getClientRects()].filter(b => b.width > 0.5).map(b => Math.round(b.top / 3))).size > 1) failures.push("le mot « " + word[0] + " » est cassé");
    }
  }
  if (rowBox.left < panelBox.left - 4 || rowBox.right > panelBox.right + 4) failures.push("la rangée déborde le panneau");
  if (row.scrollWidth > row.clientWidth + 1) failures.push("débordement masqué (" + (row.scrollWidth - row.clientWidth) + "px)");
  for (const b of buttons) {
    if (b.left < panelBox.left - tolerance || b.right > panelBox.right + tolerance) failures.push("« " + b.name + " » déborde le panneau");
    if (b.right - b.left < 8) failures.push("« " + b.name + " » est écrasé (" + (b.right - b.left).toFixed(1) + "px)");
  }
  for (let i = 0; i < buttons.length; i++) for (let j = i + 1; j < buttons.length; j++) {
    const a = buttons[i], b = buttons[j];
    if (a.left < b.right - tolerance && b.left < a.right - tolerance && a.top < b.bottom - tolerance && b.top < a.bottom - tolerance)
      failures.push("« " + a.name + " » recouvre « " + b.name + " »");
  }
  return { count: buttons.length, failures };
})()`;

const sheets = {
  serie: {
    nav: "Séries",
    tile: "Les saisons",
    ready: "document.querySelectorAll('#details[data-layout=\"episodes\"] .series-preview .inline button').length >= 2 && \"ready\"",
    row: "#details[data-layout=\"episodes\"] .series-preview .inline",
    panel: "#details[data-layout=\"episodes\"] .series-preview",
  },
  film: {
    nav: "Films",
    tile: "La dernière séance",
    ready: "document.querySelectorAll('#details[data-layout=\"film\"] .film-actions .detail-primary-actions button').length >= 2 && \"ready\"",
    row: "#details[data-layout=\"film\"] .film-actions",
    panel: "#details[data-layout=\"film\"] .detail-copy",
  },
  lecteur: {
    nav: "Films",
    tile: "La dernière séance",
    ready: `(() => {
      const bar = document.querySelector("#play-dialog[open] .play-actions");
      if (!bar) { document.querySelector("#details .detail-primary-actions .accent")?.click(); return ""; }
      // Every key the bar can hold at once, whatever is played: the case that has to fit.
      for (const key of bar.children) key.hidden = false;
      return "ready";
    })()`,
    row: "#play-dialog .play-actions",
    panel: "#play-dialog .play-tray",
  },
};
// The engine of many Android TV boxes: recent enough to break a word, too old for the modern sheet.
const olderEngine = `{ const supports = CSS.supports.bind(CSS); CSS.supports = (...asked) => asked[1] === "100dvh" ? false : supports(...asked); }`;

async function main() {
  const outDir = process.argv[2];
  assert.ok(outDir, "usage : FLUX_CHROMIUM=<browser> node Tests/Web/sheet-geometry-browser-smoke.mjs <dossier des planches-contact>");
  await mkdir(outDir, { recursive: true });
  const server = await localFixtureServer();
  const { child, url } = await startChrome();
  const client = connect(url);
  await client.send("Page.enable");
  await client.send("Runtime.enable");
  // Without window focus, headless Chrome swallows the focus events the sheets rely on.
  await client.send("Emulation.setFocusEmulationEnabled", { enabled: true });
  let failures = 0, checked = 0;
  try {
    for (const platform of [{ name: "androidtv", query: "?platform=androidtv" }, { name: "mac", query: "" },
      { name: "androidtv-ancien", query: "?platform=androidtv&ancien", before: olderEngine }]) {
      if (platform.before) await client.send("Page.addScriptToEvaluateOnNewDocument", { source: platform.before });
      for (const [width, height] of [[960, 540], [1280, 720], [1920, 1080]]) {
        await client.send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false });
        for (const [sheet, selectors] of Object.entries(sheets)) {
          const query = `${platform.query}${platform.query ? "&" : "?"}_planche=${width}x${height}-${sheet}`;
          await client.send("Page.navigate", { url: `${server.url}/index.html${query}#demo` });
          await until(client, "document.readyState === \"complete\"", "la page de départ");
          await until(client, clickNav(selectors.nav), `la section « ${selectors.nav} »`);
          await until(client, clickTile(selectors.tile), `la carte « ${selectors.tile} »`);
          await until(client, selectors.ready, `la rangée de la fiche ${sheet}`);
          const report = (await client.send("Runtime.evaluate", {
            expression: measure(selectors.row, selectors.panel),
            returnByValue: true,
          })).result.value;
          const shot = await client.send("Page.captureScreenshot", { format: "png" });
          const file = path.join(outDir, `planche-${width}x${height}-${platform.name}-${sheet}.png`);
          await writeFile(file, Buffer.from(shot.data, "base64"));
          checked++;
          if (report?.missing || report.failures.length) {
            failures++;
            console.log(`ÉCHEC ${width}×${height} ${platform.name} ${sheet} : ${report?.missing ? "rangée introuvable" : report.failures.join(" ; ")}`);
          } else {
            console.log(`RÉUSSITE ${width}×${height} ${platform.name} ${sheet} : ${report.count} boutons dans le panneau`);
          }
        }
      }
    }
  } finally {
    client.close();
    child.kill("SIGKILL");
    await server.close();
  }
  console.log(failures ? `${failures} échecs de géométrie sur ${checked} mesures` : `géométrie : ${checked} mesures, chaque rangée tient, aucun recouvrement`);
  process.exit(failures ? 1 : 0);
}

main().catch(error => { console.error(error.message); process.exit(1); });