import assert from "node:assert/strict";
import test from "node:test";
import { loadXtream } from "../../web/catalogue.mjs";

// "guide des programme aussi on active ou pas car ça fait charger longtemps la playlist"
// (David, 2/12): the guide of a channel is asked of its provider when the channel is watched,
// never with the list.
const base64 = text => Buffer.from(text, "utf8").toString("base64");

test("the programmes of a channel are asked when it is watched, and read as the provider writes them", async t => {
  const asked = [];
  t.mock.method(globalThis, "fetch", async url => {
    const address = new URL(url);
    asked.push([address.searchParams.get("action"), address.searchParams.get("stream_id"), address.searchParams.get("limit")]);
    return Response.json({ epg_listings: [
      // Out of order, with a title in clear, a row without a title and one that ends before it starts.
      { title: base64("Météo"), description: base64("Le temps de demain."), start_timestamp: "1796252400", stop_timestamp: "1796252700" },
      { title: base64("Journal de 20 h — l’édition"), description: "", start_timestamp: 1796250000, stop_timestamp: 1796252400 },
      { title: "Film du soir", start: "2026-12-03 00:05:00", end: "2026-12-03 01:50:00" },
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
  assert.equal(programmes[2].start, Date.parse("2026-12-03T00:05:00"));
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
