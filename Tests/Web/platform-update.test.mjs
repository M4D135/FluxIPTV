import assert from "node:assert/strict";
import test from "node:test";
import { androidUpdater, offeredLately, shouldOfferRelease, updateFailureText, updateStatusText } from "../../web/platform-update.mjs";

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

test("says why Android or the site refused the update", () => {
  // « maj sur android probleme » (David, 9/12): « Application non installée », and no reason on the screen.
  const failed = more => ({ok: true, state: "failed", ...more});
  const megabyte = 1024 * 1024;
  // A device that is nearly full is told what it has and what the update needs.
  const full = updateStatusText(failed({reason: "storage", detail: "", free: 120 * megabyte, needed: 186 * megabyte}));
  assert.match(full, /^Il n’y a pas assez de place sur l’appareil pour installer la mise à jour\. Libérez de l’espace/);
  assert.match(full, /Place libre : 120\s?Mo\. Place nécessaire : environ 186\s?Mo\.$/);
  // Android's own refusal names no need: no figure is made up, and what it said is repeated.
  const android = updateStatusText(failed({reason: "storage", detail: "INSTALL_FAILED_INSUFFICIENT_STORAGE", free: 400 * megabyte}));
  assert.match(android, /^Il n’y a pas assez de place/);
  assert.doesNotMatch(android, /Place libre/);
  assert.match(android, /Détail : INSTALL_FAILED_INSUFFICIENT_STORAGE$/);
  assert.doesNotMatch(updateStatusText(failed({reason: "storage", free: 500 * megabyte, needed: 186 * megabyte})), /Place libre/);
  // Another signature: the same key will never do, the application says what will.
  const conflict = updateStatusText(failed({reason: "conflict", detail: "INSTALL_FAILED_UPDATE_INCOMPATIBLE: signatures do not match"}));
  assert.match(conflict, /^Android refuse de remplacer la version installée .* flux\.estrasse\.fr\/tv/);
  assert.match(conflict, /Détail : INSTALL_FAILED_UPDATE_INCOMPATIBLE: signatures do not match$/);
  // The site did not give the package.
  for (const reason of ["network", "proof"])
    assert.match(updateStatusText(failed({reason, detail: "HTTP 404"})), /^Le téléchargement de la mise à jour a échoué\. .* Détail : HTTP 404$/);
  // A reason that has no sentence of its own keeps the plain one, with what was said.
  for (const reason of ["incompatible", "blocked", "invalid", "package", "unknown"])
    assert.equal(updateStatusText(failed({reason, detail: "INSTALL_FAILED_NO_MATCHING_ABIS"})),
      "La mise à jour n’a pas pu être installée. Détail : INSTALL_FAILED_NO_MATCHING_ABIS");
  assert.equal(updateStatusText(failed({reason: "unknown", detail: ""})), "La mise à jour n’a pas pu être installée.");
  // Given up by the owner or by Android (audit of 0.9.61, finding 1): a sentence of its own,
  // which is the advice to press the key again; a plain sentence for the rest.
  assert.match(updateStatusText(failed({reason: "aborted", detail: "INSTALL_FAILED_ABORTED"})),
    /^L’installation a été abandonnée\. Pressez de nouveau « Mettre à jour » pour la relancer\. Détail : INSTALL_FAILED_ABORTED$/);
  for (const reason of ["", "else", 7, undefined])
    assert.equal(updateStatusText(failed({reason, detail: "x"})), "La mise à jour n’a pas pu être installée.");
  // After a question of Android, a named reason still comes first; giving up says its own sentence.
  assert.match(updateStatusText(failed({reason: "storage"}), true), /^Il n’y a pas assez de place/);
  assert.match(updateStatusText(failed({reason: "conflict"}), true), /^Android refuse de remplacer/);
  assert.match(updateStatusText(failed({reason: "aborted", detail: "INSTALL_FAILED_ABORTED"}), true), /^L’installation a été abandonnée\./);
  for (const reason of ["unknown", "blocked"])
    assert.match(updateStatusText(failed({reason, detail: "INSTALL_FAILED_ABORTED"}), true), /^La mise à jour n’est pas installée\. Si Android vient/);
  // The detail is one short line, whatever was handed over.
  const long = updateStatusText(failed({reason: "unknown", detail: "  a\n\tb   " + "c".repeat(400)}));
  assert.match(long, /Détail : a b c+$/);
  assert.ok(long.length < 220);
  assert.equal(updateStatusText(failed({reason: "unknown", detail: {toString() { return "x"; }}})), "La mise à jour n’a pas pu être installée.");
  // Nothing to say of an update that goes on, or of no answer at all.
  for (const status of [null, {}, {ok: true, state: "downloading", reason: "storage"}, {ok: false, state: "failed", reason: "storage"}])
    assert.equal(updateFailureText(status), "");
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
