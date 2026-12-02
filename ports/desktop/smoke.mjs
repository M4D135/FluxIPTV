import { _electron as electron } from "playwright-core";
import assert from "node:assert/strict";
import { mkdtemp, rm } from "node:fs/promises";
import path from "node:path";
import os from "node:os";
const profile = await mkdtemp(path.join(os.tmpdir(), "flux-test-"));
const app = await electron.launch({
  chromiumSandbox: process.platform === "linux",
  executablePath: path.resolve(process.argv[2]),
  args: ["--user-data-dir=" + profile, "--autoplay-policy=no-user-gesture-required"]
});
try {
  const page = await app.firstWindow();
  await page.locator(".welcome-load").waitFor();
  await page.evaluate(() => localStorage.setItem("flux.web.preferences", JSON.stringify({interfaceLanguage:"fr"})));
  await page.reload();
  await page.locator(".welcome-load").waitFor();
  assert.equal(await page.evaluate(() => typeof window.require), "undefined");
  assert(await page.locator("#dock").evaluate(dock => getComputedStyle(dock).backdropFilter !== "none"));
  assert.equal(await page.locator("#wall").evaluate(wall => getComputedStyle(wall).filter), "none");
  assert.equal(await page.locator("body").getAttribute("data-focus-look"), "halo");
  const settingsLink = page.getByRole("link", {name:"Réglages", exact:true});
  assert.equal(await page.getByRole("button", {name:"Réglages", exact:true}).count(), 0);
  assert.equal(await settingsLink.count(), 1);
  await page.locator("#dock [data-room=direct]").focus();
  await page.keyboard.press("End");
  assert(await settingsLink.evaluate(link => document.activeElement === link));
  await page.keyboard.press("Enter");
  await page.getByRole("button", {name:"Dock", exact:true}).click();
  const toggle = page.getByRole("switch", {name:"Afficher le dock sur les écrans"});
  assert.equal(await toggle.isChecked(), false);
  await toggle.check();
  assert(await page.locator("#dock").isVisible());
  await page.locator(".dock-positions [data-position=top]").click();
  await page.getByRole("button", {name:"Dock par défaut"}).click();
  assert.equal(await page.locator("#dock").isVisible(), false);
  await toggle.check();
  await page.evaluate(() => location.hash = "demo");
  await settingsLink.waitFor();
  assert.equal(await settingsLink.count(), 1);
  assert.equal(await page.getByRole("button", {name:"Réglages", exact:true}).count(), 0);
  await page.locator(".room-home #dock [data-room=films]").click();
  const tiles = page.locator(".media-grid .media-item");
  await page.waitForFunction(() => document.activeElement === document.querySelector(".media-grid .media-item"));
  await page.keyboard.press("ArrowRight");
  await page.keyboard.down("ArrowDown");
  await page.waitForFunction(() => document.activeElement.closest("#dock") !== null);
  await page.keyboard.up("ArrowDown");
  await page.keyboard.press("ArrowUp");
  assert(await tiles.nth(1).evaluate(n => n === document.activeElement));
  await page.keyboard.down("Enter");
  await page.locator("#lists-dialog[open]").waitFor();
  await page.keyboard.up("Enter");
  assert.equal(await page.locator("#detail-dialog[open],#play-dialog[open]").count(), 0);
  await page.keyboard.press("Escape");
  await page.locator("#lists-dialog").waitFor({state:"hidden"});
  assert(await tiles.nth(1).evaluate(n => n === document.activeElement));
  await tiles.first().click();
  const star = page.locator("#detail-dialog .favorite-control");
  const assignment = page.locator("#lists-dialog");
  const favorite = assignment.getByRole("button", {name:"Favoris", exact:true});
  await star.click();
  await favorite.press("Enter");
  assert.equal(await favorite.getAttribute("aria-pressed"), "true");
  assert.equal(await page.evaluate(() => JSON.parse(localStorage.getItem("flux.web.collections")).Favoris.length), 1);
  await page.keyboard.press("Escape");
  await assignment.waitFor({state:"hidden"});
  await star.click();
  assert.equal(await favorite.getAttribute("aria-pressed"), "true");
  await favorite.click();
  const panel = await assignment.boundingBox();
  await page.mouse.click(panel.x / 2, panel.y + panel.height / 2);
  await assignment.waitFor({state:"hidden"});
  assert.equal(await page.evaluate(() => JSON.parse(localStorage.getItem("flux.web.collections")).Favoris.length), 0);
  await page.locator(".preview-actions button").first().click();
  await page.waitForFunction(() => document.querySelector(".film-preview video")?.currentTime > 0.2);
  await page.getByRole("button", {name:"Retour au catalogue"}).click();
  await page.locator(".screen-navigation").getByRole("button", {name:"Accueil", exact:true}).click();
  await page.locator("#dock [data-room=direct]").click();
  await page.locator(".media-grid .media-item").first().click();
  await page.waitForFunction(() => {
    const video = document.querySelector("#player");
    return video?.currentTime > 0.25 && video.videoWidth > 0;
  });
  // Import through the same file picker as a real playlist and navigate past the former page limit.
  await page.locator("#play-dialog [data-dismiss]").click();
  await settingsLink.click();
  await page.locator(".settings .sidebar").getByRole("button", {name:"Sources", exact:true}).click();
  await page.locator(".add-source").click();
  await page.locator('[data-format="file"]').click();
  const movies = Array.from({length: 603}, (_, n) =>
    "#EXTINF:-1,Film " + n + "\nhttps://media.example/movie/" + n + ".mp4"
  );
  await page.locator("#playlist").setInputFiles({name:"catalogue.m3u", mimeType:"audio/x-mpegurl",
    buffer:Buffer.from("#EXTM3U\n" + movies.join("\n"))});
  await page.locator("#connect").click();
  await page.locator(".room-home #dock [data-room=films]").click();
  const flow = page.locator(".catalog-flow");
  for (const axis of ["vertical", "horizontal"]) {
    if (axis === "horizontal") await flow.click();
    await tiles.first().focus();
    await page.keyboard.press("Home");
    const arrow = axis === "vertical" ? "ArrowDown" : "ArrowRight";
    const index = () => page.evaluate(() => Number(document.activeElement.dataset.mediaIndex));
    await page.keyboard.press(arrow);
    const stride = await index();
    assert(stride > 0);
    for (let at = stride; at < 105; at += stride) {
      await page.keyboard.press(arrow);
      assert.equal(await index(), at + stride);
    }
    const selected = await index();
    await page.keyboard.press("Enter");
    await page.locator("#detail-dialog[open]").waitFor();
    await page.keyboard.press("Escape");
    await page.waitForFunction(n => Number(document.activeElement.dataset.mediaIndex) === n, selected);
    await page.keyboard.press("End");
    assert.equal(await index(), 602);
    assert(await tiles.count() < 125);
  }
  console.log(process.platform, process.arch, "dock, verre, extrait et direct HLS vérifiés");
} finally {
  try { await app.close(); } finally { await rm(profile, {recursive:true, force:true, maxRetries:5}); }
}
