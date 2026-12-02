import assert from "node:assert/strict";
import { readFile, mkdir } from "node:fs/promises";
import { localFixtureServer, fixtureBrowser, heldDirectionSmoke } from "./remote-browser-smoke.mjs";

const browser = await fixtureBrowser();
const server = await localFixtureServer();
const desktopSource = await readFile(new URL("../../web/desktop.mjs", import.meta.url), "utf8");
const fixtureSource = desktopSource.replace('  return {\n    label: "Catalogue local de démonstration",', `
  for (const kind of ["live", "movie", "series"]) {
    const model = items.find(item => item.kind === kind);
    for (let number = 1; number <= 10000; number++) items.push({...model,
      id:"fixture-" + kind + "-" + number,
      title:"Fixture " + kind + " " + String(number).padStart(5,"0")});
  }
  return {
    label: "Catalogue local de démonstration",`);
assert.notEqual(fixtureSource, desktopSource);
try {
  const context = await browser.newContext({viewport:{width:1920,height:1080},locale:"fr-FR"});
  const page = await context.newPage();
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  await page.addInitScript(() => localStorage.setItem("flux.web.preferences", JSON.stringify({interfaceLanguage:"fr",preview:"off"})));
  await page.route("**/*", route => new URL(route.request().url()).hostname === "127.0.0.1" ? route.continue() : route.abort());
  await page.route("**/desktop.mjs", route => route.fulfill({contentType:"text/javascript", body:fixtureSource}));
  await page.goto(server.url + "/?platform=androidtv#demo");
  await page.locator("#dock [data-room=films]").click();
  const grid = page.locator(".continuous-grid");
  const axis = page.locator("[data-catalog-axis]");
  const index = () => page.evaluate(() => Number(document.activeElement.dataset.catalogIndex));
  const identity = () => page.evaluate(() => document.activeElement.dataset.catalogId);
  const press = async (key, count) => { for (let i=0;i<count;i++) await page.keyboard.press(key); };
  await grid.locator('[data-catalog-index="0"]').focus();
  const columns = Number(await grid.getAttribute("data-catalog-lanes"));
  await page.keyboard.press("ArrowRight");
  await press("ArrowDown", 20);
  assert.equal(await index(), 20 * columns + 1);
  await press("ArrowUp", 20);
  assert.equal(await index(), 1);
  await page.keyboard.press("End");
  assert.equal(await index(), 10011);
  assert(await grid.locator(".media-item").count() < 160);
  await page.keyboard.press("Home");
  await press("ArrowDown", 21);
  const kept = await identity();
  if (process.env.FLUX_SCREENSHOTS) {
    await mkdir(process.env.FLUX_SCREENSHOTS,{recursive:true});
    await page.screenshot({path:process.env.FLUX_SCREENSHOTS + "/web-continuous-grid-vertical.png"});
  }
  await axis.click();
  assert.equal(await axis.evaluate(node => node === document.activeElement), true);
  assert.equal(await grid.getAttribute("data-scroll-axis"), "horizontal");
  assert.equal(await grid.locator('[aria-selected="true"]').getAttribute("data-catalog-id"), kept);
  await page.keyboard.press("ArrowDown");
  assert.equal(await identity(), kept);
  await page.keyboard.press("Home");
  const lanes = Number(await grid.getAttribute("data-catalog-lanes"));
  await press("ArrowRight", 110);
  assert.equal(await index(), 110 * lanes);
  assert(await grid.evaluate(node => node.scrollLeft) > 0);
  await press("ArrowLeft", 110);
  assert.equal(await index(), 0);
  await page.keyboard.press("End");
  assert.equal(await index(), 10011);
  assert(await grid.locator(".media-item").count() < 160);
  assert.equal(await page.locator(".pages").count(), 0);
  assert.equal(await page.getByRole("button", {name:/Page précédente|Page suivante/}).count(), 0);
  const search = page.locator(".catalog-search input");
  await search.fill("00999");
  await axis.click();
  assert.equal(await search.inputValue(), "00999");
  await page.keyboard.press("ArrowDown");
  assert.equal(await identity(), "fixture-movie-999");
  await search.fill("no fixture has this title");
  await page.locator(".empty-grid").waitFor();
  await search.fill("");
  await axis.focus(); await page.keyboard.press("ArrowDown");
  assert.equal(await identity(), "fixture-movie-999");
  // A viewport change recomputes rows but keeps the selected ID and active tile.
  await press("ArrowDown", 10);
  const resizedID = await identity();
  await axis.click(); await page.keyboard.press("ArrowDown");
  await page.setViewportSize({width:1280,height:720});
  await page.waitForFunction(id => document.querySelector('.continuous-grid [aria-selected="true"]')?.dataset.catalogId === id, resizedID);
  assert.equal(await identity(), resizedID);
  if (process.env.FLUX_SCREENSHOTS) {
    await mkdir(process.env.FLUX_SCREENSHOTS,{recursive:true});
    await page.screenshot({path:process.env.FLUX_SCREENSHOTS + "/web-continuous-grid-horizontal.png"});
  }
  // The setting is shared by all catalogues, and remains after leaving the room.
  await page.evaluate(() => { location.hash="direct"; });
  await grid.waitFor();
  assert.equal(await grid.getAttribute("data-scroll-axis"), "horizontal");
  await grid.locator('[data-catalog-index="0"]').focus();
  const liveLanes = Number(await grid.getAttribute("data-catalog-lanes"));
  await press("ArrowRight", 110);
  assert.equal(await index(), 110 * liveLanes);
  await press("ArrowLeft", 110);
  assert.equal(await index(), 0);
  await page.evaluate(() => { location.hash="series"; });
  await grid.waitFor();
  await grid.locator('[data-catalog-index="0"]').focus();
  await page.keyboard.press("End");
  assert.equal(await index(),10000);
  assert(await grid.locator(".media-item").count() <160);
  // Reassigned OK preserves short/long presses and never opens both dialogs.
  await page.evaluate(() => { location.hash="reglages"; });
  await page.getByRole("button",{name:"Télécommande",exact:true}).click();
  await page.locator('[data-remote-profile="keyboard"]').click();
  await page.locator('[data-remote-action="select"]').click();
  await page.keyboard.press("F2");
  await page.keyboard.press("f");
  await grid.waitFor();
  await page.keyboard.press("Home");
  await grid.locator(".media-item").first().focus();
  await page.keyboard.down("F2");
  await page.locator("#lists-dialog[open]").waitFor({timeout:3000});
  await page.keyboard.up("F2");
  assert.equal(await page.locator("#detail-dialog[open]").count(),0);
  await page.keyboard.press("Escape");
  await page.keyboard.press("F2");
  await page.locator("#detail-dialog[open]").waitFor();
  assert.equal(await page.locator("#lists-dialog[open]").count(),0);
  await page.keyboard.press("Escape");
  // Held remapped directions follow the newly focused tile on every repeat.
  // OK deliberately keeps its original target, as exercised above.
  await page.evaluate(() => { location.hash="reglages"; });
  await page.getByRole("button",{name:"Télécommande",exact:true}).click();
  await page.locator('[data-remote-action="right"]').click();
  await page.keyboard.press("F3");
  await page.keyboard.press("f");
  await heldDirectionSmoke(page, "F3");
  for (const room of ["films", "direct", "series"]) {
    await page.evaluate(room => { location.hash = room; }, room);
    await grid.locator(".media-item").first().focus();
    const favorites = await page.evaluate(() => localStorage.getItem("flux.web.collections"));
    await page.keyboard.down("F2");
    await page.locator("#lists-dialog[open]").waitFor({timeout:3000});
    await page.keyboard.up("F2");
    assert.equal(await page.locator("#detail-dialog[open],#play-dialog[open]").count(), 0);
    assert.equal(await page.evaluate(() => localStorage.getItem("flux.web.collections")), favorites);
    await page.keyboard.press("Escape");
    await page.waitForFunction(() => !history.state?.fluxCollection);
    await page.keyboard.press("F2");
    await page.locator(room === "direct" ? "#play-dialog[open]" : "#detail-dialog[open]").waitFor();
    if (room !== "direct") {
      const play = page.locator("#details .detail-primary-actions .accent");
      const favorite = page.locator("#details .detail-primary-actions .favorite-control");
      await favorite.waitFor();
      const p = await play.boundingBox(), f = await favorite.boundingBox();
      assert(f.x >= p.x + p.width, "Favoris remains to the right of Voir");
      assert(Math.abs(f.y - p.y) < 2, "the primary actions stay on one row");
      await play.focus();
      await page.keyboard.press("F3");
      assert.equal(await favorite.evaluate(node => node === document.activeElement), true);
      if (room === "films") {
        const viewport = page.viewportSize();
        await page.setViewportSize({width:320,height:568});
        await favorite.click(); // The credits must not cover the actions on a short phone.
        await page.locator("#lists-dialog[open]").waitFor();
        await page.keyboard.press("Escape");
        await page.waitForFunction(() => !history.state?.fluxCollection);
        await page.setViewportSize(viewport);
      } else {
        const episodes = page.locator("#details .episode-list button");
        await episodes.nth(2).hover();
        assert.equal(await episodes.nth(2).getAttribute("aria-current"), "true");
        await page.locator('#details [data-season="2"]').focus();
        await page.keyboard.press("F2");
        await page.waitForFunction(() => document.querySelector('#details [data-season="2"]').getAttribute("aria-pressed") === "true");
        await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
        assert.equal(await episodes.first().getAttribute("aria-current"), "true", "a stationary pointer keeps the keyboard's season selection");
        await page.setViewportSize({width:390,height:844});
        const row = page.locator("#lists-body").getByRole("button", {name:"Favoris",exact:true});
        for (const saved of [false, true]) {
          assert.equal(await favorite.getAttribute("aria-label"), saved ? "Dans les favoris" : "Favoris");
          const playBox = await play.boundingBox(), favoriteBox = await favorite.boundingBox();
          assert(playBox && favoriteBox, "the selected episode keeps both actions visible on a phone");
          assert(Math.abs(favoriteBox.y - playBox.y) < 2 && favoriteBox.x >= playBox.x + playBox.width);
          assert(playBox.x >= 0 && favoriteBox.x + favoriteBox.width <= 390 && favoriteBox.y + favoriteBox.height <= 844);
          await favorite.focus();
          await page.keyboard.press("ArrowLeft");
          assert.equal(await play.evaluate(node => node === document.activeElement), true);
          await page.keyboard.press("F3");
          assert.equal(await favorite.evaluate(node => node === document.activeElement), true);
          await page.keyboard.press("F2");
          await row.waitFor();
          assert.equal(await row.getAttribute("aria-pressed"), String(saved));
          await row.click();
          await page.keyboard.press("Escape");
          await page.waitForFunction(() => !history.state?.fluxCollection);
        }
        assert.equal(await favorite.getAttribute("aria-label"), "Favoris");
      }
    }
    await page.keyboard.press("Escape");
  }
  await page.setViewportSize({width:1920,height:1080});
  await page.evaluate(() => { location.hash="films"; });
  const tile = grid.locator(".media-item").first();
  await tile.scrollIntoViewIfNeeded();
  const box = await tile.boundingBox();
  const input = await context.newCDPSession(page);
  await input.send("Emulation.setTouchEmulationEnabled", {enabled:true});
  const point = {x:Math.floor(box.x + box.width/2), y:Math.floor(box.y + box.height/2)};
  const before = await page.evaluate(() => localStorage.getItem("flux.web.collections"));
  await input.send("Input.dispatchTouchEvent", {type:"touchStart",touchPoints:[point]});
  await page.locator("#lists-dialog[open]").waitFor();
  await input.send("Input.dispatchTouchEvent", {type:"touchEnd",touchPoints:[]});
  assert.equal(await page.locator("#lists-dialog[open]").count(), 1, "the release must leave the Favorites menu open");
  assert.equal(await page.locator("#play-dialog[open],#detail-dialog[open]").count(), 0);
  assert.equal(await page.evaluate(() => localStorage.getItem("flux.web.collections")), before);
  await page.keyboard.press("Escape");
  await page.waitForFunction(() => !history.state?.fluxCollection);
  await input.send("Input.dispatchTouchEvent", {type:"touchStart",touchPoints:[point]});
  await input.send("Input.dispatchTouchEvent", {type:"touchEnd",touchPoints:[]});
  await page.locator("#detail-dialog[open]").waitFor();
  assert.deepEqual(errors,[]);
  console.log("Grille 30 037 titres locaux : limites 84/100 dans les deux sens, 2 axes, 3 catalogues, IDs, recherche, resize, DOM borné, OK remappé court/long et directions remappées maintenues vérifiés.");
  await context.close();
} finally { await browser.close(); await server.close(); }
