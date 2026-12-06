import test from "node:test";
import assert from "node:assert/strict";
import { dockSlotCount, folderFanActions } from "../../web/dock-sections.mjs";

test("la loupe réserve la place des voisines avant de choisir les icônes visibles", () => {
  assert.equal(dockSlotCount(600, 60, 4, 20, 0), 9);
  assert.equal(dockSlotCount(600, 60, 4, 20, 1), 7);
  assert.equal(dockSlotCount(470, 60, 4, 20, 1), 4);
});

test("le dock garde une entrée Autres quand les commandes latérales prennent toute la place", () => {
  assert.equal(dockSlotCount(0, 60, 4, 20, 1), 1);
  assert.equal(dockSlotCount(26, 60, 4, 20, 1), 1);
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
