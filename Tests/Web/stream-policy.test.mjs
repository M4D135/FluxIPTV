import test from "node:test";
import assert from "node:assert/strict";
import { bestAudio, bufferSteps, cutMemory, hlsSettings, keptCuts, reconnectDelay, streamBuffer, windowsLiveLoadPolicy } from "../../web/stream-policy.mjs";

test("une chaîne est redemandée tant qu’on reste dessus, de plus en plus espacé, 30 s au plus", () => {
  assert.deepEqual([0, 1, 2, 3, 4, 5, 6, 7, 40].map(n => reconnectDelay(n, true)), [0, 1500, 3000, 6000, 12000, 20000, 30000, 30000, 30000]);
  assert.equal(reconnectDelay(-1, true), 0);
  assert.equal(reconnectDelay(1.5, true), 0);
});

test("un film reprend où il en était, puis renonce après six essais et le dit", () => {
  assert.deepEqual([0, 1, 2, 3, 4, 5].map(n => reconnectDelay(n, false)), [0, 1500, 3000, 6000, 12000, 20000]);
  assert.equal(reconnectDelay(6, false), null);
  assert.equal(reconnectDelay(30, false), null);
});

test("le tampon grandit après des coupures répétées et revient quand le flux tient", () => {
  const now = 100 * cutMemory;
  assert.equal(streamBuffer([], now, true), bufferSteps.live[0]);
  assert.equal(streamBuffer([now - 1000], now, true), 1500, "une coupure seule ne change rien");
  assert.equal(streamBuffer([now - 60000, now - 1000], now, true), 3000);
  assert.equal(streamBuffer([1, 2, 3, 4].map(n => now - n * 60000), now, true), 5000);
  assert.equal(streamBuffer(Array.from({ length: 12 }, (_, n) => now - n * 1000), now, true), 8000, "plafond");
  assert.equal(streamBuffer([now - cutMemory - 1, now - cutMemory - 2], now, true), 1500, "dix minutes sans coupure : retour");
  assert.equal(streamBuffer([now - 1000, now - 2000], now, false), 5000);
  assert.equal(streamBuffer(null, now, false), 3000);
  assert.deepEqual(keptCuts([now - cutMemory - 5, ...Array.from({ length: 10 }, (_, n) => now - n)], now).length, 8);
});

test("hls.js : patient avec les fragments, la variante à la taille de l’écran, un direct un peu plus loin quand il flanche", () => {
  const live = hlsSettings(true, 1500), shaky = hlsSettings(true, 8000), film = hlsSettings(false, 3000);
  for (const settings of [live, shaky, film]) {
    assert.equal(settings.capLevelToPlayerSize, true);
    assert.equal(settings.fragLoadingMaxRetry, 6);
    assert.ok(settings.manifestLoadingMaxRetry >= 3);
  }
  assert.equal(live.liveSyncDurationCount, 3);
  assert.equal(shaky.liveSyncDurationCount, 4);
  assert.ok(shaky.maxBufferLength > live.maxBufferLength);
  assert.equal(film.liveSyncDurationCount, undefined);
  assert.ok(film.maxBufferLength >= 30);
});

test("direct Windows : une 521 arrête les essais HLS, les autres décisions restent celles du lecteur", () => {
  const policy = { errorRetry:{maxNumRetry:3}, timeoutRetry:{maxNumRetry:2} };
  const enabled = windowsLiveLoadPolicy(policy, { reconnectLive:true, retries:3 });
  const retry = enabled.errorRetry.shouldRetry;
  assert.equal(retry({}, 0, false, {code:521}, true), false);
  assert.equal(retry({}, 0, false, {code:503}, true), true);
  assert.equal(retry({}, 3, false, {code:503}, false), false);
  assert.equal(enabled.timeoutRetry, policy.timeoutRetry);
  assert.equal(policy.errorRetry.shouldRetry, undefined);
  const custom = windowsLiveLoadPolicy({ errorRetry:{shouldRetry:() => true} }, null);
  assert.equal(custom.errorRetry.shouldRetry({}, 0, false, {code:521}, true), false);
  assert.equal(custom.errorRetry.shouldRetry({}, 0, false, {code:503}, false), true);
});

test("direct Windows : la reconnexion désactivée coupe aussi les relances internes HLS", () => {
  const policy = { errorRetry:{maxNumRetry:3}, timeoutRetry:{maxNumRetry:2}, maxLoadTimeMs:5000 };
  for (const settings of [{reconnectLive:false, retries:3}, {reconnectLive:true, retries:0}]) {
    assert.deepEqual(windowsLiveLoadPolicy(policy, settings), {errorRetry:null, timeoutRetry:null, maxLoadTimeMs:5000});
  }
  assert.equal(policy.errorRetry.maxNumRetry, 3);
  assert.equal(policy.timeoutRetry.maxNumRetry, 2);
});

test("la piste audio : la langue voulue, puis le plus de canaux, puis le format le plus riche, Atmos devant", () => {
  const tracks = [
    { language: "fr", channels: 2, codec: "mp4a.40.2", name: "Français" },
    { language: "en", channels: 6, codec: "ec-3", name: "English 5.1" },
    { language: "fr", channels: 6, codec: "ac-3", name: "Français 5.1" },
    { language: "fr", channels: 6, codec: "ec-3", name: "Français 5.1 Atmos" },
    { language: "de", channels: 8, codec: "truehd" },
  ];
  assert.equal(bestAudio(tracks, ["fr"]), 3);
  assert.equal(bestAudio(tracks, ["en", "fr"]), 1);
  assert.equal(bestAudio(tracks, ["it"]), 3, "aucune langue voulue : celle de la première piste");
  assert.equal(bestAudio([{ name: "Piste 1" }, { name: "Piste 2 - 5.1" }], []), 1, "les canaux lus dans le nom");
  assert.equal(bestAudio([{ language: "fr" }, { language: "fr" }], ["fr"]), 0, "à égalité, l’ordre du flux");
  assert.equal(bestAudio([], ["fr"]), -1);
  assert.equal(bestAudio(null), -1);
});
