import assert from "node:assert/strict";
import { test } from "node:test";
globalThis.document ??= { querySelector() {} };
const { channelShelf, columnsOf, folderShelf, isAdult, isSeparator, listShelf, metrics, newest, ofTheDay, pickTitles, place, step, titleShelf, watchedShelf } =
  await import("../../web/home-shelf.mjs");

const film = (number, title = "Film " + number, extra = {}) => ({ id: "movie-" + number, kind: "movie", title, group: "Cinéma", art: "https://a.b/c.jpg", ...extra });
const channel = number => ({ id: "live-" + number, kind: "live", title: "Chaîne " + number, group: "Général", art: "" });

test("the last films come first, each once whatever its versions", () => {
  const items = [film(1, undefined, {added:1}), film(50, "FR - Dune (2021) 4K", {added:50}), film(60, "Dune (2021)", {added:60}), film(7, undefined, {added:7}), film(30, "Blanc", { art: "" }), film(40, "Privé", { group: "XXX Adultes" })];
  assert.deepEqual(newest(items, { limit: 3 }).map(item => item.id), ["movie-60", "movie-7", "movie-1"]);
  assert.deepEqual(newest(items, { limit: 2, accepts: item => item.id !== "movie-60" }).map(item => item.id), ["movie-50", "movie-7"]);
});
test("a list that does not say when its titles came offers titles of the day, the same until tomorrow", () => {
  const items = Array.from({ length: 500 }, (_, n) => ({ ...film(n), id: "m3u:" + "x".repeat(4) + n + "z" }));
  const pick = pickTitles(items, 20000);
  assert.equal(pick.newest, false);
  assert.equal(pick.items.length, 16);
  assert.deepEqual(pick.items, ofTheDay(items, 20000));
  assert.notDeepEqual(ofTheDay(items, 20001), pick.items);
});
test("the languages of the user are widened when hardly any title speaks them", () => {
  const items = [film(1, "FR - Seul"), ...Array.from({ length: 9 }, (_, n) => film(10 + n, "EN - Autre " + n))];
  assert.equal(pickTitles(items, 1, { accepts: item => item.title.startsWith("FR") }).items.length, 10);
});
test("the channels watched last, then the favourites, then a category, in whole columns", () => {
  const shelf = channelShelf({ recent: [channel(1), channel(2)], favorites: [channel(2), channel(3)], category: [channel(4), channel(5)], name: "Général" });
  assert.deepEqual(shelf[0].tiles.map(tile => tile.id), ["live-1", "live-2", "live-3", "live-4"]);
  assert.equal(shelf[0].part, "channels");
  assert.equal(channelShelf({ category: [channel(4)], name: "Général" })[0].name, "Général");
});
test("lists of favourites of the same name are told apart", () => {
  const shelf = listShelf([{ id: "a", name: "Favoris", kind: "live", items: [channel(1)] }, { id: "b", name: "Favoris", kind: "movie", items: [film(1)] }, { id: "c", name: "Vide", kind: "movie", items: [] }]);
  assert.deepEqual(shelf.map(group => [group.key, group.shape, group.tiles.length]), [["a", "screen", 1], ["b", "cover", 1]]);
});
test("the arrows walk the shelf, and leave it for the bar", () => {
  const shelf = channelShelf({ category: [1, 2, 3, 4, 5, 6].map(channel), name: "Général" });
  assert.deepEqual(columnsOf(shelf[0], 2).map(column => column.map(tile => tile.id)), [["live-1", "live-4"], ["live-2", "live-5"], ["live-3", "live-6"]]);
  assert.deepEqual(step(shelf, "live-1", "down", 2), { tile: "live-4" });
  assert.deepEqual(step(shelf, "live-4", "down", 2), { to: "below" });
  assert.deepEqual(step(shelf, "live-1", "up", 2), { to: "above" });
  assert.deepEqual(step(shelf, "live-4", "forward", 2), { tile: "live-5" });
  assert.deepEqual(step(shelf, "live-3", "forward", 2), { to: "stay" });
  assert.deepEqual(step(shelf, "live-3", "forward", 2, true), { tile: "live-1" });
});
test("what was left unfinished is not shown twice", () => {
  const shelf = titleShelf([{ id: "movie-1", item: film(1), progress: 0.4 }], { items: [film(1), film(2)], newest: true });
  assert.deepEqual(shelf.map(group => group.tiles.map(tile => tile.id)), [["movie-1"], ["movie-2"]]);
});
test("what was watched last stands by kind, the one pointed at first and longer, what was left unfinished before it", () => {
  const tiles = (make, count) => Array.from({ length: count }, (_, n) => ({ id: make(n).id, item: make(n) }));
  const show = number => ({ id: "series-" + number, kind: "series", title: "Série " + number });
  const seen = { live: tiles(channel, 9), movie: tiles(film, 20), series: tiles(show, 1) };
  const films = watchedShelf(seen, "movie");
  assert.deepEqual(films.map(group => [group.part, group.kind, group.shape, group.tiles.length]),
    [["watched", "movie", "cover", 12], ["watched", "series", "cover", 1], ["watched", "live", "screen", 6]]);
  // Two rows of channels are never left with a hole.
  assert.deepEqual(watchedShelf(seen, "live").map(group => [group.kind, group.tiles.length]), [["live", 8], ["movie", 6], ["series", 1]]);
  const resumed = watchedShelf(seen, "", [{ id: "movie-1", item: film(1), progress: 0.4 }]);
  assert.deepEqual(resumed.map(group => [group.part, group.tiles.length]), [["resume", 1], ["watched", 6], ["watched", 1], ["watched", 6]]);
  assert.ok(!resumed[1].tiles.some(tile => tile.id === "movie-1"));
  assert.deepEqual(watchedShelf({ live: [], movie: [], series: [] }, "live"), []);
});
test("a folder shows what it keeps by kind, in its order, then those beside it under their names", () => {
  const shelf = folderShelf([channel(1), film(1), channel(2), film(2)], [{ id: "folder-a", name: "Soirée", items: [film(2), film(3)] }]);
  assert.deepEqual(shelf.map(group => [group.part, group.kind, group.name ?? "", group.tiles.map(tile => tile.id).join()]),
    [["kept", "live", "", "live-1,live-2"], ["kept", "movie", "", "movie-1,movie-2"], ["list", "movie", "Soirée", "movie-3"]]);
  assert.equal(folderShelf(Array.from({ length: 60 }, (_, n) => film(n)))[0].tiles.length, 24);
  assert.deepEqual(folderShelf([]), []);
});
test("a home screen does not show adult categories of itself, nor the lines between two groups", () => {
  assert.ok(isAdult("FR | +18 Adultes") && isAdult("XXX") && !isAdult("Essex") && !isAdult("Documentaires"));
  assert.ok(isSeparator("##### SPORT #####") && !isSeparator("TF1") && !isSeparator("13ème Rue"));
});
test("the shelf stands between the name and the bar, or not at all", () => {
  const spot = place({ top: 70, foot: 840, unit: 1, width: 1920 });
  assert.ok(spot.shelfTop + 52 + spot.metrics.cover.height <= 840);
  assert.ok(spot.headlineTop >= 70 && spot.metrics.rows === 2);
  assert.equal(place({ top: 70, foot: 420, unit: 1, width: 1920 }), null);
  const tile = metrics(430, 1);
  assert.equal(tile.screen.height * 2 + 26, 430);
});

test("un seul parcours des favoris donne les premières tuiles dans l’ordre numérique, par genre", async () => {
  const { favoritePreviews, limits } = await import("../../web/home-shelf.mjs");
  const input = Array.from({length:3000}, (_, n) => n % 2 ? film(3000-n) : channel(3000-n));
  input.push(film("bis","Film 1"));
  const catalog = new Map(input.map(item=>[item.id,item]));
  const keys = [...catalog.keys(), "absent"];
  let reads = 0;
  const {compare} = new Intl.Collator("fr", {numeric:true});
  const result = favoritePreviews(keys, {get(key) { reads++; return catalog.get(key); }}, compare);
  for (const kind of ["movie","live","series"]) {
    const limit = kind === "live" ? limits.channels : limits.listTitles;
    assert.deepEqual(result[kind], input.filter(item=>item.kind===kind)
      .sort((a,b)=>compare(a.title,b.title)).slice(0,limit));
  }
  assert.equal(reads, keys.length);
});
