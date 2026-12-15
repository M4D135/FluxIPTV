import assert from "node:assert/strict";
import test from "node:test";
import { loadXtream } from "../../web/catalogue.mjs";

// "guide des programme aussi on active ou pas car ça fait charger longtemps la playlist"
// (David, 2/12): the guide of a channel is asked of its provider when the channel is watched,
// never with the list.
const base64 = text => Buffer.from(text, "utf8").toString("base64");

test("the programmes of a channel are asked when it is watched, and read as the provider writes them", async t => {
  const asked = [];
  // The unzoned film starts after the news in every test runner's local zone.
  const localTime = instant => {
    const date = new Date(instant);
    return new Date(instant - date.getTimezoneOffset() * 60000).toISOString().slice(0, 19).replace("T", " ");
  };
  const filmStart = Date.UTC(2026, 11, 2, 23, 5), filmEnd = Date.UTC(2026, 11, 3, 0, 50);
  t.mock.method(globalThis, "fetch", async url => {
    const address = new URL(url);
    asked.push([address.searchParams.get("action"), address.searchParams.get("stream_id"), address.searchParams.get("limit")]);
    return Response.json({ epg_listings: [
      // Out of order, with a title in clear, a row without a title and one that ends before it starts.
      { title: base64("Météo"), description: base64("Le temps de demain."), start_timestamp: "1796252400", stop_timestamp: "1796252700" },
      { title: base64("Journal de 20 h — l’édition"), description: "", start_timestamp: 1796250000, stop_timestamp: 1796252400 },
      { title: "Film du soir", start: localTime(filmStart), end: localTime(filmEnd) },
      { title: "", start_timestamp: "1796252700", stop_timestamp: "1796253000" },
      { title: base64("À l’envers"), start_timestamp: "1796253000", stop_timestamp: "1796252700" },
    ] });
  });
  const kept = { items: [{ id: "live-12", kind: "live", title: "Une", streamId: "12", url: "https://provider.invalid/live/u/p/12.m3u8", alternatives: [] },
    { id: "movie-7", kind: "movie", title: "Film", streamId: "7", url: "https://provider.invalid/movie/u/p/7.mp4", alternatives: [] }], account: {} };
  const list = await loadXtream({ server: "https://provider.invalid", username: "u", password: "p" }, new AbortController().signal, undefined, kept);
  assert.deepEqual(asked, [], "nothing of the guide is asked with the list");
  const programmes = await list.programmes("live-12");
  assert.deepEqual(asked, [["get_short_epg", "12", "6"]]);
  assert.deepEqual(programmes.map(programme => programme.title), ["Journal de 20 h — l’édition", "Météo", "Film du soir"]);
  assert.deepEqual([programmes[0].start, programmes[0].end], [1796250000000, 1796252400000]);
  assert.equal(programmes[1].description, "Le temps de demain.");
  assert.equal(programmes[2].start, filmStart);
  assert.equal(programmes[2].end, filmEnd);
  // A film has no guide, and a channel the list does not know is not asked for.
  assert.deepEqual(await list.programmes("movie-7"), []);
  assert.deepEqual(await list.programmes("live-99"), []);
  assert.equal(asked.length, 1);
});

test("a provider without a guide says nothing, and one that fails is not taken for a guide", async t => {
  let answer = () => Response.json({ epg_listings: [] });
  t.mock.method(globalThis, "fetch", async () => answer());
  const kept = { items: [{ id: "live-1", kind: "live", title: "Une", streamId: "1", url: "https://provider.invalid/live/u/p/1.ts", alternatives: [] }], account: {} };
  const list = await loadXtream({ server: "https://provider.invalid", username: "u", password: "p" }, new AbortController().signal, undefined, kept);
  assert.deepEqual(await list.programmes("live-1"), []);
  answer = () => Response.json([]);
  assert.deepEqual(await list.programmes("live-1"), []);
  answer = () => new Response(null, { status: 404 });
  await assert.rejects(list.programmes("live-1"));
});

