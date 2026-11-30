import { _electron as electron } from "playwright-core";
import assert from "node:assert/strict";
import { mkdtemp, rm } from "node:fs/promises";
import path from "node:path";
import os from "node:os";
const profile = await mkdtemp(path.join(os.tmpdir(), "flux-test-"));
const app = await electron.launch({
  executablePath: path.resolve(process.argv[2]),
  args: ["--user-data-dir=" + profile, "--autoplay-policy=no-user-gesture-required"]
});
try {
  const page = await app.firstWindow();
  await page.locator(".welcome-load").waitFor();
  assert.equal(await page.evaluate(() => typeof window.require), "undefined");
  await page.evaluate(() => location.hash = "demo");
  await page.locator(".room-home #dock [data-room=films]").click();
  await page.locator(".media-grid .media-item").first().click();
  await page.locator(".preview-actions button").first().click();
  await page.waitForFunction(() => document.querySelector(".film-preview video")?.currentTime > 0.2);
  console.log(process.platform, process.arch, "fiche film, images décodées et lecture confirmées");
} finally {
  try { await app.close(); } finally { await rm(profile, {recursive:true, force:true, maxRetries:5}); }
}
