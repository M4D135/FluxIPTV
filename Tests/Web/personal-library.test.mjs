import test from "node:test";
import assert from "node:assert/strict";
import { webcrypto } from "node:crypto";
import { createPersonalLibrary, createPersonalProfile, previewPersonalBackup, publicArtworkURL, MAX_BACKUP_BYTES, PERSONAL_LIBRARY_KEY } from "../../web/personal-library.mjs";

if (!globalThis.crypto?.subtle) Object.defineProperty(globalThis, "crypto", { value: webcrypto });
function memory() { const values = new Map(); return { getItem: key => values.get(key) ?? null, setItem: (key, value) => values.set(key, value), values }; }
function fixture() { return { format: "dockiptv-personal-library", schemaVersion: 1, exportedAt: "2026-12-12T10:00:00Z", profiles: [createPersonalProfile("Parent", false, "parent")] }; }

test("initial profile migrates legacy state once and preserves the existing source-owned snapshot", () => {
  const storage = memory(), first = createPersonalLibrary({ storage, legacyState: { favoriteIDs: ["movie:one"] } });
  first.hideItems(["movie:hidden"]);
  const reloaded = createPersonalLibrary({ storage, legacyState: { favoriteIDs: ["movie:other"] } });
  assert.deepEqual(reloaded.legacyState(), { favoriteIDs: ["movie:one"] });
  assert.equal(reloaded.allows("movie:hidden"), false);
  const copy = reloaded.activeProfile; copy.hiddenIDs.length = 0;
  assert.equal(reloaded.allows("movie:hidden"), false, "caller cannot mutate a live profile through its snapshot");
});

test("profile switching keeps organisation and legacy progress isolated", async () => {
  const library = createPersonalLibrary({ storage: memory(), legacyState: { position: 10 } });
  library.hideItems(["source:movie:one"]); const second = library.addProfile("Deuxième");
  let applied;
  await library.switchProfile(second, { capture: () => ({ position: 42 }), apply: state => { applied = state; } });
  assert.deepEqual(applied, {}); assert.equal(library.allows("source:movie:one"), true); assert.equal(library.canUndo, false);
  library.saveLegacyState({ position: 99 });
  await library.switchProfile("principal", { apply: state => { applied = state; } });
  assert.deepEqual(applied, { position: 42 }); assert.equal(library.allows("source:movie:one"), false);
});

test("failed profile application restores the fresh captured state and leaves persisted profile unchanged", async () => {
  const storage = memory(), library = createPersonalLibrary({ storage, legacyState: { position: 10 } });
  const second = library.addProfile("Deuxième"), applied = [];
  await assert.rejects(library.switchProfile(second, { capture: () => ({ position: 88 }), apply: (state, profile) => {
    applied.push({ state, id: profile.id }); if (profile.id === second) throw new Error("unable to restore target");
  } }), /unable/);
  assert.equal(library.activeProfileID, "principal"); assert.deepEqual(applied.at(-1), { state: { position: 88 }, id: "principal" });
  assert.equal(JSON.parse(storage.values.get(PERSONAL_LIBRARY_KEY)).activeProfileID, "principal");
});

test("child profiles require a PIN, deny by default, and cannot escape through a direct switch", async () => {
  const library = createPersonalLibrary({ storage: memory() });
  assert.throws(() => library.addProfile("Enfant", true), /code parental/);
  await library.setParentalPIN("123456"); const child = library.addProfile("Enfant", true);
  library.setAllowedIDs(child, ["source:series:allowed", "source:movie:allowed"]);
  await library.switchProfile(child);
  assert.equal(library.canPlay("source:movie:unknown"), false);
  assert.equal(library.canPlay("source:episode:one", { seriesID: "source:series:allowed" }), true);
  assert.equal(library.canPlay("source:episode:one", { seriesID: "source:series:other" }), false);
  assert.throws(() => library.setAllowedIDs(child, ["source:movie:unknown"]), /Déverrouillez/);
  await assert.rejects(library.switchProfile("principal", { pin: "654321" }), /incorrect/);
  assert.equal(library.activeProfileID, child);
  await library.switchProfile("principal", { pin: "123456" }); assert.equal(library.activeProfileID, "principal");
});

test("parent PIN takes 4 to 12 digits, the same rule as the Apple clients", async () => {
  const library = createPersonalLibrary({ storage: memory() });
  await assert.rejects(library.setParentalPIN("123"), /4 à 12 chiffres/);
  await assert.rejects(library.setParentalPIN("1234567890123"), /4 à 12 chiffres/);
  await assert.rejects(library.setParentalPIN("12a4"), /4 à 12 chiffres/);
  await library.setParentalPIN("2580");
  assert.equal(await library.unlock("0852"), false);
  assert.equal(await library.unlock("2580"), true);
});

