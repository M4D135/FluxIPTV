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

test("un dessin tardif attend la fermeture d’Autres puis du dossier ouvert depuis Autres", async () => {
  const { deferDockUpdate } = await import("../../web/dock-sections.mjs");
  const more = new EventTarget(), folder = new EventTarget();
  let current = more, paints = 0;
  const page = { querySelector: () => current };
  const redraw = () => { paints++; };
  assert.equal(deferDockUpdate(redraw, page), true);
  current = folder;
  more.dispatchEvent(new Event("close"));
  assert.equal(paints, 0);
  current = null;
  folder.dispatchEvent(new Event("close"));
  assert.equal(paints, 1);
  folder.dispatchEvent(new Event("close"));
  assert.equal(deferDockUpdate(redraw, page), false);
  assert.equal(paints, 1);
});

test("le dock masqué rappelé par une touche se parcourt en bas, même après un dock latéral", async t => {
  const { dockSide } = await import("../../web/dock-sections.mjs");
  const body = {matches: () => false, dataset: {dock: "off", dockPosition: "leading"}};
  globalThis.document = {body};
  t.after(() => { delete globalThis.document; });
  assert.equal(dockSide(), "bottom");
  body.dataset.dock = "on";
  assert.equal(dockSide(), "leading");
});

test("les raccourcis d’une section partagent la même liste de titres", async t => {
  const {renderSections} = await import("../../web/dock-sections.mjs");
  const count = 500, keys = Array.from({length:count}, (_, i) => String(i));
  let reads = 0;
  const items = new Map(keys.map(id => [id, {id, title:id, kind:"movie"}]));
  items.get = key => { reads++; return Map.prototype.get.call(items, key); };
  const page = {body:{matches:()=>false, dataset:{}}, documentElement:{}, querySelectorAll:()=>[]};
  const win = new EventTarget();
  class Observer { observe() {} disconnect() {} }
  Object.assign(globalThis, {document:page, window:win, ResizeObserver:Observer, MutationObserver:Observer});
  t.after(() => {
    for (const name of ["document","window","ResizeObserver","MutationObserver"]) delete globalThis[name];
  });
  const dock = {style:{removeProperty() {}}, classList:{toggle() {}}, getBoundingClientRect:()=>({width:0})};
  const dispose = renderSections(dock, [], [{id:"shortcuts",keys}], items);
  dispose();
  assert.ok(reads <= count * 3, reads + " lectures pour " + count + " raccourcis");
});
