import assert from "node:assert/strict";
import test from "node:test";
import { androidUpdater, offeredLately, shouldOfferRelease, updateStatusText } from "../../web/platform-update.mjs";

test("compares release numbers numerically, including rebuilds", () => {
  const installed = {version: "0.9.30", build: 72};
  for (const latest of [{version:"0.10.0", build:1}, {version:"1", build:0}, {version:"0.9.30", build:73}])
    assert.ok(shouldOfferRelease(installed, latest));
  for (const latest of [installed, {version:"0.9.30", build:71}, {version:"0.9.3", build:999}])
    assert.equal(shouldOfferRelease(installed, latest), false);
});

test("offers each release once, even on an application restart", () => {
  const installed = {version:"1", build:8};
  assert.equal(shouldOfferRelease(installed, {version:"1.0", build:9}, "1.0.0.9"), false);
  assert.ok(shouldOfferRelease(installed, {version:"1.0", build:10}, "1.0.0.9"));
});

test("ignores invalid manifests and invalid installed metadata", () => {
  const installed = {version:"0.9.30", build:72};
  for (const invalid of [null, {}, {version:"2.bad", build:1}, {version:"1..0", build:1},
    {version:"2", build:"1"}, {version:"2", build:-1}, {version:"2", build:1.5}, {version:"1234567890", build:2}]) {
    assert.equal(shouldOfferRelease(installed, invalid), false);
    assert.equal(shouldOfferRelease(invalid, installed), false);
  }
});

test("asks the Android application to update itself only where it listens", () => {
  const asked = [];
  const listening = androidUpdater((name, value) => {
    asked.push([name, JSON.parse(value)]);
    return JSON.stringify(JSON.parse(value).action === "status" ? {ok: true, state: "idle", received: 0, size: 0} : {ok: true});
  });
  assert.equal(typeof listening, "function");
  assert.deepEqual(listening({action: "start", version: "0.9.42", build: 84}), {ok: true});
  assert.deepEqual(asked, [["flux-android-update-v1", {action: "status"}],
    ["flux-android-update-v1", {action: "start", version: "0.9.42", build: 84}]]);
  // An edition for a store, an older application, a browser: the page keeps its link.
  for (const answer of ['{"ok":false}', "", null, "not json", "[]", '"ok"'])
    assert.equal(androidUpdater(() => answer), null);
  assert.equal(androidUpdater(() => { throw new Error("no prompt"); }), null);
});

test("says where the update of the Android application stands", () => {
  const downloading = "Téléchargement de la mise à jour…";
  assert.equal(updateStatusText({ok: true, state: "downloading", received: 0, size: 0}), downloading);
  assert.equal(updateStatusText({ok: true, state: "downloading"}), downloading);
  assert.match(updateStatusText({ok: true, state: "downloading", received: 21, size: 50}), /^Téléchargement de la mise à jour… 42\s?%$/);
  assert.match(updateStatusText({ok: true, state: "downloading", received: 80, size: 50}), /100\s?%$/);
  assert.match(updateStatusText({ok: true, state: "installing"}), /^Installation de la mise à jour… Dock IPTV se ferme/);
  assert.equal(updateStatusText({ok: true, state: "confirming"}), "Confirmez l’installation à l’écran.");
  assert.equal(updateStatusText({ok: true, state: "idle"}), "");
  for (const failed of [null, {}, {ok: false, state: "downloading"}, {ok: true, state: "failed"}, {ok: true, state: "else"}])
    assert.equal(updateStatusText(failed), "La mise à jour n’a pas pu être installée.");
});

test("after a question of Android, says to press the key again", () => {
  // The first time, Android asks whether the application may install applications: answering ends that
  // installation, and the page said it "could not be installed" to someone who had just allowed it.
  for (const failed of [null, {ok: true, state: "failed"}, {ok: false}])
    assert.match(updateStatusText(failed, true), /^La mise à jour n’est pas installée\. Si Android vient de vous demander .* pressez de nouveau « Mettre à jour »\.$/);
  // While it goes on, the page says where it stands, question or not.
  assert.equal(updateStatusText({ok: true, state: "confirming"}, true), "Confirmez l’installation à l’écran.");
  assert.match(updateStatusText({ok: true, state: "installing"}, true), /^Installation de la mise à jour…/);
  assert.equal(updateStatusText({ok: true, state: "idle"}, true), "");
});

test("a release put off is offered again half a day later", () => {
  // "Plus tard" is not never, and a television leaves its applications open (David's box, 2/12).
  const at = Date.UTC(2026, 11, 2, 20, 0), hour = 60 * 60 * 1000;
  assert.equal(offeredLately("0.9.44.86", "0.9.44.86", at, at + 1), true);
  assert.equal(offeredLately("0.9.44.86", "0.9.44.86", at, at + 11 * hour), true);
  assert.equal(offeredLately("0.9.44.86", "0.9.44.86", at, at + 12 * hour), false);
  // Another release, an offer of before this rule, a clock set back: offered now.
  assert.equal(offeredLately("0.9.45.87", "0.9.44.86", at, at + 1), false);
  for (const unknown of [NaN, undefined, null, "", at + hour])
    assert.equal(offeredLately("0.9.44.86", "0.9.44.86", Number(unknown === null || unknown === "" ? NaN : unknown), at), false, String(unknown));
});
