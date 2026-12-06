import assert from "node:assert/strict";
import { test } from "node:test";
globalThis.document ??= { querySelector() {} };
const { archiveSearch, archiveStream, choose, filmOf, followTrailers, identifiers, orderTrailers, rankArchive, readSpeech,
  storeCountry, storeExcerpt, storeItems, storeQueries, storeSearchURL, trailerSearch } =
  await import("../../web/trailers.mjs");
const { bareTitle, bracketedYear, comparable, readableName } = await import("../../web/film-names.mjs");

test("the name of a film is read without what a provider writes around it", () => {
  assert.equal(readableName("FR - Le Comte de Monte-Cristo (2024) 4K MULTI"), "Le Comte de Monte-Cristo");
  assert.equal(readableName("|EN| Blade Runner 2049"), "Blade Runner 2049");
  assert.equal(bareTitle("Mission : Impossible"), "Mission : Impossible");
  assert.equal(readableName("Alien: Romulus"), "Alien: Romulus");
  assert.equal(bracketedYear("Dune (2021) [4K]"), 2021);
  assert.equal(comparable("The Fast & the Furious"), comparable("Fast and the Furious"));
});
test("what a trailer speaks is read in its name", () => {
  assert.deepEqual(readSpeech("DUNE Bande Annonce VF (2021)"), { spoken: "fr" });
  assert.deepEqual(readSpeech("Dune - Bande-annonce VOST"), { subtitled: "fr" });
  assert.deepEqual(readSpeech("Dune Trailer German Deutsch"), { spoken: "de" });
  assert.deepEqual(readSpeech("Dune | Official Trailer"), {});
});
test("the language of the interface comes first, then that of the film", () => {
  const result = { language: "en", found: [{ url: "https://archive.org/download/a/a.mp4", speech: {} }, { youtube: "aaaaaaaaaaa", speech: { spoken: "fr" } }, { youtube: "bbbbbbbbbbb", speech: { spoken: "de" } }] };
  assert.deepEqual(orderTrailers({ youtube: "ccccccccccc" }, { speech: {} }, result, "fr"),
    [{ youtube: "aaaaaaaaaaa" }, { youtube: "ccccccccccc" }, { url: "https://archive.org/download/a/a.mp4" }]);
  assert.deepEqual(orderTrailers({ youtube: "ccccccccccc" }, { gone: true }, null, "fr"), []);
  assert.deepEqual(orderTrailers({ url: "https://p.example/t.mp4" }, null, null, "fr"), [{ url: "https://p.example/t.mp4" }]);
});
test("a provider stream of unknown language comes after a trailer of the interface", () => {
  const result = { language: "en", found: [{ url: "https://archive.org/download/a/a.mp4", speech: { spoken: "fr" } },
    { url: "https://archive.org/download/b/b.mp4", speech: {} }] };
  assert.deepEqual(orderTrailers({ url: "https://p.example/t.mp4" }, null, result, "fr"),
    [{ url: "https://archive.org/download/a/a.mp4" }, { url: "https://p.example/t.mp4" }, { url: "https://archive.org/download/b/b.mp4" }]);
  // Nothing speaks the interface: the provider stream stays first.
  const english = { language: "en", found: [{ url: "https://archive.org/download/a/a.mp4", speech: { spoken: "en" } }] };
  assert.deepEqual(orderTrailers({ url: "https://p.example/t.mp4" }, null, english, "fr"),
    [{ url: "https://p.example/t.mp4" }, { url: "https://archive.org/download/a/a.mp4" }]);
});
test("the trailer of another film is refused", () => {
  const candidates = [{ identifier: "a", title: "Dune: Part Two Trailer (2024)", year: 2024 }, { identifier: "b", title: "Dune Official Trailer (1984)", year: 1984 },
    { identifier: "c", title: "Dune - Official Trailer", year: 2020 }, { identifier: "d", title: "Dune explained", year: 2021 }];
  assert.deepEqual(rankArchive(candidates, ["Dune"], 2021, "fr", "en").map(one => one.identifier), ["c"]);
  assert.match(decodeURIComponent(archiveSearch(["Le Roi Lion", "The Lion King"])), /title:\(roi\+lion\)\+OR\+title:\(lion\+king\)/);
});
test("a file every device plays is chosen", () => {
  const answer = { result: [{ name: "x.mov", format: "QuickTime", size: "9000000" }, { name: "x x265.mp4", format: "MPEG4", size: "9000000" },
    { name: "x.ia.mp4", format: "h.264 IA", size: "9000000", height: "480" }, { name: "x.mp4", format: "h.264", size: "9000000", height: "720" }] };
  assert.equal(archiveStream(answer, "id"), "https://archive.org/download/id/x.ia.mp4");
});
test("the film is the one of its name and year", () => {
  const claims = year => ({ P57: [{}], P577: [{ mainsnak: { datavalue: { value: { time: "+" + year + "-01-01T00:00:00Z" } } } }] });
  const answer = { entities: { Q1: { labels: { fr: { value: "Dune" } }, claims: claims(1984) }, Q2: { labels: { fr: { value: "Dune" } }, claims: claims(2021) } } };
  assert.deepEqual(identifiers({ search: [{ id: "Q1" }, { id: "P3" }] }), ["Q1"]);
  assert.ok(choose(answer, ["Q1", "Q2"], ["Dune"], 2021).sure);
  assert.equal(choose(answer, ["Q1", "Q2"], ["Dune"], null), null);
});
test("only the name, the year and the number of the film are asked about", async () => {
  const asked = [];
  const result = await trailerSearch(async address => { asked.push(address); return { status: 200, data: {} }; })
    .search(filmOf({ title: "FR - Dune (2021)", url: "http://secret.example/user/pass/1.mkv", tmdb: "438631" }), "fr");
  assert.deepEqual(result, { language: undefined, found: [] });
  assert.ok(asked.every(address => /^https:\/\/(www\.wikidata\.org|archive\.org|itunes\.apple\.com)\//.test(address) && !/secret|user|pass/.test(address)));
});
test("the iTunes Store answers beside the archive, and only the film of its name and year is kept", async () => {
  const store = { resultCount: 2, results: [
    { kind: "feature-movie", trackName: "Dune", releaseDate: "2021-08-20T00:00:00Z", previewUrl: "https://video-ssl.itunes.apple.com/x.m4v" },
    { kind: "tv-episode", trackName: "Dune", releaseDate: "2024-01-01T00:00:00Z", previewUrl: "https://video-ssl.itunes.apple.com/y.m4v" }] };
  const asked = [];
  const result = await trailerSearch(async address => {
    asked.push(address);
    return address.includes("itunes.apple.com") ? { status: 200, data: store } : { status: 200, data: {} };
  }).search(filmOf({ title: "Dune (2021)" }), "fr");
  // The store of the country of the interface keeps the trailer of that
  // country: its excerpt is ranked as spoken in the language of the interface.
  assert.deepEqual(result, { language: undefined, found: [{ url: "https://video-ssl.itunes.apple.com/x.m4v", speech: { spoken: "fr" } }] });
  assert.ok(asked.some(address => address.includes("country=FR") && address.includes("term=Dune")));
  assert.ok(asked.every(address => !/secret|user|pass/.test(address)));
});
test("the US store answers the version of the film when the local store keeps none", async () => {
  const result = await trailerSearch(async address => address.includes("country=FR")
    ? { status: 200, data: { results: [] } }
    : address.includes("itunes.apple.com")
      ? { status: 200, data: { results: [{ kind: "feature-movie", trackName: "Dune", releaseDate: "2021-08-20T00:00:00Z", previewUrl: "https://video-ssl.itunes.apple.com/us.m4v" }] } }
      : { status: 200, data: {} }).search(filmOf({ title: "Dune (2021)" }), "fr");
  // No language of the interface is claimed for the version of the film.
  assert.deepEqual(result, { language: undefined, found: [{ url: "https://video-ssl.itunes.apple.com/us.m4v", speech: {} }] });
});
test("the store of a language, its answers and its strict matching", () => {
  assert.equal(storeCountry("fr"), "FR");
  assert.equal(storeCountry("pt-BR"), "BR");
  assert.equal(storeCountry("zh-Hant"), "TW");
  assert.equal(storeCountry("zh-Hans"), "US");
  assert.equal(storeCountry("ru"), "US");
  assert.equal(storeCountry("en"), "US");
  const url = storeSearchURL("Dune", "FR");
  assert.ok(url.startsWith("https://itunes.apple.com/search?") && url.includes("country=FR") && url.includes("term=Dune") && !url.includes("media="));
  assert.equal(storeSearchURL("D", "FR"), null);
  const items = storeItems({ results: [
    { kind: "feature-movie", trackName: "Dune", releaseDate: "2021-08-20T00:00:00Z", previewUrl: "https://v.example/x.m4v" },
    { kind: "feature-movie", trackName: "Dune", releaseDate: "1984-11-01T00:00:00Z", previewUrl: "https://v.example/w.m4v" },
    { kind: "feature-movie", trackName: "Dune: Part Two", releaseDate: "2024-02-01T00:00:00Z", previewUrl: "https://v.example/y.m4v" },
    { kind: "tv-episode", trackName: "Dune", releaseDate: "2024-01-01T00:00:00Z", previewUrl: "https://v.example/z.m4v" },
    { kind: "feature-movie", trackName: "Dune: The Real Story", releaseDate: "2026-01-01T00:00:00Z" }] });
  assert.deepEqual(items.map(one => one.title), ["Dune", "Dune", "Dune: Part Two"]);
  assert.equal(items[0].year, 2021);
  assert.equal(storeExcerpt(items, ["Dune"], 2021).previewURL, "https://v.example/x.m4v");
  assert.equal(storeExcerpt(items, ["Dune"], 1999), null);
  assert.equal(storeExcerpt(items, ["Dune"], 2024), null, "The suite is not the first film.");
  assert.equal(storeExcerpt(items, ["Dune: Part Two"], 2024).previewURL, "https://v.example/y.m4v");
  assert.equal(storeExcerpt(items, ["Dune"], null), null, "Two films of the same name: none can be chosen.");
  assert.deepEqual(storeQueries(filmOf({ title: "Dune : Deuxième Partie", originalTitle: "Dune: Part Two" })),
    ["Dune : Deuxième Partie", "Dune: Part Two", "Dune"]);
});
test("nothing is asked when the provider gives a stream, and what it names plays when the network is silent", async () => {
  const said = [];
  await followTrailers({ title: "Dune", trailer: "https://p.example/t.mp4" }, "fr", new AbortController().signal, routes => said.push(routes), () => assert.fail());
  assert.deepEqual(said, [[{ url: "https://p.example/t.mp4" }]]);
  const named = [];
  await followTrailers({ title: "Dune", trailer: "ccccccccccc" }, "fr", new AbortController().signal, routes => named.push(routes), async () => null);
  assert.deepEqual(named.at(-1), [{ youtube: "ccccccccccc" }]);
});
