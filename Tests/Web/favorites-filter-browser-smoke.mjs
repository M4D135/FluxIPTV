// The lists of favourites under a filter of languages, in a real browser, with a provider of its own on this machine:
//   FLUX_CHROMIUM=<browser> FLUX_PLAYWRIGHT_MODULE=<playwright-core> node Tests/Web/favorites-filter-browser-smoke.mjs [folder of the captures]
// « gros souci favoris zero dans serie-favoris et dans menu favoris full. present sur accueil par contre par ex et
// taggé favoris sur la jaquette. » (David, 10/12): three Spanish series kept, the series filtered on French, and every
// list said 0 until the 0.9.63. A list shows all it keeps; the languages sort the catalogue only.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import path from "node:path";
import { fixtureBrowser, localFixtureServer } from "./remote-browser-smoke.mjs";
const shots = process.argv[2];

const series = [...[1, 2, 3].map(n => "ES - La casa " + n), ...Array.from({ length: 9 }, (_, n) => "FR - Les saisons " + (n + 1))];
const provider = createServer((request, response) => {
  const { pathname, searchParams } = new URL(request.url, "http://localhost");
  const action = searchParams.get("action") || "account";
  const answer = body => { response.writeHead(200, { "Content-Type": "application/json", "Access-Control-Allow-Origin": "*" }); response.end(JSON.stringify(body)); };
  if (pathname !== "/player_api.php") { response.writeHead(404).end(); return; }
  if (action === "account") answer({ user_info: { auth: 1, status: "Active" } });
  else if (action === "get_series") answer(series.map((name, n) => ({ name, series_id: 200 + n, category_id: "1" })));
  else if (action === "get_live_streams") answer([{ name: "Chaîne 1", stream_id: 1, category_id: "1" }]);
  else if (action === "get_vod_streams") answer([{ name: "FR - Film 1", stream_id: 101, category_id: "1", container_extension: "mp4" }]);
  else answer(/_categories$/.test(action) ? [{ category_id: "1", category_name: "Essai" }] : {});
});
await new Promise(resolve => provider.listen(0, "127.0.0.1", resolve));
const providerURL = "http://127.0.0.1:" + provider.address().port;
const browser = await fixtureBrowser(), server = await localFixtureServer();
let failed = false;
try {
  for (const platform of ["web", "androidtv"]) {
    const context = await browser.newContext({ viewport: { width: 1280, height: 720 }, locale: "fr-FR" });
    const page = await context.newPage();
    const errors = [];
    page.on("pageerror", error => errors.push(error.message));
    await page.route("**/*", route => new URL(route.request().url()).hostname === "127.0.0.1" ? route.fallback() : route.abort());
    await page.goto(server.url + "/?platform=" + platform);
    await page.locator(".welcome-load").waitFor();
    await page.evaluate(url => {
      document.querySelector(".welcome-load,.add-source").click();
      document.querySelector('[data-format="xtream"]').click();
      for (const [id, value] of [["server", url], ["username", "essai"], ["password", "essai"]]) document.getElementById(id).value = value;
      document.querySelector("#remember-source").checked = true;
      document.querySelector("#connect").click();
    }, providerURL);
    await page.locator(".home-name").waitFor();
    const titles = () => page.evaluate(() => [...document.querySelectorAll("#main .media-item")].map(node => (node.getAttribute("aria-label") || node.innerText).trim().split("\n")[0]));
    const go = async hash => { await page.evaluate(h => { location.hash = h; }, hash); await page.waitForTimeout(700); };
    await go("series");
    await page.locator("#main .media-item").first().waitFor();
    assert.equal((await titles()).length, 12, "the twelve series of the provider");
    // The three Spanish series are kept, by the key the page itself gives their tiles.
    const keys = await page.evaluate(() => [...document.querySelectorAll("#main .media-item")]
      .filter(node => /ES - La casa/.test(node.getAttribute("aria-label") || node.innerText)).map(node => node.dataset.favoriteKey));
    assert.equal(keys.filter(Boolean).length, 3, "three keys to keep: " + JSON.stringify(keys));
    await page.evaluate(kept => localStorage.setItem("flux.web.collections", JSON.stringify({ Favoris: kept })), keys);
    await page.reload();
    // The page opens again where it was: on the series, from the list kept on the device.
    await page.locator("#main .media-item, .home-name").first().waitFor();
    await go("series");
    await page.locator("#main .media-item").first().waitFor();
    assert.equal(await page.evaluate(() => document.querySelectorAll("#main .media-item.is-favorite").length), 3, "three tiles wear the star");
    // The series are filtered on French.
    await page.locator("#main .region").click();
    const rows = page.locator("#message-dialog[open] .assign-row");
    await rows.first().waitFor();
    const names = await rows.allInnerTexts();
    const french = names.findIndex(name => /fran[çc]ais/i.test(name));
    assert(french >= 0, "a row for French among " + JSON.stringify(names));
    await rows.nth(french).click();
    await page.locator("#message-dialog[open] .action-confirm").click();
    await page.waitForTimeout(900);
    const filtered = await titles();
    assert.equal(filtered.length, 9, "the catalogue shows the nine French series: " + JSON.stringify(filtered));
    assert(filtered.every(name => /FR - /.test(name)));
    if (shots) await page.screenshot({ path: path.join(shots, platform + "-1-series-filtrees-francais.png") });
    // What the column says of the list of favourites, then the list itself.
    const side = await page.evaluate(() => [...document.querySelectorAll("#main .side-row, .sidebar .side-row")]
      .map(node => node.innerText.replace(/\s+/g, " ").trim()).filter(text => /favoris/i.test(text)));
    const favourites = page.locator("#main .side-row, .sidebar .side-row").filter({ hasText: /Favoris/ }).first();
    await favourites.click();
    await page.waitForTimeout(900);
    const kept = await titles();
    if (shots) await page.screenshot({ path: path.join(shots, platform + "-2-series-favoris.png") });
    assert.equal(kept.length, 3, "the list of favourites shows its three Spanish series: " + JSON.stringify(kept));
    assert(kept.every(name => /ES - La casa/.test(name)));
    assert(side.some(text => /\b3\b/.test(text)), "the column counts three favourites: " + JSON.stringify(side));
    // The screen of the favourites.
    await go("favoris");
    await page.waitForTimeout(600);
    const screen = await page.evaluate(() => document.querySelector("#main").innerText.replace(/\s+/g, " ").slice(0, 400));
    if (shots) await page.screenshot({ path: path.join(shots, platform + "-3-ecran-favoris.png") });
    assert(/\b3\b/.test(screen), "the screen of the favourites counts three series: " + screen);
    assert.deepEqual(errors, []);
    console.log(platform + ": 9 séries françaises au catalogue filtré, 3 séries espagnoles dans Séries › Favoris et à l’écran Favoris OK");
    await context.close();
  }
} catch (error) { failed = true; console.error(String(error.stack || error).slice(0, 1500)); }
finally { await browser.close(); await server.close(); provider.closeAllConnections(); await new Promise(resolve => provider.close(resolve)); }
process.exit(failed ? 1 : 0);
