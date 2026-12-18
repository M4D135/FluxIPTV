import test from "node:test";
import assert from "node:assert/strict";
import { autoCount, autoPlace, autoShelf, autoShelves, createFolder, descendants, foldSection, folderIcon, folderIcons, keysUnder, moveOn, moveSection, pathTo,
  removeSection, renameSection, sectionOf, stackID, stackOf, treeOf, whole } from "../../web/windows-shelves.mjs";
import { coloursOf, scoped, shadeOf } from "../../web/windows-colours.mjs";
import { capturePortable, restorePortable } from "../../web/personal-backup.mjs";

const folder = (id, parentID, keys = [], name = id) => ({ id, name, folder: true, keys, ...(parentID ? { parentID } : {}) });
const shelf = () => [{ id: "shortcuts", name: "Raccourcis", folder: false, keys: ["a"] }, folder("films", null, ["b"]), folder("action", "films", ["c", "b"]), folder("enfants", null, ["d"])];

test("les dossiers du dock s'emboîtent comme sur le Mac", () => {
  const sections = shelf();
  assert.deepEqual(treeOf(sections).map(({ section, depth }) => section.id + depth), ["shortcuts0", "films0", "action1", "enfants0"]);
  assert.deepEqual(keysUnder(sections, "films"), ["b", "c"]);
  assert.deepEqual(pathTo(sections, "action").map(section => section.name), ["films", "action"]);
  const moved = moveSection(sections, "enfants", "action");
  assert.equal(sectionOf(moved, "enfants").parentID, "action");
  assert.deepEqual(descendants(moved, "films").map(section => section.id), ["action", "enfants"]);
  assert.equal(moveSection(moved, "films", "enfants"), null, "jamais dans un des siens");
  const back = moveSection(moved, "enfants", "");
  assert.ok(!("parentID" in sectionOf(back, "enfants")));
  assert.deepEqual(sections, shelf(), "rien n'est changé sur place");
});

test("quatre niveaux de dossiers, pas cinq", () => {
  let sections = shelf();
  for (const [id, parent] of [["un", "action"], ["deux", "un"]]) sections = createFolder(sections, id, id, parent);
  assert.equal(pathTo(sections, "deux").length, 4);
  assert.equal(createFolder(sections, "trois", "trois", "deux"), null);
  assert.equal(moveSection(sections, "enfants", "deux"), null);
});

test("ranger ailleurs passe par chaque place possible puis revient dans le dock", () => {
  const seen = [];
  let sections = shelf();
  for (let n = 0; n < 3; n++) { sections = moveOn(sections, "enfants"); seen.push(sectionOf(sections, "enfants").parentID || "dock"); }
  assert.deepEqual(seen, ["films", "action", "dock"]);
  assert.equal(moveOn([shelf()[0], folder("seul")], "seul"), null);
});

test("un nom est unique parmi ses voisins seulement", () => {
  const sections = shelf();
  assert.equal(createFolder(sections, "x", "FILMS", ""), null);
  assert.equal(createFolder(sections, "x", "a/b", ""), null);
  assert.ok(createFolder(sections, "x", "films", "enfants"));
  assert.equal(renameSection(sections, "enfants", "Films"), null);
  assert.equal(sectionOf(renameSection(sections, "enfants", " Petits "), "enfants").name, "Petits");
});

test("un dossier déplié rend ses sous-dossiers au dock ; supprimé, il les emporte", () => {
  const open = foldSection(shelf(), "films", false);
  assert.equal(sectionOf(open, "films").folder, false);
  assert.ok(!("parentID" in sectionOf(open, "action")));
  assert.equal(foldSection(shelf(), "action", false), null);
  assert.deepEqual(removeSection(shelf(), "films").map(section => section.id), ["shortcuts", "enfants"]);
  assert.equal(removeSection(shelf(), "shortcuts"), null);
});

test("un dossier sans parent ou en boucle revient dans le dock", () => {
  const sections = whole([shelf()[0], folder("perdu", "absent"), folder("x", "y"), folder("y", "x")]);
  // Of two that hold each other, the first returns to the bar and keeps the second.
  assert.deepEqual(sections.filter(section => section.parentID).map(section => section.id), ["y"]);
  assert.ok(sections.slice(1).every(section => section.folder));
  assert.deepEqual(whole(shelf()), shelf());
});

test("les icônes de dossier portent les noms du Mac, et celles de la 0.9.83 restent lues", () => {
  assert.equal(folderIcons.length, 26);
  assert.equal(folderIcon("pawprint.fill")[1], "paw");
  assert.equal(folderIcon("paw")[0], "pawprint.fill");
  assert.equal(folderIcon("folder"), undefined);
  assert.equal(folderIcon(undefined), undefined);
});

test("les bibliothèques automatiques gardent les défauts du Mac", () => {
  assert.equal(autoCount({}), 15);
  assert.equal(autoCount({ autoCount: "7" }), 15);
  assert.equal(autoPlace({}, autoShelves[0]), "lists");
  assert.equal(autoPlace({ auto_watchedFilms: "dock" }, autoShelf("auto:watchedFilms")), "dock");
  assert.deepEqual(stackOf(stackID("movie", "Soir: à voir")), { kind: "movie", name: "Soir: à voir" });
});

test("l'apparence suit les valeurs du Mac", () => {
  assert.deepEqual(scoped("neon", "everywhere"), { dock: "neon", windows: "neon" });
  assert.deepEqual(scoped("neon", "dock"), { dock: "neon", windows: "glass" });
  assert.deepEqual(scoped("neon", "windows"), { dock: "glass", windows: "neon" });
  assert.deepEqual(scoped("floating", "everywhere"), { dock: "floating", windows: "glass" });
  assert.deepEqual(coloursOf({ colours_movie: "absent" }, "movie")[2], [.08, .86, .96]);
  assert.equal(shadeOf("none").side(1), 0);
  assert.ok(Math.abs(shadeOf("strong").side(1) - .62) < 1e-9);
  // White text stays readable on a picture all white, even at the lightest level.
  assert.ok(Math.abs(shadeOf("light").side(1) - .5) < 1e-9);
  assert.ok(shadeOf("light").side(.2) < shadeOf("medium").side(.2));
});

test("une sauvegarde rend aux dossiers leur icône et leur place, même celles de la 0.9.83", async () => {
  const sections = [shelf()[0], { ...folder("films", null, ["b"]), symbol: "star" }, { ...folder("action", "films", ["c"]), symbol: "film.fill" }, folder("nu", null)];
  const state = capturePortable({ favorites: {}, sections, viewed: {}, progress: {}, keyRef: key => key, kindFor: () => "movie" });
  assert.deepEqual(state.dockSections.map(section => section.symbol), ["star", "star.fill", "film.fill", "folder"]);
  const back = (await restorePortable(state, async key => key)).sections;
  assert.deepEqual(back.map(section => [section.id, section.folder, folderIcon(section.symbol)?.[1], section.parentID]),
    [["shortcuts", false, undefined, undefined], ["films", true, "star", undefined], ["action", true, "movie", "films"], ["nu", true, undefined, undefined]]);
});
