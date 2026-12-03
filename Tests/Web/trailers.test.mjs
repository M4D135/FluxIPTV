import assert from "node:assert/strict";
import { test } from "node:test";
globalThis.document ??= { querySelector() {} };
const { archiveSearch, archiveStream, choose, filmOf, followTrailers, identifiers, orderTrailers, rankArchive, readSpeech, trailerSearch } =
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
test("the language of the interface comes first, then that of the film; the provider’s stream before all", () => {
  const result = { language: "en", found: [{ url: "https://archive.org/download/a/a.mp4", speech: {} }, { youtube: "aaaaaaaaaaa", speech: { spoken: "fr" } }, { youtube: "bbbbbbbbbbb", speech: { spoken: "de" } }] };
  assert.deepEqual(orderTrailers({ youtube: "ccccccccccc" }, { speech: {} }, result, "fr"),
    [{ youtube: "aaaaaaaaaaa" }, { youtube: "ccccccccccc" }, { url: "https://archive.org/download/a/a.mp4" }]);
  assert.deepEqual(orderTrailers({ youtube: "ccccccccccc" }, { gone: true }, null, "fr"), []);
  assert.deepEqual(orderTrailers({ url: "https://p.example/t.mp4" }, null, null, "fr"), [{ url: "https://p.example/t.mp4" }]);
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
  assert.ok(asked.every(address => /^https:\/\/(www\.wikidata\.org|archive\.org)\//.test(address) && !/secret|user|pass/.test(address)));
});
test("nothing is asked when the provider gives a stream, and what it names plays when the network is silent", async () => {
  const said = [];
  await followTrailers({ title: "Dune", trailer: "https://p.example/t.mp4" }, "fr", new AbortController().signal, routes => said.push(routes), () => assert.fail());
  assert.deepEqual(said, [[{ url: "https://p.example/t.mp4" }]]);
  const named = [];
  await followTrailers({ title: "Dune", trailer: "ccccccccccc" }, "fr", new AbortController().signal, routes => named.push(routes), async () => null);
  assert.deepEqual(named.at(-1), [{ youtube: "ccccccccccc" }]);
});
