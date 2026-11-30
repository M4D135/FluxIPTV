import test from "node:test";
import assert from "node:assert/strict";
import { dockSlotCount } from "../../web/dock-sections.mjs";

test("la loupe réserve la place des voisines avant de choisir les icônes visibles", () => {
  assert.equal(dockSlotCount(600, 60, 4, 20, 0), 9);
  assert.equal(dockSlotCount(600, 60, 4, 20, 1), 7);
  assert.equal(dockSlotCount(470, 60, 4, 20, 1), 4);
});

test("le dock garde une entrée Autres quand les commandes latérales prennent toute la place", () => {
  assert.equal(dockSlotCount(0, 60, 4, 20, 1), 1);
  assert.equal(dockSlotCount(26, 60, 4, 20, 1), 1);
});
