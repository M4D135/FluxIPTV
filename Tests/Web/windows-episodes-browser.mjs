// The Windows renderer, with the preload bridge and provider replaced by local fixtures.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { extname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { createPersonalProfile, PERSONAL_LIBRARY_KEY } from "../../web/personal-library.mjs";
import { fixtureBrowser } from "./remote-browser-smoke.mjs";

const root = fileURLToPath(new URL("../../web/", import.meta.url));
const types = { mjs:"text/javascript", js:"text/javascript", html:"text/html", css:"text/css",
  json:"application/json", xcstrings:"application/json", jpg:"image/jpeg", mp4:"video/mp4", woff2:"font/woff2" };
const series = "FR - Horizons (2026) (IT)";
const photos = ["series-cosmos", "series-enquete", "series-3", "direct-stade", "favoris-vinyles", "cinema"];
const titles = ["Épisode 1", "La traversée", "Retour au port", "Le match", "La collection", "Dernière séance"];
const episodes = (season, count) => Array.from({length:count}, (_, index) => {
  const n = index + 1;
  const still = "https://dock.test/assets/" + photos[index % photos.length] + ".jpg";
  return { id:100 * season + n, season, episode_num:n, container_extension:"mp4",
    title:series + " - S0" + season + "E" + String(n).padStart(2, "0") + " - " + (titles[index] || "Épisode " + n),
    info:{ duration:"00:42:00", movie_image:n === 7 ? "" : n === 8 ? "https://dock.test/missing.jpg" : still } };
});
let single = false;
const browser = await fixtureBrowser();
const page = await browser.newPage({locale:"fr-FR", viewport:{width:1366,height:768}});
const errors = [];
page.on("pageerror", error => errors.push(error.message));
page.setDefaultTimeout(7500);
const profile = createPersonalProfile("Principal", false, "principal");
profile.preferences.hideSpoilers = true;
await page.addInitScript(({key, profile}) => {
  if (location.search === "?hidden") localStorage.setItem(key, JSON.stringify({
    schemaVersion:1, activeProfileID:profile.id, profiles:[profile]
  }));
  let history = {};
  window.dockWindows = { playback() {}, toggleFullscreen() {}, exitFullscreen() {}, onFullscreen() {},
    update:async () => "aborted", cancelUpdate() {}, history(_, changes) { return Object.assign(history, changes); } };
  localStorage.setItem("flux.web.preferences", JSON.stringify({interfaceLanguage:"fr", ficheFacts:"off", trailers:"off"}));
}, { key:PERSONAL_LIBRARY_KEY, profile });
await page.route("**/*", async route => {
  const url = new URL(route.request().url()), action = url.searchParams.get("action");
  if (url.hostname === "media.test" && url.pathname === "/player_api.php") {
    let data = [];
    if (!action) data = {user_info:{auth:1,status:"Active"}};
    else if (action.endsWith("_categories")) data = [{category_id:"1", category_name:"Essai"}];
    else if (action === "get_series") data = [{series_id:single ? 10 : 9,name:series,category_id:"1"}];
    else if (action === "get_series_info") data = {info:{name:series}, episodes:single ? {1:episodes(1,4)} : {1:episodes(1,12),2:episodes(2,2)}};
    return route.fulfill({ json:data, headers:{"access-control-allow-origin":"*"} });
  }
  if (url.hostname === "media.test" && url.pathname.endsWith(".mp4")) {
    const body = await readFile(resolve(root,"assets/series.mp4"));
    const from = Number(/^bytes=(\d+)-/.exec(route.request().headers().range)?.[1] || 0);
    return route.fulfill({body:body.subarray(from),status:206,contentType:"video/mp4",
      headers:{"accept-ranges":"bytes","access-control-allow-origin":"*","content-range":`bytes ${from}-${body.length-1}/${body.length}`}});
  }
  if (url.hostname !== "dock.test") return route.abort();
  const file = resolve(root, "." + (url.pathname === "/" ? "/index.html" : url.pathname));
  if (!file.startsWith(root)) return route.abort();
  try { return await route.fulfill({ body:await readFile(file), contentType:types[extname(file).slice(1)] || "application/octet-stream" }); }
  catch { return route.fulfill({body:"",status:404}); }
});
const key = k => page.keyboard.press(k);
const panel = page.locator("#episode-panel"), cards = panel.locator(".episode-card");
const open = page.getByRole("button",{name:"Épisodes",exact:true});
const focused = locator => locator.evaluate(node => node === document.activeElement);
async function start() {
  await page.goto("https://dock.test/" + (single ? "?hidden" : ""));
  await page.locator(".welcome-load").click();
  await page.locator('[data-format="xtream"]').click();
  const remember = page.locator("#remember-source");
  assert.ok(await remember.isVisible() && await remember.isChecked());
  // The first demo is temporary. The next launch must accept another one.
  if (!single) await remember.uncheck();
  await page.locator("#server").fill("https://media.test");
  await page.locator("#username").fill("fixture");
  await page.locator("#password").fill("fixture");
  await page.locator("#connect").click();
  await page.locator(".home-name").waitFor();
  await page.evaluate(() => location.hash = "series");
  await page.locator(".media-item").first().click();
  await page.locator("#details .episode-card").first().click();
  await page.waitForFunction(() => document.querySelector("#player").currentTime > 0);
  await page.locator("#player").evaluate(video => video.pause());
  await open.click();
  await cards.first().waitFor();
}
try {
  await start();
  assert.equal(await cards.count(),12);
  assert.ok(await focused(cards.first()));
  assert.equal(await cards.first().locator("strong").innerText(), "Épisode 1");
  assert.match(await cards.nth(1).locator("strong").innerText(), /^2\s+La traversée$/);
  await page.waitForFunction(() => [...document.querySelectorAll("#episode-panel .episode-art img")].slice(0,5).every(img => img.naturalWidth));
  for (const [width, height] of [[960,540],[1920,1080],[1366,768]]) {
    await page.setViewportSize({width,height});
    await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
    const box = await panel.boundingBox(), a = await cards.first().boundingBox(), b = await cards.nth(1).boundingBox();
    assert.ok(box.y > height * .58 && box.y + box.height <= height && box.width > width * .9,JSON.stringify(box));
    assert.ok(b.x > a.x && b.y === a.y && a.y + a.height <= height);
    const art = await cards.first().locator(".episode-art").boundingBox();
    assert.ok(Math.abs(art.width / art.height - 16/9) < .02);
    // AppKit, keys-episode-banner.png at 1366 × 768 (in logical points).
    if (width === 1366) {
      assert.ok(Math.abs(art.x - 57) < 1 && Math.abs(art.y - 537) < 1, JSON.stringify(art));
      assert.ok(Math.abs(art.width - 238.5) < 1 && Math.abs(art.height - 134) < 1);
    }
  }
  await key("ArrowRight");
  assert.ok(await focused(cards.nth(1)));
  assert.equal(await cards.first().getAttribute("aria-current"), "true");
  await panel.locator(".episode-panel-mark").nth(2).click();
  await cards.nth(2).locator(".episode-duration").filter({hasText:"Vu"}).waitFor();
  await page.mouse.move(0,0);
  await cards.first().focus();
  await key("ArrowRight");
  if (process.env.EPISODE_CAPTURE) await page.screenshot({path:process.env.EPISODE_CAPTURE});
  await cards.nth(1).focus();
  await key("End");
  assert.ok(await focused(cards.last()));
  assert.ok((await cards.last().boundingBox()).x < 1366);
  assert.equal(await cards.nth(6).locator("img").count(),0);
  await page.waitForFunction(() => !document.querySelectorAll("#episode-panel .episode-art")[7].querySelector("img"));
  assert.equal(await cards.nth(7).locator(".episode-art").textContent(),"8");
  await key("ArrowUp");
  await key("ArrowRight");
  assert.equal(await cards.count(),2);
  await key("ArrowDown");
  assert.ok(await focused(cards.first()));
  await page.locator("#play-dialog").evaluate(dialog => dialog.classList.add("hide-controls"));
  await key("Escape");
  assert.ok(await focused(open));
  await open.click();
  await panel.waitFor();
  await page.locator("#player").click({position:{x:200,y:130}});
  assert.ok(await panel.isHidden());
  await open.click();
  await cards.nth(2).click();
  await page.waitForFunction(() => document.querySelector("#player").currentSrc.endsWith("/103.mp4"));
  assert.ok(await panel.isHidden());
  single = true;
  await start();
  assert.equal(await cards.count(), 4);
  assert.ok(await panel.locator(".series-seasons").isHidden());
  assert.equal(await cards.locator("img").count(), 0);
  assert.doesNotMatch(await panel.innerText(), /La traversée|Retour au port/);
  const mark = panel.locator(".episode-panel-mark").nth(1);
  await mark.click();
  await cards.nth(1).locator("img").waitFor();
  await mark.click();
  await cards.nth(1).locator("img").waitFor({state:"detached"});
  assert.ok(await focused(mark));
  assert.doesNotMatch(await panel.innerText(), /La traversée/);
  await cards.first().click();
  assert.ok(await panel.isHidden());
  assert.ok(await page.locator("#player").evaluate(video => video.paused));
  await page.goto("https://dock.test/?hidden");
  await page.locator(".home-name").waitFor();
  assert.equal(await page.evaluate(async () => (await (await import("./saved-source.mjs")).savedSource())?.format), "xtream");
  assert.deepEqual(errors,[]);
  console.log("Windows · bandeau en bas, images et replis, titre, vu, saisons, clavier, retour et lecture.");
} catch (error) {
  console.error(errors, await page.locator("body").innerText().then(s=>s.slice(-460)));
  throw error;
} finally { await browser.close(); }