test("parent PIN retry delay persists across reloads", async () => {
  const storage = memory(); let time = 100000;
  const library = createPersonalLibrary({ storage, now: () => time }); await library.setParentalPIN("123456");
  for (let attempt = 0; attempt < 5; attempt++) assert.equal(await library.unlock("654321"), false);
  const reloaded = createPersonalLibrary({ storage, now: () => time });
  await assert.rejects(reloaded.unlock("123456"), /Trop d’essais/);
  time += 30001; assert.equal(await reloaded.unlock("123456"), true);
});

test("bulk hide is undoable and hidden categories remain scoped to their source", () => {
  const library = createPersonalLibrary({ storage: memory() });
  library.hideItems(["one", "two"]); assert.equal(library.allows("one"), false); assert.equal(library.allows("two"), false);
  assert.equal(library.undo(), true); assert.equal(library.allows("one"), true); assert.equal(library.allows("two"), true);
  library.hideGroup("sourceA", "Films"); assert.equal(library.allows("one", { group: "Films", sourceID: "sourceA" }), false);
  assert.equal(library.allows("two", { group: "Films", sourceID: "sourceB" }), true);
});

test("series follow counts only actually observed additions after a successful baseline", () => {
  const library = createPersonalLibrary({ storage: memory() }); library.followSeries("series", "source", "La série");
  assert.deepEqual(library.observeEpisodes("series", ["s1e1", "s1e2"]), []);
  assert.deepEqual(library.observeEpisodes("series", [], { successful: false }), []);
  assert.deepEqual(library.observeEpisodes("series", ["s1e1", "s1e2", "s1e3"]), ["s1e3"]);
  assert.deepEqual(library.activeProfile.followedSeries[0].newEpisodeIDs, ["s1e3"]);
  library.acknowledgeEpisodes("series", ["s1e3"]); assert.deepEqual(library.activeProfile.followedSeries[0].newEpisodeIDs, []);
});

test("catalogue changes do not invent removals on a failed refresh or first observation", () => {
  const library = createPersonalLibrary({ storage: memory() });
  assert.deepEqual(library.observeCatalogue("source", ["one", "two"]).addedIDs, []);
  assert.equal(library.observeCatalogue("source", [], { successful: false }), undefined);
  const changed = library.observeCatalogue("source", ["two", "three"]);
  assert.deepEqual(changed.addedIDs, ["three"]); assert.deepEqual(changed.removedIDs, ["one"]);
});

test("portable export includes explicit organisation and never includes raw migration data or PIN", async () => {
  const library = createPersonalLibrary({ storage: memory(), legacyState: { source: "https://provider.test/live/name/password/1.ts", secret: "keep-private" } });
  await library.setParentalPIN("123456"); library.createCollection("Saga", ["movie:two", "movie:one"]);
  const state = library.activeProfile.portableState;
  state.favoriteLists.push({ id: "favorites", name: "Favoris", kind: "movie", itemIDs: ["movie:one"], isDefault: true });
  state.history.push({ id: "movie:one", seconds: 42, duration: 3600, completed: false, updated: "2026-12-12T10:00:00Z" });
  library.setPortableState(state); const raw = library.exportBackup(), preview = previewPersonalBackup(raw);
  assert.equal(preview.summary.favorites, 1); assert.equal(preview.summary.history, 1);
  assert.deepEqual(preview.profiles[0].collections[0].itemIDs, ["movie:two", "movie:one"]);
  for (const secret of ["provider.test", "keep-private", "123456", "iterations", "salt"]) assert.equal(raw.includes(secret), false);
});

test("backup preview rejects unknown fields, prototype pollution, stream URLs, future schema and size overflow", () => {
  const bad = fixture(); bad.profiles[0].secret = "no";
  assert.throws(() => previewPersonalBackup(JSON.stringify(bad)), /champ non autorisé/);
  const polluted = JSON.stringify(fixture()).replace('"portableState":{', '"portableState":{"__proto__":{"polluted":true},');
  assert.throws(() => previewPersonalBackup(polluted), /champ non autorisé/); assert.equal({}.polluted, undefined);
  const address = fixture(); address.profiles[0].allowedIDs = ["https://provider.test/live/user/password/1.ts"];
  assert.throws(() => previewPersonalBackup(JSON.stringify(address)), /opaque/);
  const future = fixture(); future.schemaVersion = 2; assert.throws(() => previewPersonalBackup(JSON.stringify(future)), /version/);
  assert.throws(() => previewPersonalBackup(" ".repeat(MAX_BACKUP_BYTES + 1)), /2 Mio/);
});

