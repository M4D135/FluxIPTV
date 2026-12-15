import test from "node:test";
import assert from "node:assert/strict";
import { buildCatalogVersions, groupedItems, chooseVersion, setVersionPreference, reconcileVariantIDs, reconcileVariantHistory } from "../../web/catalog-versions.mjs";

const movie = (id, title, extras = {}) => ({ id, kind: "movie", title, group: "Films", ...extras });

test("versions collapse only with an identity, while real playable IDs remain available", () => {
  const items = [movie("b", "FR - Dune (2021) HD"), movie("a", "EN - Dune (2021) 4K"), movie("old", "Dune (1984) HD"), movie("unknown", "Dune HD")];
  const index = buildCatalogVersions(items, { sourceID: "source-a" });
  assert.equal(index.groups.size, 1);
  assert.deepEqual(index.variants("b").map(item => item.id), ["b", "a"]);
  assert.deepEqual(groupedItems(items, index).map(item => item.id), ["a", "old", "unknown"]);
  assert.equal(chooseVersion(items[0], index, null, ["fr"]).id, "b");
  assert.equal(index.byID.size, 4);
});

test("a language in a name is no label, and a label still is", () => {
  const merged = (a, b, extras = {}) => buildCatalogVersions([movie("a", a, extras), movie("b", b, extras)]).groups.size === 1;
  assert.equal(merged("Johnny English (2003)", "Johnny (2003)"), false);
  assert.equal(merged("Johnny English (2003) 1080p", "FR - Johnny English (2003)"), true);
  assert.equal(merged("Dune FRENCH (2021)", "Dune (2021)"), true);
  assert.equal(merged("Dune | English (2021)", "Dune (2021)"), true);
  assert.equal(merged("Dune TRUEFRENCH HD (2021)", "Dune (2021)"), true);
  assert.equal(merged("Dune (2021 VF) HD", "Dune (2021)"), true);
  assert.equal(merged("Dune (VF)(2021)", "Dune (2021)"), true);
  assert.equal(merged("Archives (1914-1918) (2021)", "Archives (2021)"), false);
  assert.equal(merged("La Longue Marche", "The Long Walk", { tmdb: "5" }), true);
  assert.equal(merged("Film version longue", "Film", { tmdb: "5" }), false);
});

test("source, editions, sequels, conflicting facts and episodes remain distinct", () => {
  const items = [movie("one", "Film (2020)", { tmdb: "1", director: "A" }), movie("director", "Film (2020)", { tmdb: "1", director: "B" }),
    movie("extended", "Film Extended (2020)", { tmdb: "1", director: "A" }), movie("other-source", "Film (2020)", { tmdb: "1", director: "A", sourceID: "other" }),
    movie("two", "Film 2 (2020)"), { id: "episode-1", kind: "series", title: "Pilot", tmdb: "99", season: 1, episode: 1 },
    { id: "episode-2", kind: "series", title: "Pilot", tmdb: "99", season: 1, episode: 1 }];
  assert.equal(buildCatalogVersions(items).groups.size, 0);
  const contradictory = buildCatalogVersions([movie("a", "Film", { tmdb: "2", year: "2020" }), movie("b", "Film", { tmdb: "2", year: "1990" }), movie("c", "Film", { tmdb: "2" })]);
  assert.equal(contradictory.groups.size, 0);
});

test("channels need exact guide/name/group evidence; +1 and regional channels do not merge", () => {
  const channel = (id, title, guide = "same") => ({ id, title, kind: "live", group: "FR", guide });
  const items = [channel("a", "France 2 HD"), channel("b", "France 2 FHD"), channel("c", "France 2 +1 HD"), channel("d", "France 2 Nord HD"), channel("e", "France 2 HD", "other")];
  assert.equal(buildCatalogVersions(items).groups.size, 1);
  assert.equal(groupedItems(items, buildCatalogVersions(items)).length, 4);
});