test("le guide sans horodatage suit le fuseau Xtream même après réouverture de la liste", async t => {
  const account = { server: "https://fixture.invalid/", username: "essai", password: "essai" };
  t.mock.method(globalThis, "fetch", async url => {
    const action = url.searchParams.get("action");
    if (!action) return Response.json({ user_info: { auth: 1 }, server_info: { timezone: "America/New_York" } });
    if (action === "get_live_streams") return Response.json([{ name: "Essai", stream_id: 1 }]);
    if (action === "get_short_epg") return Response.json({ epg_listings: [
      { title: "Hiver", start: "2026-01-03 00:01:00", end: "2026-01-03 00:30:00" },
      { title: "Été", start: "2026-07-03 20:30:00", end: "2026-07-03 21:00:00" },
      { title: "Avec décalage", start: "2026-07-04T10:00:00+02:00", end: "2026-07-04T10:30:00+02:00" },
      { title: "Heure inexistante", start: "2026-03-08 02:10:00", end: "2026-03-08 03:45:00" },
      { title: "Jour impossible", start: "2026-02-30 01:00:00", end: "2026-02-30 01:30:00" },
    ] });
    return Response.json([]);
  });
  const first = await loadXtream(account);
  for (const list of [first, await loadXtream(account, undefined, undefined, { account: first.account, items: first.items })]) {
    const programmes = await list.programmes("live-1");
    assert.deepEqual(programmes.map(p => new Date(p.start).toISOString()), [
      "2026-01-03T05:01:00.000Z", "2026-07-04T00:30:00.000Z", "2026-07-04T08:00:00.000Z",
    ]);
  }
});

test("les secondes et millisecondes Xtream donnent les mêmes dates, y compris pour le replay", async t => {
  const ms = Date.UTC(2026, 11, 1, 16);
  t.mock.method(globalThis, "fetch", async url => {
    const action = url.searchParams.get("action");
    if (!action) return Response.json({ user_info: { auth: 1, exp_date: String(ms) } });
    if (action === "get_live_streams") return Response.json([{ name: "Essai", stream_id: 1, added: ms },
      { name: "Autre", stream_id: 2, added: ms / 1000 }, { name: "Vide", stream_id: 3, added: 1e22 }]);
    if (action === "get_short_epg") return Response.json({ epg_listings: [
      { title: base64("En direct"), start_timestamp: String(ms), stop_timestamp: ms + 60000 },
      { title: base64("Sans horloge"), start_timestamp: 1e22, stop_timestamp: 1e23,
        start: "2026-12-01T17:00:00Z", end: "2026-12-01T18:00:00Z" },
    ] });
    return Response.json([]);
  });
  const list = await loadXtream({ server: "https://fixture.invalid/", username: "essai", password: "essai" });
  assert.equal(list.account.expires, ms);
  assert.deepEqual(list.items.map(i => i.added), [ms, ms, undefined]);
  const shows = await list.programmes("live-1");
  assert.deepEqual(shows.map(p => [p.start, p.end, p.archiveClock]), [
    [ms, ms + 60000, true], [ms + 3600000, ms + 7200000, false],
  ]);
});

test("les fractions de seconde du guide suivent aussi l’horloge du fournisseur", async t => {
  const account = { server: "https://fixture.invalid/", username: "test", password: "test" };
  const kept = { account: { timezone: "Asia/Kathmandu" }, items: [{ id: "live-1", kind: "live", streamId: "1" }] };
  t.mock.method(globalThis, "fetch", async () => Response.json({ epg_listings: [
    { title: "Fraction", start: "2026-03-01 06:15:00.500", end: "2026-03-01T07:15:00.00" },
    { title: "Décalage explicite", start: "2026-03-01 06:15:00.123+03:00", end: "2026-03-01T07:15:00.00+03:00" },
    { title: "Jour inexistant", start: "2026-02-30 06:15:00Z", end: "2026-02-30 07:15:00Z" },
  ] }));
  const list = await loadXtream(account, undefined, undefined, kept);
  assert.deepEqual((await list.programmes("live-1")).map(p => [p.start, p.end]), [
    [Date.UTC(2026, 2, 1, 0, 30, 0, 500), Date.UTC(2026, 2, 1, 1, 30)],
    [Date.UTC(2026, 2, 1, 3, 15, 0, 123), Date.UTC(2026, 2, 1, 4, 15)],
  ]);
});

test("quitter le guide arrête le traitement d’une longue réponse dès la première tranche", async t => {
  const account = { server: "https://fixture.invalid/", username: "test", password: "test" };
  const kept = { items: [{ id: "live-1", kind: "live", streamId: "1" }] };
  const job = new AbortController();
  const list = await loadXtream(account, undefined, undefined, kept);
  let reads = 0;
  const row = { get title() { reads++; return "Journal du jour"; }, start_timestamp: 1796250000, stop_timestamp: 1796252400 };
  const fetch = t.mock.method(globalThis, "fetch", async () => {
    setTimeout(() => job.abort(), 0);
    return { ok: true, json: async () => ({ epg_listings: Array(2000).fill(row) }) };
  });
  await assert.rejects(list.programmes("live-1", job.signal, true), { name: "AbortError" });
  assert.ok(reads > 0 && reads <= 256, String(reads));
  await assert.rejects(list.programmes("live-1", job.signal), { name: "AbortError" });
  assert.equal(fetch.mock.callCount(), 1);
});
