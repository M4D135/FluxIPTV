import assert from "node:assert/strict";
import test from "node:test";
import { androidUpdater, shouldOfferRelease, updateStatusText } from "../../web/platform-update.mjs";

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
  assert.match(updateStatusText({ok: true, state: "installing"}), /^Installation de la mise à jour… FLUX se ferme/);
  assert.equal(updateStatusText({ok: true, state: "confirming"}), "Confirmez l’installation à l’écran.");
  assert.equal(updateStatusText({ok: true, state: "idle"}), "");
  for (const failed of [null, {}, {ok: false, state: "downloading"}, {ok: true, state: "failed"}, {ok: true, state: "else"}])
    assert.equal(updateStatusText(failed), "La mise à jour n’a pas pu être installée.");
});
