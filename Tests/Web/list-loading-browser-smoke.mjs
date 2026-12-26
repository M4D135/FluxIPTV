// The loading panel of a list in a real browser, with a provider of its own on this machine:
//   FLUX_CHROMIUM=<browser> FLUX_PLAYWRIGHT_MODULE=<playwright-core> node Tests/Web/list-loading-browser-smoke.mjs
// « si on charge liste on reste fond accueil et pas d’accès à la barre » (David, 4/12): the form,
// « Actualiser », a list that is due, what stops each of them. The guide has no box any more
// (David, 7/12): it is always read, and only « Annuler » stops a load.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { fixtureBrowser, localFixtureServer } from "./remote-browser-smoke.mjs";

const day = 86400000;
async function fakeProvider() {
  const provider = { delays: {}, failing: "", asked: [] };
  const titles = { get_live_streams: n => ({ name: "Chaîne " + n, stream_id: n, category_id: "1" }),
    get_vod_streams: n => ({ name: "Film " + n, stream_id: 100 + n, category_id: "1", container_extension: "mp4" }),
    get_series: n => ({ name: "Série " + n, series_id: 200 + n, category_id: "1" }) };
  const server = createServer(async (request, response) => {
    const { pathname, searchParams } = new URL(request.url, "http://localhost");
    const action = searchParams.get("action") || "account";
    if (pathname === "/player_api.php") provider.asked.push(action);
    await new Promise(resolve => setTimeout(resolve, provider.delays[action] || 0));
    const answer = (status, body) => {
      response.writeHead(status, { "Content-Type": "application/json", "Access-Control-Allow-Origin": "*" });
      response.end(JSON.stringify(body));
    };
    if (pathname === "/list.m3u") {
      response.writeHead(200, { "Content-Type": "audio/x-mpegurl", "Access-Control-Allow-Origin": "*" });
      response.end("#EXTM3U\n#EXTINF:-1,Une\nhttp://127.0.0.1:9/live/1.ts\n#EXTINF:-1,Film\nhttp://127.0.0.1:9/movie/2.mp4\n");
    } else if (pathname !== "/player_api.php") answer(404, {});
    else if (provider.failing === "all" || provider.failing === action) answer(500, {});
    else if (action === "account") answer(200, { user_info: { auth: searchParams.get("password") === "essai" ? 1 : 0, status: "Active" } });
    else if (titles[action]) answer(200, Array.from({ length: 12 }, (_, n) => titles[action](n + 1)));
    else answer(200, /_categories$/.test(action) ? [{ category_id: "1", category_name: "Essai" }] : {});
  });
  await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
  provider.url = "http://127.0.0.1:" + server.address().port;
  provider.settle = (delays = {}, failing = "") => Object.assign(provider, { delays, failing });
  provider.close = () => { server.closeAllConnections(); return new Promise(resolve => server.close(resolve)); };
  return provider;
}

