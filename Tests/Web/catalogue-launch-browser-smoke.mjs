// What a launch shows while the catalogue of the kept list is being made, in a real browser:
//   FLUX_CHROMIUM=<browser> FLUX_PLAYWRIGHT_MODULE=<playwright-core> node Tests/Web/catalogue-launch-browser-smoke.mjs
// « sur android au lancement? pendant 10s on a ça, ensuite ça va » (David, 18/12): the home screen
// said « 0 séries » for as long as a box takes to make it, a room opened meanwhile said « Aucun
// titre » and forgot its countries, and a list read again in the background emptied the screen.
// The making is held where it first reads its base, so that nothing here depends on a speed.
import assert from "node:assert/strict";
import { pathToFileURL } from "node:url";
import { fixtureBrowser, localFixtureServer } from "./remote-browser-smoke.mjs";

const counts = { live: 30, movie: 1800, series: 40 };
const answers = {
  get_live_streams: Array.from({ length: counts.live }, (_, n) => ({ name: "Chaîne " + n, stream_id: n + 1, category_id: String(1 + n % 2) })),
  get_vod_streams: Array.from({ length: counts.movie }, (_, n) => ({ name: "Film " + n + " (2001)", stream_id: 5000 + n, category_id: "3", container_extension: "mp4" })),
  get_series: Array.from({ length: counts.series }, (_, n) => ({ name: "Série " + n, series_id: 9000 + n, category_id: "4" })),
  get_live_categories: [{ category_id: "1", category_name: "FR Chaînes" }, { category_id: "2", category_name: "ES Canales" }],
  get_vod_categories: [{ category_id: "3", category_name: "FR Films" }],
  get_series_categories: [{ category_id: "4", category_name: "FR Séries" }],
};