test("backup preview rejects invalid timing, duplicate IDs and cycles in dock folders", () => {
  const bad = fixture(); bad.profiles[0].portableState.history = [{ id: "film", seconds: 120, duration: 60, completed: false, updated: "2026-12-12T10:00:00Z" }];
  assert.throws(() => previewPersonalBackup(JSON.stringify(bad)), /supérieure/);
  const duplicate = fixture(); duplicate.profiles[0].allowedIDs = ["film", "film"]; assert.throws(() => previewPersonalBackup(JSON.stringify(duplicate)), /double/);
  const cycle = fixture(); cycle.profiles[0].portableState.dockSections = [{ id: "a", name: "A", itemIDs: [], parentID: "b" }, { id: "b", name: "B", itemIDs: [], parentID: "a" }];
  assert.throws(() => previewPersonalBackup(JSON.stringify(cycle)), /cycle/);
});

test("import is additive with fresh profile IDs and requires parent lock for imported children", () => {
  const library = createPersonalLibrary({ storage: memory() }); library.createCollection("Existing", ["existing"]);
  const raw = JSON.stringify(fixture()); library.importBackup(raw); library.importBackup(raw);
  assert.equal(library.document.profiles.length, 3); assert.equal(library.activeProfile.collections[0].name, "Existing");
  assert.equal(new Set(library.document.profiles.map(p => p.id)).size, 3);
  const withChild = fixture(); withChild.profiles.push(createPersonalProfile("Enfant", true, "child"));
  assert.throws(() => library.importBackup(JSON.stringify(withChild)), /code parental/);
  assert.equal(library.document.profiles.length, 3);
});

test("custom poster URLs reject local or authenticated endpoints and embedded playback URLs", () => {
  assert.equal(publicArtworkURL("https://image.tmdb.org/t/p/w500/poster.jpg"), "https://image.tmdb.org/t/p/w500/poster.jpg");
  for (const value of ["http://127.0.0.1/poster.jpg", "http://machine.local/poster.jpg", "https://user:pass@image.example/poster.jpg", "https://image.example/poster.jpg?token=secret", "https://provider.example/live/user/password/1.jpg", "javascript:alert(1)"]) assert.throws(() => publicArtworkURL(value));
});

test("a device without the room for the second copy of its marks starts all the same", () => {
  const storage = memory(), write = storage.setItem;
  storage.setItem = (key, value) => { if (value.includes("movie:one")) throw new DOMException("full", "QuotaExceededError"); write(key, value); };
  const library = createPersonalLibrary({ storage, legacyState: { favoriteIDs: ["movie:one"] } });
  assert.deepEqual(library.legacyState(), {});
  assert.ok(storage.values.get(PERSONAL_LIBRARY_KEY));
});

test("a picture chosen by hand leaves the device only when it is one of TMDB", () => {
  const library = createPersonalLibrary({ storage: memory() });
  library.setOverride("movie:one", { artworkURL: "https://image.tmdb.org/t/p/w500/poster.jpg" });
  library.setOverride("movie:two", { title: "Deux", artworkURL: "https://images.example/u/account-key/poster.jpg" });
  library.setOverride("movie:three", { artworkURL: "https://images.example/u/account-key/poster.jpg" });
  const raw = library.exportBackup();
  assert.equal(raw.includes("account-key"), false);
  assert.deepEqual(JSON.parse(raw).profiles[0].overrides, [
    { id: "movie:one", artworkURL: "https://image.tmdb.org/t/p/w500/poster.jpg" }, { id: "movie:two", title: "Deux" }]);
  assert.equal(library.activeProfile.overrides.length, 3, "the profile keeps them");
});

test("une fenêtre antérieure au code parental ne peut pas le remplacer sans vérification", async () => {
  const storage = memory(), first = createPersonalLibrary({ storage }), stale = createPersonalLibrary({ storage });
  await first.setParentalPIN("1234");
  await assert.rejects(stale.setParentalPIN("2345"), /incorrect/);
  assert.equal(await first.unlock("1234"), true);
});

