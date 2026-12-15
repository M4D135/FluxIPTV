import test from "node:test";
import assert from "node:assert/strict";
import { durationMinutes, normalizeCatalogQuery, matchesCatalogQuery, filterCatalog, naturalCompare, smartShelfItems } from "../../web/catalog-discovery.mjs";

test("duration filters distinguish a known duration from a malformed or absent one", () => {
  for (const [raw, expected] of [["01:40:00", 100], ["90:00", 90], ["1 h 40 min", 100], ["90 min", 90], ["90", 90], ["1h", 60], ["00:99:00", null], ["1h99", null], ["", null], [null, null], ["999999999999999999999999:12", null]]) assert.equal(durationMinutes(raw), expected, String(raw));
});

test("combined filters use known catalogue facts and preserve unknown values honestly", () => {
  const item = { id: "film", kind: "movie", title: "Été", group: "France", year: "2021", genre: "Comédie", duration: "90 min", cast: [{ name: "Adèle Haenel" }] };
  const query = { text: "ete", genre: "comedie", person: "adele", minYear: 2020, maxMinutes: 100, watched: "unseen" };
  assert.equal(matchesCatalogQuery(item, query), true);
  assert.equal(matchesCatalogQuery({ ...item, duration: "" }, query), false);
  assert.equal(matchesCatalogQuery(item, query, { seconds: 100, duration: 100 }), false);
  assert.equal(matchesCatalogQuery(item, { watched: "progress" }, { seconds: 600, duration: 5400 }), true);
  assert.equal(matchesCatalogQuery(item, { person: "inconnu" }), false);
});

test("invalid filters and inverted ranges never silently broaden the selection", () => {
  for (const query of [{ minYear: 2030, maxYear: 2000 }, { minMinutes: -3 }, { text: [] }, { watched: "anything" }, { maxMinutes: Infinity }]) assert.equal(normalizeCatalogQuery(query), null);
  assert.deepEqual(filterCatalog([{ id: "a", title: "A" }], { minMinutes: -3 }), []);
});

test("natural sort handles numeric suffixes without converting enormous numbers", () => {
  const titles = ["Film 10", "film 2", "Épisode 12", "Episode 3", "Film 0002"];
  const rows = filterCatalog(titles.map((title, id) => ({ id: String(id), title })), {}, { order: "name" });
  assert.deepEqual(rows.map(row => row.title), ["Episode 3", "Épisode 12", "film 2", "Film 0002", "Film 10"]);
  assert.ok(naturalCompare("Episode 999999999999999999999999", "Episode 1000000000000000000000000") < 0);
});

test("a saved rule re-evaluates the current source, not a stale array of results", () => {
  const rule = { id: "short", name: "Courts", kind: "movie", query: { maxMinutes: 95 }, sourceID: "source-a" };
  const items = [{ id: "a", kind: "movie", duration: "90" }, { id: "b", kind: "movie", duration: "120" }, { id: "c", kind: "live", duration: "30" }];
  assert.deepEqual(smartShelfItems(items, rule, { sourceID: "source-a" }).map(item => item.id), ["a"]);
  assert.deepEqual(smartShelfItems(items, rule, { sourceID: "source-b" }), []);
  assert.deepEqual(smartShelfItems([...items, { id: "d", kind: "movie", duration: "80" }], rule, { sourceID: "source-a" }).map(item => item.id), ["a", "d"]);
});

test("cancelled discovery never returns a partial catalogue", () => {
  const controller = new AbortController(); controller.abort();
  assert.throws(() => filterCatalog([{ id: "a", title: "A" }], {}, { signal: controller.signal }), { name: "AbortError" });
});

test("une même recherche prépare ses critères une fois et tient compte des modifications", t => {
  const criteria = { genre: "Épique", person: "André", minYear: "2020" };
  const film = { genre: "Epique", cast: "Andre", year: 2020 };
  const normalize = t.mock.method(String.prototype, "normalize");
  for (let n = 0; n < 100; n++) assert.ok(matchesCatalogQuery(film, criteria));
  assert.equal(normalize.mock.calls.filter(call => String(call.this) === "Épique").length, 1);
  criteria.minYear = 2021;
  assert.equal(matchesCatalogQuery(film, criteria), false);
  criteria.minYear = "2020";
  criteria.person = "Luc";
  assert.equal(matchesCatalogQuery(film, criteria), false);
  criteria.person = "";
  assert.ok(matchesCatalogQuery(film, criteria));
});

test("les critères déjà fournis par Xtream fonctionnent avant l’ouverture des fiches", async t => {
  const { loadXtream } = await import("../../web/catalogue.mjs");
  const calls = t.mock.method(globalThis, "fetch", async url => {
    const action = url.searchParams.get("action");
    if (!action) return Response.json({ user_info: { auth: 1 } });
    if (action === "get_vod_streams") return Response.json([
      { stream_id: 1, name: "Film", genre: "Comédie", duration: "01:40:00", cast: "Adèle", director: "René" },
      { stream_id: 2, name: "Court", genre: "Documentaire", duration_secs: 1800, actors: "Léon" },
    ]);
    if (action === "get_series") return Response.json([
      { series_id: 1, name: "Série", genre: "Drame", cast: "Inès" },
    ]);
    return Response.json([]);
  });
  const result = await loadXtream({ server: "https://fixture.invalid/", username: "test", password: "test" });
  const find = query => filterCatalog(result.items, query).map(item => item.title);
  assert.deepEqual(find({ genre: "comedie", minMinutes: 100, person: "adele" }), ["Film"]);
  assert.deepEqual(find({ person: "rene" }), ["Film"]);
  assert.deepEqual(find({ person: "leon", maxMinutes: 30 }), ["Court"]);
  assert.deepEqual(find({ person: "ines", genre: "drame" }), ["Série"]);
  assert.equal(calls.mock.callCount(), 7);
});
