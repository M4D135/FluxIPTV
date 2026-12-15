import test from "node:test";
import assert from "node:assert/strict";
import { catalogSearch } from "../../web/desktop.mjs";

function fixture(length, pause = async () => {}) {
  const items = Array.from({length}, (_, index) => ({ id: index, title: "film " + index }));
  const counts = { reads: 0, sorts: 0 };
  let active = true;
  const catalog = {
    byKind: {movie: items},
    searchKey(item) { counts.reads++; return item.title; },
    async sortedKind(kind, order, pause, current) {
      counts.sorts++;
      await pause();
      return current() ? items.slice().reverse() : [];
    },
  };
  const search = catalogSearch(catalog, "movie", items, pause, () => active);
  return { search, counts, leave() { active = false; } };
}

test("un préfixe ne conserve pas l’ordre précédent après changement de tri", async () => {
  const {search} = fixture(12);
  const ids = async order => (await search("film 1", order)).matches.map(i => i.id);
  assert.deepEqual(await ids(""), [1,10,11]);
  assert.deepEqual(await ids("az"), [11,10,1]);
  assert.deepEqual(await ids(""), [1,10,11]);
});

test("90 000 titres : un préfixe affiné ne relit que les résultats précédents", async () => {
  const {search, counts} = fixture(90000);
  const broad = await search("film 89", "");
  assert.equal(counts.reads, 90000);
  const narrow = await search("film 8999", "");
  assert.equal(counts.reads, 90000 + broad.matches.length);
  assert.equal(narrow.matches.length, 11);
  assert.equal((await search("", "")).matches.length, 90000);
});

test("deux frappes partagent le tri mais seule la dernière publie ses résultats", async () => {
  const {search, counts} = fixture(90000);
  const first = search("film 8", "az");
  const second = search("film 89", "az");
  assert.equal(await first, undefined);
  assert.equal((await second).matches[0].id, 89999);
  assert.equal(counts.sorts, 1);
});

test("une recherche quittée pendant la première pause abandonne tout le reste", async () => {
  const {search, counts, leave} = fixture(90000);
  const reading = search("film", "");
  leave();
  assert.equal(await reading, undefined);
  assert.equal(counts.reads, 768);
});

test("un critère évolutif est réévalué même quand on rallonge le texte", async () => {
  const {search} = fixture(120);
  let watched = 1;
  const accept = i => i.id === watched;
  assert.equal((await search("film", "", accept)).matches[0].id, 1);
  watched = 10;
  assert.equal((await search("film 1", "", accept)).matches[0].id, 10);
});

test("les régions enregistrées survivent au premier écran vide et les catégories sont réutilisées", async () => {
  const { catalogGroups } = await import("../../web/desktop.mjs");
  const items = Array.from({length:90000}, (_, i)=>({group:i%3 ? "Série" : "Film", lang:i%2 ? "fr" : "en"}));
  let reads = 0, active = true;
  const list = (rows, selected) => catalogGroups(rows,selected,item=>{reads++; return item.lang;},async()=>{},()=>active);
  assert.deepEqual((await list(undefined, ["fr"])).selected, ["fr"]);
  const first = await list(items, ["fr","xx"]);
  assert.deepEqual(first.selected, ["fr"]);
  assert.equal(first.subset.length, 45000);
  assert.equal(first.counts.get("Film"), 15000);
  assert.equal(first.counts.get("Série"), 30000);
  assert.equal((await list(items, ["fr"])).subset, first.subset);
  assert.equal(reads, 90000);
  assert.equal((await list(items, ["xx"])).subset, items);
  assert.deepEqual((await list([], ["fr"])).selected, []);
  const stale = list(items, ["en"]);
  active = false;
  assert.equal(await stale, undefined);
});
