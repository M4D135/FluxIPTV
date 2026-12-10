import test from "node:test";
import assert from "node:assert/strict";
import { createPlayer } from "../../web/player.mjs";

/** Une playlist servie par un fournisseur qui en nomme un autre : le relais ne la suit pas
    (HttpSource répond 421), et la page le dit au lieu d'un statut nu ou d'un navigateur blâmé
    (audit 0.9.61, constat 3). Un film, la file n'a que le lecteur HLS : le message final est
    celui de la page. Le code fired est lu au moment de l'erreur, pas au montage : le cache des
    bibliothèques de player.mjs est par processus, et le fixture d'un premier test sert au second
    (fichier à part aussi : le fixture HLS d'android-player.test.mjs passe là le premier). */
const fired = { code: 0 };
class HlsFixture {
  static isSupported() { return true; }
  static Events = { ERROR: "error", MANIFEST_PARSED: "ready" };
  static ErrorTypes = { NETWORK_ERROR: "network" };
  static DefaultConfig = { loader: class {} };
  on(name, callback) { if (name === "error") this.error = callback; }
  loadSource() {}
  attachMedia() { this.error("error", { fatal: true, type: "network", response: { code: fired.code } }); }
  destroy() {}
}

function playlistOfProviderFixture(t, code) {
  const messages = [];
  fired.code = code;
  t.mock.getter(globalThis, "navigator", () => ({ userAgent: "Chrome/131.0" }));
  globalThis.location = new URL("https://player.example/");
  globalThis.MediaSource = { isTypeSupported: () => true };
  globalThis.window = { Hls: HlsFixture };
  globalThis.document = { createElement: () => ({}), head: { append: script => script.onload() } };
  t.after(() => {
    for (const key of ["window", "document", "location", "MediaSource"]) delete globalThis[key];
  });
  const video = Object.assign(new EventTarget(), {
    dataset: {}, pause() {}, load() {}, canPlayType: () => "",
    removeAttribute(key) { delete this[key]; },
  });
  const player = createPlayer(video, m => messages.push(m));
  player.play("https://player.example/movie.m3u8", false);
  return messages;
}

test("une playlist qui nomme un autre fournisseur est dite, pas noyée dans un statut (audit 0.9.61, constat 3)", async t => {
  const messages = playlistOfProviderFixture(t, 421);
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(messages.length, 2);
  const said = messages[messages.length - 1];
  assert.ok(said.startsWith("Lecture impossible."), said);
  assert.ok(said.includes("La playlist mentionne un autre fournisseur ; la page ne suit que celui qui la sert."), said);
  assert.ok(!said.includes("HTTP 421"), said);
  assert.ok(!said.includes("inaccessible depuis ce navigateur"), said);
});

test("un HTTP 502 ordinaire reste un HTTP 502 : le message dédié ne s'y applique pas (constat 3)", async t => {
  const messages = playlistOfProviderFixture(t, 502);
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(messages.length, 2);
  const said = messages[messages.length - 1];
  assert.ok(said.includes("HLS — HTTP 502"), said);
  assert.ok(!said.includes("mentionne un autre fournisseur"), said);
});
