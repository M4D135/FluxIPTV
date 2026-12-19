import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import { mkdir, readFile } from "node:fs/promises";
import { createServer } from "node:http";
import path from "node:path";

export async function localFixtureServer() {
  const root = fileURLToPath(new URL("../../web/", import.meta.url));
  const server = createServer(async (request, response) => {
    const name = decodeURIComponent(new URL(request.url, "http://localhost").pathname);
    const file = path.resolve(root, "." + (name === "/" ? "/index.html" : name));
    if (!file.startsWith(root)) { response.writeHead(403).end(); return; }
    try {
      const type = {".mjs":"text/javascript", ".js":"text/javascript", ".css":"text/css", ".html":"text/html", ".xcstrings":"application/json", ".json":"application/json", ".png":"image/png", ".svg":"image/svg+xml"}[path.extname(file)] || "application/octet-stream";
      const body = await readFile(file);
      response.writeHead(200, {"Content-Type":type}); response.end(body);
    } catch { response.writeHead(404).end(); }
  });
  await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
  return {url:"http://127.0.0.1:" + server.address().port, close:() => new Promise(resolve => server.close(resolve))};
}

export async function fixtureBrowser() {
  let api;
  if (process.env.FLUX_PLAYWRIGHT_MODULE) api = await import(process.env.FLUX_PLAYWRIGHT_MODULE);
  else {
    try { api = await import("playwright-core"); }
    catch (error) {
      if (error.code !== "ERR_MODULE_NOT_FOUND") throw error;
      api = await import("../../ports/desktop/node_modules/playwright-core/index.mjs");
    }
  }
  return api.chromium.launch({headless:true, executablePath:process.env.FLUX_CHROMIUM || undefined, args:["--no-sandbox"]});
}

export async function heldDirectionSmoke(page, key) {
  const grid = page.locator(".continuous-grid");
  await grid.waitFor();
  await page.locator(".media-item").first().focus();
  await page.keyboard.press("Home");
  const step = await grid.getAttribute("data-scroll-axis") === "horizontal"
    ? Number(await grid.getAttribute("data-catalog-lanes")) : 1;
  const index = () => page.evaluate(() => Number(document.activeElement.dataset.catalogIndex));
  for (let repeat = 1; repeat <= 3; repeat++) {
    await page.keyboard.down(key);
    assert.equal(await index(), repeat * step, "a remapped direction keeps moving while held");
  }
  await page.keyboard.up(key);
  await page.keyboard.press(key);
  assert.equal(await index(), 4 * step, "a fresh press works after releasing a remapped direction");
}