test("deux créations simultanées du code parental ne se remplacent pas", async () => {
  const storage = memory(), first = createPersonalLibrary({ storage }), second = createPersonalLibrary({ storage });
  const result = await Promise.allSettled([first.setParentalPIN("1234"), second.setParentalPIN("2345")]);
  assert.equal(result.filter(r => r.status === "fulfilled").length, 1);
  assert.equal(await first.unlock(result[0].status === "fulfilled" ? "1234" : "2345"), true);
});

test("un code changé pendant la restauration ne donne pas accès au profil adulte", async () => {
  const storage = memory(), library = createPersonalLibrary({ storage });
  await library.setParentalPIN("1234");
  const child = library.addProfile("Enfant", true);
  await library.switchProfile(child);
  const other = memory(), fresh = createPersonalLibrary({ storage: other });
  await fresh.setParentalPIN("2345");
  const key = PERSONAL_LIBRARY_KEY + ".parent-lock";
  await assert.rejects(library.switchProfile("principal", {
    pin: "1234", apply: () => storage.setItem(key, other.getItem(key)),
  }), /verrou parental/);
  assert.equal(library.activeProfileID, child);
});

test("un document présent mais vide ou corrompu ne devient jamais un profil adulte neuf", () => {
  for (const raw of ["", "false", "null", "0"]) {
    const storage = memory();
    storage.setItem(PERSONAL_LIBRARY_KEY, raw);
    assert.throws(() => createPersonalLibrary({ storage }));
    assert.equal(storage.getItem(PERSONAL_LIBRARY_KEY), raw);
  }
});

test("une copie locale modifiée ailleurs est conservée pendant un changement de profil", async () => {
  const storage = memory(), first = createPersonalLibrary({ storage });
  const secondID = first.addProfile("Autre");
  const second = createPersonalLibrary({ storage });
  first.saveLegacyState({ position: 99 });
  await second.switchProfile(secondID);
  const loaded = createPersonalLibrary({ storage });
  await loaded.switchProfile("principal");
  assert.deepEqual(loaded.legacyState(), { position: 99 });
});

test("le changement sans capture n’écrit pas une seconde copie si le stockage est plein", async () => {
  const storage = memory(), lib = createPersonalLibrary({ storage });
  const id = lib.addProfile("Autre");
  const write = storage.setItem;
  storage.setItem = (key, value) => {
    if (key.endsWith(".local")) throw new DOMException("full", "QuotaExceededError");
    write(key, value);
  };
  await lib.switchProfile(id);
  assert.equal(lib.activeProfileID, id);
});

test("une écriture concurrente pendant la capture annule le changement sans écraser la nouvelle position", async () => {
  const storage = memory(), first = createPersonalLibrary({ storage });
  const id = first.addProfile("Autre"), second = createPersonalLibrary({ storage });
  await assert.rejects(first.switchProfile(id, {
    capture: () => ({ position: 13 }), apply: () => second.saveLegacyState({ position: 25 }),
  }), /autre fenêtre/);
  assert.equal(first.activeProfileID, "principal");
  assert.deepEqual(first.legacyState(), { position: 25 });
});

test("deux fenêtres ne se relancent pas en observant les mêmes épisodes", t => {
  const storage = memory();
  const first = createPersonalLibrary({ storage, now: () => 1000 });
  first.followSeries("serie", "source", "Série", ["e1", "e2"]);
  const second = createPersonalLibrary({ storage, now: () => 2000 });
  const write = t.mock.method(storage, "setItem");
  assert.deepEqual(second.observeEpisodes("serie", ["e2", "e1"]), []);
  assert.equal(write.mock.callCount(), 0);
  assert.deepEqual(first.observeEpisodes("serie", ["e1", "e2", "e3"]), ["e3"]);
  assert.equal(write.mock.callCount(), 1);
  first.hideItems(["film"]);
  first.observeEpisodes("serie", ["e1", "e2", "e3"]);
  assert.equal(first.canUndo, true);
  assert.deepEqual(first.activeProfile.followedSeries[0].newEpisodeIDs, ["e3"]);
});

test("l’aperçu refuse les dates impossibles et les tableaux déguisés en codes", () => {
  const leap = fixture();
  leap.exportedAt = "2024-02-29T23:00:00-03:00";
  assert.equal(previewPersonalBackup(JSON.stringify(leap)).exportedAt, leap.exportedAt);
  for (const change of [
    data => { data.exportedAt = "2025-02-29T00:00:00Z"; },
    data => { data.profiles[0].portableState.audioPreferences.audioLanguage = ["fr"]; },
    data => { data.profiles[0].overrides.push({ id: "film", tmdbID: ["5"] }); },
  ]) {
    const data = fixture();
    change(data);
    assert.throws(() => previewPersonalBackup(JSON.stringify(data)));
  }
});