async function listLoadingSmoke(page, provider, { platform, tv }) {
  const films = ms => provider.settle({ get_vod_streams: ms });
  const panel = page.locator("dialog.list-loading[open]");
  const steps = panel.locator(".list-steps:not([hidden])");
  const cancelKey = panel.locator(".action-cancel");
  const again = page.locator("#main [data-refresh]");
  const shown = () => panel.waitFor();
  const gone = async () => {
    await page.waitForFunction(() => !document.querySelector("dialog.list-loading") && !document.body.classList.contains("list-loads"));
  };
  const text = step => panel.locator(".list-steps li").nth(step).locator(".step-status").innerText();
  const focused = locator => locator.evaluate(node => node === document.activeElement);
  // The kept list has lived in a base of its own since the 5/12 (`keptDB` of web/saved-source.mjs).
  // This bench still looked for it where it was before and found nothing: « the list is kept »
  // failed while the application kept it. The base is opened as the application opens it, so
  // that whichever comes first creates the same store.
  const record = (change = 0, forget = false) => page.evaluate(({ change, forget }) => new Promise(resolve => {
    const open = indexedDB.open("flux.kept-list", 1);
    open.onupgradeneeded = () => open.result.createObjectStore("kept");
    open.onsuccess = () => {
      const tx = open.result.transaction("kept", "readwrite"), store = tx.objectStore("kept"), get = store.get("catalogue");
      let savedAt = 0;
      get.onsuccess = () => {
        if (!get.result) return;
        savedAt = get.result.savedAt - change;
        if (forget) store.delete("catalogue");
        else if (change) store.put({ ...get.result, savedAt }, "catalogue");
      };
      tx.oncomplete = () => { open.result.close(); resolve(savedAt); };
    };
  }), { change, forget });
  /** Nothing of the application but the picture of the home screen. */
  async function alone() {
    const seen = await page.evaluate(() => ["#dock", "#desk-bar", "#zones", "#main", "#home-bar", ".home-shelf", ".sidebar", ".media-item"]
      .filter(name => [...document.querySelectorAll(name)].some(node => node.getClientRects().length && getComputedStyle(node).visibility === "visible")));
    assert.deepEqual(seen, [], "the panel stands alone");
    assert.equal(await page.evaluate(() => document.body.dataset.space), "accueil");
  }
  /** Back where « Actualiser » was pressed, on its key. */
  async function backOn(hash) {
    await gone();
    await page.waitForFunction(() => document.activeElement?.dataset?.refresh !== undefined);
    assert.equal(await page.evaluate(() => location.hash), hash);
    assert(await page.locator("#main").isVisible());
  }
  const home = () => page.locator(".home-name").waitFor();
  const fill = () => page.evaluate(url => {
    document.querySelector(".welcome-load,.add-source").click();
    document.querySelector('[data-format="xtream"]').click();
    for (const [id, value] of [["server", url], ["username", "essai"], ["password", "essai"]]) document.getElementById(id).value = value;
    document.querySelector("#remember-source").checked = true;
    document.querySelector("#connect").focus();
  }, provider.url);

  // ---- The form of a source, stopped, refused, then loaded.
  await page.locator(".welcome-load").waitFor();
  films(4000);
  await fill();
  for (const stop of [() => page.keyboard.press("Escape"), () => page.evaluate(() => history.back()),
    () => panel.locator(".action-cancel").click()]) {
    await page.keyboard.press("Enter");
    await shown();
    assert(await focused(cancelKey), "the cancel key has the focus");
    assert.equal(await page.locator("#source-form").evaluate(node => getComputedStyle(node).visibility), "hidden");
    await alone();
    await stop();
    await gone();
    assert.equal(await page.locator("#source-dialog[open] #password").inputValue(), "essai", "the form comes back filled");
    assert(await focused(page.locator("#connect")));
  }
  provider.settle();
  await page.locator("#password").evaluate(input => { input.value = "faux"; });
  await page.keyboard.press("Enter");
  await page.waitForFunction(() => document.querySelector("#source-result").textContent);
  await gone();
  await page.locator("#password").evaluate(input => { input.value = "essai"; });
  provider.settle({ get_vod_streams: 1500, get_series: 300 }, "get_series");
  await page.keyboard.press("Enter");
  await shown();
  await page.waitForFunction(() => document.querySelector('.list-steps li[data-state="done"]') && document.querySelector('.list-steps li[data-state="failed"]'));
  assert.deepEqual([await text(0), await text(1), await text(2), await text(3)], ["12", "Chargement…", "Indisponible", "En attente"]);
  await home();
  await gone();
  assert.equal(await page.locator("dialog[open]").count(), 0, "a part that failed is no alert");
  // That list lacks a part: it is not kept. The whole of it is.
  provider.settle();
  await page.evaluate(() => { location.hash = "reglages"; });
  await again.focus();
  await page.keyboard.press("Enter");
  await backOn("#reglages");
  for (let n = 0; n < 50 && !await record(); n++) await page.waitForTimeout(50);
  assert(await record() > 0, "the list is kept");

  // ---- « Actualiser » of the catalogue: nothing leads out of the panel but what stops it.
  await page.evaluate(() => { location.hash = "films"; });
  await page.locator(".media-item").first().waitFor();
  await again.focus();
  films(6000);
  const place = await page.evaluate(() => location.href);
  await page.keyboard.press("Enter");
  await shown();
  await alone();
  for (const key of ["h", "t", "f", "s", "v", "/", "r", "d", "z", "Tab", "Tab", "Tab"]) await page.keyboard.press(key);
  await page.evaluate(() => { for (const type of ["keydown", "keyup"]) document.activeElement.dispatchEvent(new KeyboardEvent(type, { key: "MediaPlayPause", bubbles: true, cancelable: true })); });
  const size = page.viewportSize();
  await page.mouse.click(size.width / 2, size.height - 20);
  await page.mouse.click(40, size.height / 2);
  assert.equal(await page.evaluate(() => location.href), place);
  assert(await panel.isVisible());
  await alone();
  await cancelKey.focus();
  // The panel holds its one key: every arrow stays on « Annuler ».
  for (const key of ["ArrowDown", "ArrowUp", "ArrowRight", "ArrowLeft", "ArrowDown", "ArrowRight"]) {
    await page.keyboard.press(key);
    assert(await focused(cancelKey), key + " stays on the cancel key");
  }
  await page.keyboard.press("Escape");
  await backOn("#films");
  const stops = [() => page.evaluate(() => history.back()), () => panel.locator(".action-cancel").click(),
    // What the application of Android sends for its Back.
    () => page.evaluate(() => { if (document.dispatchEvent(new Event("flux-remote-back", { cancelable: true }))) [...document.querySelectorAll("dialog[open]")].pop().close(); })];
  for (const stop of stops) {
    await page.keyboard.press("Enter");
    await shown();
    await stop();
    await backOn("#films");
  }
  const count = provider.asked.length;
  await page.waitForTimeout(300);
  assert.equal(provider.asked.length, count, "nothing more is asked once it is stopped");
  films(400);
  await page.keyboard.press("Enter");
  await shown();
  await backOn("#films");
  assert.equal(await page.evaluate(() => Boolean(history.state?.fluxLoading)), false);
  assert(await page.locator(".media-item").count() > 0);
  provider.settle({}, "all");
  await page.keyboard.press("Enter");
  await page.locator("#message-dialog[open]").waitFor();
  assert.match(await page.locator("#message-body").innerText(), /La source précédente reste disponible/);
  await page.keyboard.press("Escape");
  await backOn("#films");

  // ---- Under a player, the panel waits for it to be left.
  await page.evaluate(() => { location.hash = "direct"; });
  await page.locator(".media-item").first().waitFor();
  await page.locator(".media-item").first().click();
  await page.locator("#play-dialog[open]").waitFor();
  films(2500);
  await page.evaluate(() => document.querySelector("#main [data-refresh]").click());
  await page.waitForTimeout(400);
  assert.equal(await page.locator("dialog.list-loading[open]").count(), 0);
  assert(await page.locator("#play-dialog").isVisible());
  await page.evaluate(() => document.querySelector("#play-dialog").close());
  await shown();
  await gone();

  // ---- A list that is not due opens without its provider, and one that is has its steps.
  await page.evaluate(() => { location.hash = "accueil"; });
  await home();
  provider.settle();
  provider.asked.length = 0;
  await page.reload();
  await home();
  assert.deepEqual(provider.asked, []);
  let saved = await record(2 * day);
  // A due catalogue must not be decrypted alongside its replacement. On a
  // cancellation, the very same copy must still be there to fall back to.
  await page.addInitScript(() => {
    const decrypt = SubtleCrypto.prototype.decrypt;
    window.catalogueReads = 0;
    SubtleCrypto.prototype.decrypt = function (...args) {
      if (args[2].byteLength > 2000) window.catalogueReads++;
      return decrypt.apply(this, args);
    };
  });
  films(5000);
  await page.reload();
  await steps.waitFor();
  await page.waitForFunction(() => document.querySelector('.list-steps li[data-state="done"]'));
  assert.equal(await page.evaluate(() => window.catalogueReads), 0);
  assert(await focused(cancelKey));
  await alone();
  await page.keyboard.press("Enter");
  await home();
  await gone();
  assert(await page.locator("#dock").isVisible());
  assert.equal(await record(), saved, "the kept list comes back with its date");
  assert.ok(await page.evaluate(() => window.catalogueReads > 0));
  assert.equal(await page.locator("dialog[open]").count(), 0);
  // A Back before it is known whether the list is due: the kept list, not the page of a new installation.
  provider.asked.length = 0;
  let slow = 1500;
  await page.route("**/version.json", async route => {
    await new Promise(resolve => setTimeout(resolve, slow));
    await route.continue().catch(() => {});
  });
  await page.reload();
  await panel.locator(".list-panel.plain").waitFor();
  await page.waitForTimeout(400);
  await page.keyboard.press("Escape");
  await page.waitForTimeout(100);
  assert.equal(await panel.locator(".list-keys").isHidden(), true, "nothing is left to cancel");
  // The browser of a phone closes a dialog at the second Back, whatever it is told.
  await page.evaluate(() => document.querySelector("dialog.list-loading").close());
  await page.waitForTimeout(100);
  assert(await panel.isVisible());
  await alone();
  await home();
  await gone();
  assert.deepEqual(provider.asked, [], "its provider was not asked");
  assert.equal(await record(), saved);
  assert.equal(await page.locator("dialog[open]").count(), 0);
  slow = 0;
  // A Back while a list that is not due is being opened: it opens.
  saved = await record(-2 * day);
  await page.addInitScript(() => {
    const open = SubtleCrypto.prototype.decrypt;
    SubtleCrypto.prototype.decrypt = async function (...asked) {
      if (asked[2].byteLength > 2000) await new Promise(resolve => setTimeout(resolve, 1500));
      return open.apply(this, asked);
    };
  });
  await page.reload();
  await panel.locator(".list-panel.plain").waitFor();
  await page.waitForTimeout(400);
  await page.keyboard.press("Escape");
  await home();
  await gone();
  assert.deepEqual(provider.asked, []);
  assert.equal(await record(), saved);
  // Its provider fails: the kept list and its message.
  await record(2 * day);
  provider.settle({}, "all");
  await page.reload();
  await page.locator("#message-dialog[open]").waitFor();
  assert.match(await page.locator("#message-body").innerText(), /La liste n’a pas pu être mise à jour/);
  await page.keyboard.press("Escape");
  await home();
  // Nothing kept: the home screen and its bar, without an alert.
  await record(0, true);
  films(5000);
  await page.reload();
  await steps.waitFor();
  await page.keyboard.press("Escape");
  await gone();
  assert(await page.locator(".welcome-load").isVisible());
  assert(await page.locator("#dock").isVisible());
  assert.equal(await page.locator("dialog[open]").count(), 0);
  // It is read to its end, and kept with the date of this reading.
  films(300);
  provider.asked.length = 0;
  await page.reload();
  await home();
  await gone();
  for (let n = 0; n < 50 && !await record(); n++) await page.waitForTimeout(50);
  assert(Date.now() - await record() < 30000);
  // The TV also signals visibility on resume. A finished load stays finished.
  await page.evaluate(() => {
    for (let i = 0; i < 5; i++) document.dispatchEvent(new Event("visibilitychange"));
  });
  await page.waitForTimeout(500);
  assert.equal(provider.asked.filter(action => action === "account").length, 1);
  assert.equal(provider.asked.filter(action => action === "get_vod_streams").length, 1);
  await gone();

  // ---- A playlist comes in one piece, and its guide step says it is unavailable.
  await page.evaluate(() => { location.hash = "reglages"; });
  await page.locator(".add-source").waitFor();
  await page.evaluate(url => {
    document.querySelector(".add-source").click();
    document.querySelector('[data-format="url"]').click();
    document.querySelector("#address").value = url;
    document.querySelector("#connect").focus();
  }, provider.url + "/list.m3u");
  provider.settle({ account: 1500 });
  await page.keyboard.press("Enter");
  await shown();
  await page.waitForFunction(() => document.querySelectorAll('.list-steps li[data-state="loading"]').length === 3);
  assert.equal(await text(3), "Indisponible");
  await home();
  await gone();

  // ---- What is written is never smaller than on a phone, and stays in the window.
  provider.settle({ account: 20000 });
  await page.evaluate(() => { location.hash = "reglages"; });
  await again.focus();
  await page.keyboard.press("Enter");
  await shown();
  for (const [width, height] of [[1920, 1080], [1280, 720], [960, 620], [960, 540], [768, 1024], [844, 390], [568, 320], [412, 915], [390, 844], [320, 568]]) {
    await page.setViewportSize({ width, height });
    const found = await panel.evaluate(dialog => ({
      least: Math.min(...[...dialog.querySelectorAll(".step-status,strong,small,h2,.action-cancel")].map(node => parseFloat(getComputedStyle(node).fontSize))),
      cut: [...dialog.querySelectorAll(".step-status,strong,small,h2,button")].filter(node => node.scrollWidth > node.clientWidth + 1).map(node => node.className || node.textContent),
      outside: dialog.scrollWidth > dialog.clientWidth || dialog.scrollHeight > dialog.clientHeight,
      lines: [...dialog.querySelectorAll(".step-status")].map(node => Math.round(node.getBoundingClientRect().height / parseFloat(getComputedStyle(node).fontSize) * 10) / 10),
    }));
    const where = platform + " " + width + "x" + height;
    if (!tv) assert(found.least >= 11.7, where + " " + found.least);
    assert.deepEqual(found.cut, [], where);
    assert.equal(found.outside, false, where);
    assert(found.lines.every(lines => lines < 2), where + " " + found.lines);
  }
  await page.setViewportSize(size);
  await page.keyboard.press("Escape");
  await backOn("#reglages");
  console.log(platform + ": formulaire, Actualiser, lancement dû, arrêt précoce, lecteur, M3U et tailles OK");
}

const browser = await fixtureBrowser(), server = await localFixtureServer(), provider = await fakeProvider();
try {
  for (const platform of (process.env.FLUX_TEST_PLATFORMS || "web,androidtv,androidtv-compat").split(",")) {
    const context = await browser.newContext({ viewport: { width: 1280, height: 720 }, locale: "fr-FR" });
    const page = await context.newPage();
    if (platform.endsWith("-compat")) await page.addInitScript(() => { Object.hasOwn = undefined; });
    const errors = [];
    page.on("pageerror", error => errors.push(error.message));
    await page.route("**/*", route => new URL(route.request().url()).hostname === "127.0.0.1" ? route.fallback() : route.abort());
    await page.goto(server.url + "/?platform=" + platform.replace("-compat", ""));
    await listLoadingSmoke(page, provider, { platform, tv: platform !== "web" });
    assert.deepEqual(errors, []);
    await context.close();
  }
} finally { await browser.close(); await server.close(); await provider.close(); }