// Run against a local fixture server or an isolated Electron test profile only.
export async function remoteSettingsSmoke(page, {screenshots, prefix = "web"} = {}) {
  const openSettings = async () => {
    await page.evaluate(() => { location.hash = "reglages"; });
    await page.getByRole("button", {name:"Télécommande", exact:true}).click();
    await page.locator(".remote-config").waitFor();
  };
  const binding = id => page.locator('[data-remote-action="' + id + '"]');
  const dialog = page.locator("dialog[data-remote-dialog][open]");
  const assign = async (id, key) => { await binding(id).click(); await page.keyboard.press(key); };
  await openSettings();
  await page.locator('[data-remote-profile="keyboard"]').click();
  await assign("movies", "m");
  await dialog.waitFor({state:"hidden"});
  assert.equal(await binding("movies").locator("kbd").innerText(), "M");
  await page.keyboard.press("m");
  await page.waitForURL(/#films$/);
  await openSettings();
  await assign("settings", "m");
  assert.equal(await dialog.locator("h2").innerText(), "Touche déjà utilisée");
  const before = await page.evaluate(() => localStorage.getItem("flux.web.remote-controls"));
  await page.keyboard.press("Escape");
  assert.equal(await page.evaluate(() => localStorage.getItem("flux.web.remote-controls")), before);
  await assign("settings", "m");
  await page.keyboard.press("ArrowRight");
  // The key wears its sign only (19/12): its name is the one it is read by.
  assert.equal(await page.evaluate(() => document.activeElement.getAttribute("aria-label")), "Réaffecter");
  await page.keyboard.press("Enter");
  assert.equal(await binding("settings").locator("kbd").innerText(), "M");
  assert.equal(await binding("movies").locator("kbd").innerText(), "Non affectée");
  await page.reload();
  await openSettings();
  assert.equal(await binding("settings").locator("kbd").innerText(), "M");
  await page.locator('[data-remote-profile="android-basic"]').click();
  assert.equal(await binding("settings").locator("kbd").innerText(), "Non affectée");
  await assign("movies", "F2");
  await page.keyboard.press("F2");
  await page.waitForURL(/#films$/);
  await openSettings();
  // Editing a directional binding cannot strand the user in the configuration UI.
  await assign("movies", "ArrowDown");
  await dialog.getByRole("button", {name:"Réaffecter", exact:true}).click();
  const start = binding("up");
  await start.focus();
  await page.keyboard.press("ArrowDown");
  assert.equal(await page.evaluate(() => document.activeElement.dataset.remoteAction), "down");
  assert.equal(await page.evaluate(() => location.hash), "#reglages");
  await binding("search").click();
  await page.keyboard.press("Escape");
  await dialog.waitFor({state:"hidden"});
  assert.equal(await binding("search").locator("kbd").innerText(), "Non affectée");
  await page.getByRole("button", {name:"Détecter une touche", exact:true}).click();
  await page.keyboard.press("F2");
  assert.equal(await dialog.locator("kbd").innerText(), "F2");
  await page.keyboard.press("Enter");
  await dialog.waitFor({state:"hidden"});
  // A real timeout leaves the profile untouched; no fake timers hide lifecycle bugs.
  await binding("search").click();
  await dialog.waitFor({state:"hidden", timeout:12000});
  assert.match(await page.locator(".remote-status").innerText(), /Aucune touche reçue/);
  await page.getByRole("button", {name:"Rétablir ce profil", exact:true}).click();
  await dialog.getByRole("button", {name:"Rétablir", exact:true}).click();
  assert.equal(await binding("down").locator("kbd").innerText(), "Flèche bas");
  assert.equal(await binding("movies").locator("kbd").innerText(), "Non affectée");
  await page.locator('[data-remote-profile="keyboard"]').click();
  assert.equal(await binding("settings").locator("kbd").innerText(), "M");
  await assign("movies", "F2");
  if (screenshots) {
    await mkdir(screenshots, {recursive:true});
    await page.screenshot({path:screenshots + "/" + prefix + "-remote-settings.png"});
    await binding("movies").click();
    await page.screenshot({path:screenshots + "/" + prefix + "-remote-capture.png"});
    await page.keyboard.press("Escape");
  }
  // Hold the first real catalogue read until input has started. Its completion
  // redraws the room, which must preserve the text, focus and selection.
  await page.evaluate(() => {
    const original = IDBFactory.prototype.open;
    let resume;
    const pending = new Promise(resolve => { resume = resolve; });
    window.releaseCatalogRead = async () => { (await pending)(); };
    IDBFactory.prototype.open = function(...args) {
      const request = original.apply(this, args);
      if (args[0] === "dockiptv.catalog-observations") {
        IDBFactory.prototype.open = original;
        request.addEventListener("success", event => {
          event.stopImmediatePropagation();
          resume(() => request.onsuccess.call(request, event));
        }, {once:true});
      }
      return request;
    };
    location.hash = "demo";
  });
  await page.waitForURL(/#accueil$/);
  await page.keyboard.press("F2");
  await page.waitForURL(/#films$/);
  const search = page.locator(".catalog-search input");
  await search.fill("m");
  await page.evaluate(() => window.releaseCatalogRead());
  await page.locator(".media-item").first().waitFor();
  assert.ok(await search.evaluate(input => input === document.activeElement));
  await page.keyboard.press("m");
  assert.equal(await search.inputValue(), "mm");
  assert.equal(await page.evaluate(() => location.hash), "#films");
  await page.keyboard.press("ArrowLeft");
  assert.equal(await search.evaluate(input => input.selectionStart), 1);
  await search.fill("");
  await page.locator(".media-item").first().focus();
  await page.keyboard.press("Control+m");
  assert.equal(await page.evaluate(() => location.hash), "#films");
  // A horizontal catalogue fills each column from the top. Test the actual
  // neighbour on screen independently from the layout's reported lane count.
  const origin=await page.locator(".media-item:focus").boundingBox();
  await page.keyboard.press("ArrowRight");
  const right=await page.locator(".media-item:focus").boundingBox();
  assert.ok(right && origin && Math.abs(right.y-origin.y)<1 &&
    right.x>=origin.x+origin.width-1 && right.x<origin.x+2*origin.width,
    "Right selects the adjacent title in the same row");
  await page.keyboard.press("ArrowLeft");
  assert.equal(await page.locator(".media-item").first().evaluate(node=>node===document.activeElement),true);
  await openSettings();
  await assign("right", "F3");
  await page.keyboard.press("F2");
  await page.waitForURL(/#films$/);
  await heldDirectionSmoke(page, "F3");
  console.log(prefix + ": capture, Films, conflit, annulation, profil, reset, expiration, détection, texte, D-pad et direction remappée maintenue OK");
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const browser = await fixtureBrowser();
  const server = process.argv[2] ? null : await localFixtureServer();
  try {
    for (const platform of (process.env.FLUX_TEST_PLATFORMS || "web,androidtv,androidtv-compat").split(",")) {
      const context = await browser.newContext({viewport:{width:1920,height:1080}, locale:"fr-FR"});
      const page = await context.newPage();
      if (platform.endsWith("-compat")) await page.addInitScript(() => { Object.hasOwn = undefined; });
      const errors = [];
      page.on("pageerror", error => errors.push(error.message));
      await page.route("**/*", route => new URL(route.request().url()).hostname === "127.0.0.1" ? route.continue() : route.abort());
      const base = process.argv[2] || server.url;
      await page.goto(base + "/?platform=" + platform.replace("-compat", "") + "#demo");
      await page.locator("#dock .dock-item").first().waitFor();
      await remoteSettingsSmoke(page, {screenshots:process.env.FLUX_SCREENSHOTS, prefix:platform});
      assert.deepEqual(errors, []);
      await context.close();
    }
  } finally { await browser.close(); await server?.close(); }
}