// Every question the provider was asked, in order.
const asked = [];
async function launchSmoke(page, url) {
  const line = () => page.locator("#room-line").innerText();
  const held = () => page.waitForFunction(() => window.catalogueHeld > 0);
  const release = () => page.evaluate(() => window.releaseCatalogue());
  const hold = () => page.evaluate(() => window.holdCatalogue());
  const tiles = () => page.waitForFunction(() => document.querySelector(".media-grid .media-item"));
  const focused = () => page.evaluate(() => { const at = document.activeElement; return at.matches(".media-item") ? "title " + at.getAttribute("aria-label") : at.closest("#dock") ? "dock " + at.dataset.room : at.className || at.tagName; });

  await page.goto(url);
  await page.locator(".welcome-load").click();
  await page.locator('[data-format="xtream"]').click();
  await page.locator("#server").fill("https://media.test");
  await page.locator("#username").fill("fixture");
  await page.locator("#password").fill("fixture");
  await page.locator("#source-options summary").click();
  await page.locator("#remember-source").check();
  await page.locator("#connect").click();
  await page.locator(".home-name").waitFor();
  await page.waitForFunction(() => new Promise(done => {
    const open = indexedDB.open("flux.kept-list", 1);
    open.onupgradeneeded = () => open.result.createObjectStore("kept");
    open.onsuccess = () => { const all = open.result.transaction("kept").objectStore("kept").getAllKeys(); all.onsuccess = () => { open.result.close(); done(all.result.length > 0); }; };
  }), null, { polling: 200 });
  // An Android TV resume can dispatch visibilitychange more than once. A freshly
  // imported list must not reopen the panel or request the provider again.
  const afterImport = asked.length;
  for (let i = 0; i < 4; i++) {
    await page.evaluate(() => document.dispatchEvent(new Event("visibilitychange")));
    await page.waitForTimeout(1250);
    assert.equal(await page.locator("dialog.list-loading[open]").count(), 0);
    assert.equal(asked.length, afterImport, "no provider request after a successful import");
  }
  // A country is kept for the channels.
  await page.evaluate(() => { location.hash = "direct"; });
  await tiles();
  await page.locator(".sidebar .region").click();
  await page.locator("#message-dialog .assign-row", { hasText: "Espagne" }).click();
  await page.locator("#message-dialog .action-confirm").click();
  await page.waitForFunction(() => /^15 /.test(document.querySelector(".title-block small")?.textContent || ""));

  // The launch: the home screen gives the figures of the list at once.
  await page.evaluate(() => sessionStorage.setItem("hold-catalogue", "1"));
  await page.goto(url);
  await page.locator(".home-name").waitFor();
  await held();
  assert.equal(await line(), "30 chaînes en direct", "the home screen never says 0 of a list that is there");
  await page.keyboard.press("ArrowRight");
  assert.match(await line(), /^1.800 films$/);
  await page.keyboard.press("ArrowRight");
  assert.equal(await line(), "40 séries");

  // A room opened before its catalogue says so, then shows its titles and gives them the remote.
  await page.keyboard.press("ArrowLeft");
  await page.keyboard.press("ArrowLeft");
  await page.keyboard.press("Enter");
  await page.locator(".awaits-catalog").waitFor();
  assert.equal(await page.locator(".media-grid h2").innerText(), "Chargement du catalogue…");
  await page.keyboard.press("ArrowRight");
  await release();
  await tiles();
  assert.match(await page.locator(".title-block small").innerText(), /^15 chaînes/, "the country kept for a room outlives the wait");
  await page.waitForFunction(() => document.activeElement.matches(".media-item"));

  // The list read again in the background: the category, its titles and the remote stay.
  await page.evaluate(() => { location.hash = "films"; });
  await tiles();
  await page.locator(".sidebar .side-row", { hasText: "FR Films" }).click();
  await page.waitForFunction(() => /FR Films/.test(document.querySelector(".side-row.selected")?.textContent || "") && document.querySelector(".media-grid .media-item"));
  await page.locator(".media-item").nth(2).focus();
  await hold();
  await page.evaluate(() => { const now = Date.now.bind(Date); Date.now = () => now() + 5 * 86400000; document.dispatchEvent(new Event("visibilitychange")); });
  await held();
  await page.keyboard.press("ArrowRight");
  const title = await focused();
  assert.equal(title, "title Film 3 (2001)", "the titles on screen answer while the new catalogue is made");
  await page.evaluate(() => { document.querySelector(".workbench").dataset.before = ""; });
  await release();
  await page.waitForFunction(() => !document.querySelector("[data-before]") && document.activeElement.matches(".media-item"));
  assert.equal(await focused(), title, "the remote keeps its title when the new catalogue replaces the old one");
  assert.match(await page.locator(".side-row.selected").innerText(), /FR Films/);

  // « À chaque démarrage »: the kept list opens at once, then its provider is asked behind it.
  // « À chaque démarrage » n'a jamais rien demandé jusqu'à la 0.9.83.
  for (const [choice, expected] of [["launch", 1], ["manual", 0], ["1", 0]]) {
    await page.evaluate(choice => {
      const prefs = JSON.parse(localStorage.getItem("flux.web.preferences") || "{}");
      localStorage.setItem("flux.web.preferences", JSON.stringify({ ...prefs, listRefresh: choice }));
    }, choice);
    answers.get_series = answers.get_series.concat({ name: "Nouvelle " + choice, series_id: 9500 + answers.get_series.length, category_id: "4" });
    const before = asked.length;
    await page.goto(url);
    await page.reload();
    await page.locator(".home-name").waitFor();
    await page.waitForFunction(() => /chaînes/.test(document.querySelector("#room-line")?.textContent || ""));
    await page.waitForTimeout(1500);
    assert.equal(asked.slice(before).filter(action => action === "get_series").length, expected, choice + ": " + asked.slice(before));
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const site = await localFixtureServer(), browser = await fixtureBrowser();
  try {
    const context = await browser.newContext({ locale: "fr-FR", viewport: { width: 1920, height: 1080 } }), page = await context.newPage();
    page.setDefaultTimeout(15000);
    const errors = [];
    page.on("pageerror", error => errors.push(String(error)));
    await context.addInitScript(() => {
      const open = IDBFactory.prototype.open;
      let gate = null, free;
      window.catalogueHeld = 0;
      window.holdCatalogue = () => { window.catalogueHeld = 0; gate = new Promise(resolve => { free = resolve; }); };
      window.releaseCatalogue = () => { sessionStorage.removeItem("hold-catalogue"); gate = null; free(); };
      if (sessionStorage.getItem("hold-catalogue")) window.holdCatalogue();
      IDBFactory.prototype.open = function (name, ...rest) {
        if (!gate || name !== "dockiptv.catalog-observations") return open.call(this, name, ...rest);
        window.catalogueHeld++;
        const late = {};
        void gate.then(() => {
          const request = open.call(this, name, ...rest);
          for (const event of ["upgradeneeded", "success", "error"]) request["on" + event] = () => { late.result = request.readyState === "done" && !request.error ? request.result : undefined; late.error = request.error; late["on" + event]?.(); };
        });
        return late;
      };
    });
    await context.route("https://media.test/**", route => {
      const action = new URL(route.request().url()).searchParams.get("action");
      asked.push(action);
      return route.fulfill({ contentType: "application/json", headers: { "Access-Control-Allow-Origin": "*" },
        body: JSON.stringify(action ? answers[action] || [] : { user_info: { auth: 1, status: "Active" } }) });
    });
    await launchSmoke(page, site.url + "/?platform=androidtv");
    assert.deepEqual(errors, []);
    console.log("Catalogue at launch: figures, waiting room, kept country and background refresh OK");
  } finally { await browser.close(); await site.close(); }
}