test("explicit choice persists locally, missing choices fall back without being erased", () => {
  const items = [movie("a", "Film (2020) HD"), movie("b", "Film (2020) 4K")];
  const index = buildCatalogVersions(items);
  const preferences = setVersionPreference(null, items[0], "b", index);
  assert.equal(chooseVersion(items[0], index, preferences).id, "b");
  const next = buildCatalogVersions([items[0]], { previous: index });
  assert.equal(chooseVersion(items[0], next, preferences).id, "a");
  assert.equal(chooseVersion(items[0], buildCatalogVersions(items, { previous: next }), preferences).id, "b");
  assert.equal(chooseVersion(items[0], index, setVersionPreference(preferences, items[0], null, index)).id, "a");
});

test("removed representatives retain aliases across consecutive refreshes", () => {
  const a = movie("a", "Film (2020) HD"), b = movie("b", "Film (2020) 4K"), c = movie("c", "Film (2020) SD");
  const first = buildCatalogVersions([a, b]), second = buildCatalogVersions([b, c], { previous: first }), third = buildCatalogVersions([c], { previous: second });
  assert.equal(third.representativeID("a"), "c");
  assert.deepEqual(reconcileVariantIDs(["a", "b", "unknown"], third), ["c", "unknown"]);
  const history = reconcileVariantHistory({ a: { seconds: 1800, duration: 1800, updated: 1 }, b: { seconds: 200, duration: 1800, updated: 2 } }, third);
  assert.equal(history.c.seconds, 200);
  assert.equal(history.c.previouslyCompleted, true);
});

test("duplicate provider IDs and adversarial opaque IDs cannot mutate prototypes", () => {
  const one = movie("a", "Film (2020)");
  assert.equal(buildCatalogVersions([one, one]).groups.size, 0);
  const history = JSON.parse('{"__proto__":{"seconds":30,"duration":120,"updated":1}}');
  const result = reconcileVariantHistory(history, buildCatalogVersions());
  assert.equal(Object.getPrototypeOf(result), null);
  assert.equal(Object.hasOwn(result, "__proto__"), true);
  assert.equal({}.seconds, undefined);
});

test("a large catalogue retains every raw version and projects each work once", () => {
  const items = Array.from({ length: 60000 }, (_, i) => movie("film-" + i, "Film " + Math.floor(i / 2) + " (2020) " + (i % 2 ? "HD" : "4K")));
  const index = buildCatalogVersions(items);
  assert.equal(index.byID.size, 60000);
  assert.equal(index.groups.size, 30000);
  assert.equal(groupedItems(items, index).length, 30000);
});

test("le choix explicite ou automatique ne reparcourt pas toutes les variantes pour chaque titre", () => {
  const items = Array.from({ length: 2000 }, (_, i) => movie("movie-" + i, "Film (2024) HD"));
  const index = buildCatalogVersions(items);
  const preference = setVersionPreference(null, items[0], items.at(-1).id, index);
  let reads = 0;
  const variants = index.variants(items[0].id);
  index.groups.set(items[0].id, new Proxy(variants, {
    get(target, key) { if (/^\d+$/.test(String(key))) reads++; return target[key]; },
  }));
  for (const item of items.slice(0, 10)) {
    assert.equal(chooseVersion(item, index, preference), items.at(-1));
    assert.equal(chooseVersion(item, index, null), items[0]);
  }
  assert.ok(reads < items.length);
});

test("les titres sans variantes évitent les tables de conflits par film", () => {
  const items = Array.from({ length: 3000 }, (_, i) =>
    movie("movie-" + i, "Titre " + i, { tmdb: String(10000 + i), year: "2025" }));
  let count = 0, index;
  const NativeSet = globalThis.Set;
  try {
    globalThis.Set = class extends NativeSet {
      constructor(values) { super(values); if (!values) count++; }
    };
    index = buildCatalogVersions(items);
  } finally { globalThis.Set = NativeSet; }
  assert.ok(count < 10, String(count));
  assert.equal(index.groups.size, 0);
  assert.equal(index.workByID.size, items.length);
  const extra = movie("movie-a", "Titre 0 HD", { tmdb: "10000" });
  const next = buildCatalogVersions([extra, ...items]);
  assert.equal(next.key(extra.id), index.key(items[0].id));
  assert.equal(next.variants(extra.id).length, 2);
});
