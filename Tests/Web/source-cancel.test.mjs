import test from "node:test";
import assert from "node:assert/strict";
import { loadXtream } from "../../web/catalogue.mjs";
import { openPlaylist } from "../../web/sources.mjs";

const login = { server: "https://fixture.invalid/", username: "essai", password: "essai" };
const config = { format: "url", address: "https://fixture.invalid/list.m3u" };

test("Annuler interrompt aussi l’attente avant le second essai des catégories", async t => {
  const job = new AbortController();
  let asked = 0;
  t.mock.method(globalThis, "fetch", async url => {
    const action = url.searchParams.get("action");
    if (!action) return Response.json({ user_info: { auth: 1 } });
    if (action === "get_live_categories") {
      asked++;
      setTimeout(() => job.abort(), 0);
      return new Response(null, { status: 500 });
    }
    return Response.json([]);
  });
  await assert.rejects(loadXtream(login, job.signal), { name: "AbortError" });
  assert.equal(asked, 1);
});

test("une lecture déjà annulée ne contacte personne et ne publie aucune étape", async t => {
  const job = new AbortController(), events = [];
  job.abort();
  const fetch = t.mock.method(globalThis, "fetch", async () => Response.json({}));
  await assert.rejects(openPlaylist(config, job.signal, undefined, e => events.push(e)), { name: "AbortError" });
  await assert.rejects(loadXtream(login, job.signal), { name: "AbortError" });
  await assert.rejects(loadXtream(login, job.signal, undefined, { items: [] }), { name: "AbortError" });
  assert.equal(fetch.mock.callCount(), 0);
  assert.deepEqual(events, []);
});

test("une réponse M3U tardive ne produit ni liste ni bilan après Annuler", async t => {
  const job = new AbortController(), events = [];
  t.mock.method(globalThis, "fetch", async () => {
    job.abort();
    return Object.defineProperty(new Response("#EXTM3U\nhttps://fixture.invalid/1.ts"), "url", { value: config.address });
  });
  await assert.rejects(openPlaylist(config, job.signal, undefined, e => events.push(e)), { name: "AbortError" });
  assert.deepEqual(events, [{ type: "list" }]);
});

test("une longue liste locale rend la main à Annuler avant de publier ses titres", async () => {
  const job = new AbortController();
  const text = Array.from({ length: 4000 }, (_, i) => "#EXTINF:-1,Titre " + i + "\nhttps://fixture.invalid/" + i).join("\n");
  const read = openPlaylist({ format: "file", text }, job.signal, undefined, e => {
    if (e.type === "list") setTimeout(() => job.abort(), 0);
  });
  await assert.rejects(read, { name: "AbortError" });
});

test("Annuler reste utilisable pendant la transformation des films Xtream", async t => {
  const job = new AbortController();
  t.mock.method(globalThis, "fetch", async url => {
    const action = url.searchParams.get("action");
    if (!action) return Response.json({ user_info: { auth: 1 } });
    if (action !== "get_vod_streams") return Response.json([]);
    setTimeout(() => job.abort(), 0);
    return Response.json(Array.from({ length: 4000 }, (_, i) => ({ name: "Film " + i, stream_id: i })));
  });
  await assert.rejects(loadXtream(login, job.signal), { name: "AbortError" });
});

test("une actualisation manuelle interrompt la lecture automatique déjà en cours", async t => {
  const { source } = await openPlaylist(config, undefined, undefined, undefined, { items: [{ id: "ancien" }] });
  let firstSignal, release;
  t.mock.method(globalThis, "fetch", async (url, { signal }) => {
    if (!firstSignal) {
      firstSignal = signal;
      await new Promise(resolve => { release = resolve; });
    }
    return new Response("#EXTM3U\nhttps://fixture.invalid/live.ts");
  });
  const slow = source.refresh(new AbortController().signal);
  const recent = await source.refresh(new AbortController().signal);
  release();
  await assert.rejects(slow, { name: "AbortError" });
  assert.equal(firstSignal.aborted, true);
  assert.equal(recent.items.length, 1);
});

test("les sondes HTTPS arrêtent les réponses inutiles dès que le serveur a répondu", async t => {
  const { reachesHTTPS, probeXtreamHTTPS } = await import("../../web/sources.mjs");
  const signals = [];
  t.mock.method(globalThis, "fetch", async (_, options) => {
    signals.push(options.signal);
    return new Response("suite inutile", { status: 401, headers: { "Content-Type": "application/json" } });
  });
  const caller = new AbortController();
  assert.ok(await reachesHTTPS(new URL(login.server), caller.signal));
  assert.ok(signals[0].aborted);
  assert.equal((await probeXtreamHTTPS(login.server, caller.signal)).href, login.server);
  assert.ok(signals[1].aborted);
  assert.equal(caller.signal.aborted, false);
});

test("Annuler à l’annonce du début de la liste empêche même la première requête M3U", async t => {
  const job = new AbortController();
  const read = t.mock.method(globalThis, "fetch", async () => new Response(""));
  await assert.rejects(openPlaylist(config, job.signal, undefined, () => job.abort()), { name: "AbortError" });
  assert.equal(read.mock.callCount(), 0);
});
