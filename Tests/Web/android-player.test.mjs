import test from "node:test";
import assert from "node:assert/strict";
import { createPlayer, deviceFailure } from "../../web/player.mjs";

test("le refus du lecteur de l’appareil dit la vérité : aucune demande n’est possible pour une liste importée (audit 0.9.61, constat 10)", () => {
  assert.equal(deviceFailure({ refused: true }), "Le lecteur de l’appareil ne lit pas les adresses du réseau local d’une liste importée.");
  assert.equal(deviceFailure({ state: "silent" }), "Le serveur vidéo ne fournit aucune image.");
  assert.equal(deviceFailure({ state: "stalled" }), "Le serveur vidéo ne fournit plus d’image.");
  assert.equal(deviceFailure({}), "Le lecteur de l’appareil ne peut pas lire ce flux.");
});

test("le lecteur Android utilise le transport du média choisi et le libère au changement de chaîne", (t) => {
  const commands = [];
  let allowed = true;
  const app = new URL("https://appassets.androidplatform.net/index.html");
  t.after(() => { delete globalThis.location; delete globalThis.window; });
  globalThis.location = app;
  globalThis.window = { prompt(name, payload) {
    assert.equal(name, "flux-android-media-v1");
    const command = JSON.parse(payload);
    commands.push(command);
    if (command.action === "close") return '{"ok":true}';
    return JSON.stringify(allowed ? {ok:true, url:"https://test.flux-media.invalid/video.mp4", session:"fixture"} : {ok:false});
  }};
  const video = Object.assign(new EventTarget(), {
    dataset:{kind:"movie"}, pause(){}, load(){}, removeAttribute(key){delete this[key];},
  });
  const player = createPlayer(video, () => {});
  const external = "https://provider.example/movie.mp4";
  player.play(external, false);
  assert.equal(video.src, "https://test.flux-media.invalid/video.mp4");
  assert.deepEqual(commands[0], {action:"open", url:external, interactive:true});
  player.play(app.origin + "/assets/film.mp4", false);
  assert.equal(video.src, app.origin + "/assets/film.mp4");
  assert.deepEqual(commands[1], {action:"close", session:"fixture"});
  allowed = false;
  player.play(external, false, [], 0, false);
  assert.deepEqual(commands[2], {action:"open", url:external, interactive:false});
  assert.equal(video.dataset.failed, "true");
  assert.equal(video.src, undefined);
  player.stop();
  assert.equal(commands.length, 3);
});

test("le différé respecte la fenêtre continue, la durée choisie et la nouvelle chaîne", t => {
  let uptime = 2000, start = 100, end = 120, minutes = 15;
  t.mock.method(performance, "now", () => uptime);
  globalThis.location = new URL("https://player.example/");
  t.after(() => { delete globalThis.location; });
  const video = Object.assign(new EventTarget(), {
    dataset: { kind: "live" }, currentTime: 105, readyState: 3,
    seekable: { length: 1, start: () => start, end: () => end },
    pause() {}, load() {}, canPlayType: () => "probably",
    removeAttribute(key) { delete this[key]; },
  });
  const player = createPlayer(video, () => {}, () => 10, () => minutes);
  const channel = "https://player.example/channel.m3u8";
  player.play(channel, false);
  assert.equal(player.liveRange(), null);
  for (let i = 0; i < 10; i++) {
    uptime += 3000;
    start += 3; end += 3; video.currentTime += 3;
    assert.equal(player.liveRange(), null, "une courte playlist glissante ne doit pas afficher le curseur");
  }
  for (minutes of [15, 0, null, undefined, "0", 30]) {
    start = 100; end = 100_000; video.currentTime = 108;
    player.play(channel, false);
    assert.equal(player.liveRange(), null, "le tampon repart de zéro à chaque ouverture");
    uptime += 12_000_000;
    video.currentTime += 12_000;
    const edge = video.currentTime;
    assert.deepEqual(player.liveRange(), [minutes === 0 ? 108 : edge - 900, edge]);
    video.currentTime -= 45;
    assert.equal(player.liveRange()[1], edge, "un recul ne déplace pas la borne du direct");
    start = video.currentTime - 6;
    assert.deepEqual(player.liveRange(), [start, edge], "une éviction du navigateur prime sur le réglage");
  }
  player.stop();
  assert.equal(player.liveRange(), null);
});

test("Chromium essaie le cache MediaSource du direct puis le lecteur natif si le codec est refusé", async t => {
  const events = [];
  class HlsFixture {
    static isSupported() { return true; }
    static Events = { ERROR: "error", MANIFEST_PARSED: "ready" };
    static ErrorTypes = { NETWORK_ERROR: "network" };
    static DefaultConfig = { loader: class {} };
    on(name, callback) { if (name === "error") this.error = callback; }
    loadSource() { events.push("mse"); }
    attachMedia() { this.error("error", { fatal: true, type: "media" }); }
    destroy() { events.push("released"); }
  }
  t.mock.getter(globalThis, "navigator", () => ({userAgent:"Chrome/131.0"}));
  globalThis.location = new URL("https://player.example/");
  globalThis.MediaSource = { isTypeSupported: () => true };
  globalThis.window = { Hls: HlsFixture };
  globalThis.document = { createElement: () => ({}), head: { append: script => script.onload() } };
  t.after(() => {
    for (const key of ["window", "document", "location", "MediaSource"]) delete globalThis[key];
  });
  const video = Object.assign(new EventTarget(), {
    dataset: { kind: "live" }, pause() {}, load() {}, canPlayType: () => "probably",
    removeAttribute(key) { delete this[key]; },
  });
  const url = "https://player.example/hevc.m3u8";
  const player = createPlayer(video, () => {});
  player.play(url, false);
  await new Promise(resolve => setImmediate(resolve));
  assert.deepEqual(events, ["mse", "released"]);
  assert.equal(video.src, url);
  assert.notEqual(video.dataset.failed, "true");
  player.stop();
});
