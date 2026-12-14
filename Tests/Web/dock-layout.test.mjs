import test from "node:test";
import assert from "node:assert/strict";
import { dockFit, dockSlotCount, folderFanActions, keptEntry, restEntry } from "../../web/dock-sections.mjs";

test("la loupe réserve la place des voisines avant de choisir les icônes visibles", () => {
  assert.equal(dockSlotCount(600, 60, 4, 20, 0), 9);
  assert.equal(dockSlotCount(600, 60, 4, 20, 1), 7);
  assert.equal(dockSlotCount(470, 60, 4, 20, 1), 4);
});

test("le dock garde une entrée Autres quand les commandes latérales prennent toute la place", () => {
  assert.equal(dockSlotCount(0, 60, 4, 20, 1), 1);
  assert.equal(dockSlotCount(26, 60, 4, 20, 1), 1);
});

test("les icônes se resserrent juste assez pour tenir, jusqu'aux deux tiers de leur taille", () => {
  const slots = size => dockSlotCount(1690, 142 * size, 16 * size, 74, .558);
  assert.equal(slots(1), 9);
  // Ce qui tient déjà garde sa taille.
  assert.equal(dockFit(9, slots), 1);
  const size = dockFit(12, slots);
  assert.ok(size < 1 && size > .66 && slots(size) >= 12 && slots(size + .04) < 12, String(size));
  // Trop nombreuses, elles gardent la plus petite taille, et le reste va dans « Autres ».
  assert.equal(dockFit(40, slots), .66);
  assert.ok(slots(.66) < 40);
});

test("le haut de l'éventail d'un dossier mène aux Favoris, plus « Gérer le dossier »", () => {
  const items = new Map([
    ["k1", { title: "Film 1", art: null, kind: "movie" }],
    ["k2", { title: "Une chaîne", art: "x", kind: "live" }],
  ]);
  const section = { id: "f1", name: "Soirée", folder: true, keys: ["k1", "k2", "k3"] };
  let opened = null;
  const actions = folderFanActions(section, items, () => {}, () => {}, (s) => { opened = s; });
  assert.equal(actions.length, 3);
  assert.deepEqual(actions.slice(0, 2).map((action) => action.label), ["Film 1", "Une chaîne"]);
  assert.equal(actions[2].label, "Voir dans Favoris");
  assert.equal(actions[2].icon, "star");
  assert.ok(!actions.some((action) => action.label.includes("Gérer")));
  actions[2].run();
  assert.equal(opened, section);
});

test("un dossier vide ouvre quand même ses Favoris", () => {
  const section = { id: "f2", name: "Vide", folder: true, keys: [] };
  let opened = null;
  const actions = folderFanActions(section, new Map(), () => {}, () => {}, (s) => { opened = s; });
  assert.equal(actions.length, 1);
  assert.equal(actions[0].label, "Voir dans Favoris");
  actions[0].run();
  assert.equal(opened, section);
});

test("chaque icône gardée dit ce que l'accueil montre au-dessus d'elle", () => {
  const items = new Map([["f1", { id: "a", kind: "movie" }], ["c1", { id: "b", kind: "live" }], ["s1", { id: "c", kind: "series" }]]);
  const activity = { id: "activity", folder: false, keys: ["f1", "c1", "s1"], resume: { key: "f1", progress: 0.4 } };
  assert.deepEqual(activity.keys.map(key => keptEntry(activity, key, items).place), ["resume", "recents-live", "recents-series"]);
  assert.equal(keptEntry(activity, "f1", items).progress, 0.4);
  assert.equal(keptEntry(activity, "c1", items).items, undefined);
  // Un raccourci montre ceux de sa section ; un dossier, tout ce qu'il garde et qui est encore dans la liste.
  const shortcuts = { id: "shortcuts", name: "Raccourcis", folder: false, keys: ["c1", "f1"] };
  assert.deepEqual(keptEntry(shortcuts, "f1", items).items.map(item => item.id), ["b", "a"]);
  assert.equal(keptEntry(shortcuts, "f1", items).item.id, "a");
  const folder = { id: "soir", name: "Soirée", folder: true, keys: ["s1", "disparu", "f1"] };
  const kept = keptEntry(folder, "", items);
  assert.deepEqual([kept.place, kept.name, kept.items.map(item => item.id)], ["folder-soir", "Soirée", ["c", "a"]]);
  // « Autres » : les titres qui n'ont pas trouvé de place, puis les dossiers.
  const rest = restEntry([{ label: "TV" }, { kept: keptEntry(activity, "c1", items) }, { kept }]);
  assert.deepEqual([rest.place, rest.count, rest.items.map(item => item.id), rest.inside.map(one => one.name)], ["more", 3, ["b"], ["Soirée"]]);
});