test("une modification de profil pendant l’ouverture de la fenêtre ne peut pas être écrasée", () => {
  const storage = memory(), first = createPersonalLibrary({ storage });
  const read = storage.getItem;
  let changed = false;
  storage.getItem = key => {
    const bytes = read(key);
    if (!changed && key === PERSONAL_LIBRARY_KEY) {
      changed = true;
      first.hideItems(["movie-hidden"]);
    }
    return bytes;
  };
  const stale = createPersonalLibrary({ storage });
  assert.throws(() => stale.hideItems(["another"]), /autre fenêtre/);
  assert.deepEqual(first.activeProfile.hiddenIDs, ["movie-hidden"]);
  assert.deepEqual(createPersonalLibrary({ storage }).activeProfile.hiddenIDs, ["movie-hidden"]);
});

test("une capture inchangée n’écrit pas le profil et ne consomme pas son annulation", () => {
  const storage = memory(), library = createPersonalLibrary({ storage });
  library.hideItems(["film"]);
  const snapshot = library.activeProfile.portableState;
  storage.setItem = () => { throw new DOMException("Plein", "QuotaExceededError"); };
  assert.deepEqual(library.setPortableState(snapshot), library.activeProfile);
  assert.equal(library.canUndo, true);
  storage.values.set(PERSONAL_LIBRARY_KEY, "{}");
  assert.throws(() => library.setPortableState(snapshot), /autre fenêtre/);
});

test("l’indentation ne prive pas un grand historique d’une sauvegarde sous les 2 Mio", () => {
  const library = createPersonalLibrary({ storage: memory() });
  const state = library.activeProfile.portableState;
  state.history = Array.from({ length: 9500 }, (_, i) => ({
    id: "00000000-0000-4000-8000-000000000001:movie-" + i, seconds: 180, duration: 7200,
    completed: false, updated: "2026-01-02T10:00:00Z",
  }));
  library.setPortableState(state);
  const bytes = library.exportBackup();
  assert.ok(new TextEncoder().encode(bytes).length < MAX_BACKUP_BYTES);
  const preview = previewPersonalBackup(bytes);
  assert.equal(preview.summary.history, state.history.length);
  assert.deepEqual(preview.profiles[0].portableState.history.at(-1), state.history.at(-1));
});

test("un déverrouillage tardif ne bénéficie ni au profil suivant ni au panneau quitté", async () => {
  const library = createPersonalLibrary({ storage: memory() });
  await library.setParentalPIN("1234");
  const second = library.addProfile("Autre");
  const delayed = library.unlock("1234");
  await library.switchProfile(second);
  assert.equal(await delayed, false);
  assert.equal(library.managementUnlocked, false);
  let open = true;
  const closed = library.unlock("1234", () => open);
  open = false;
  assert.equal(await closed, false);
  assert.equal(library.managementUnlocked, false);
  const locked = library.unlock("1234");
  library.lock();
  assert.equal(await locked, false);
  assert.equal(library.managementUnlocked, false);
});

test("l’état du panneau tient compte du code créé ou modifié dans une autre fenêtre", async () => {
  const storage = memory(), first = createPersonalLibrary({ storage }), stale = createPersonalLibrary({ storage });
  await first.setParentalPIN("1234");
  assert.ok(stale.hasParentalPIN);
  assert.equal(stale.managementUnlocked, false);
  assert.ok(await stale.unlock("1234"));
  await first.setParentalPIN("5678", "1234");
  assert.equal(stale.managementUnlocked, false);
});

test("ni l’import ni Annuler ne peuvent se perdre au milieu d’un changement de profil", async () => {
  const storage = memory(), library = createPersonalLibrary({ storage });
  const second = library.addProfile("Autre");
  library.hideItems(["film"]);
  const backup = JSON.stringify(fixture());
  let finish;
  const switching = library.switchProfile(second, { apply: () => new Promise(resolve => { finish = resolve; }) });
  assert.throws(() => library.importBackup(backup), /changement de profil/);
  assert.throws(() => library.undo(), /changement de profil/);
  finish();
  await switching;
  library.importBackup(backup);
  const reloaded = createPersonalLibrary({ storage });
  assert.equal(reloaded.activeProfileID, second);
  assert.equal(reloaded.document.profiles.length, 3);
  assert.deepEqual(reloaded.document.profiles[0].hiddenIDs, ["film"]);
});
