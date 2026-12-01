import test from "node:test";
import assert from "node:assert/strict";
import {catalogNeighbour, visibleCatalogIndices} from "../../web/continuous-grid.mjs";

test("les anciennes limites 84/100 se traversent dans la même colonne ou ligne, dans les deux sens", () => {
  for (const count of [85,101,257,10000]) for (const lanes of [2,3,5,7,9]) {
    for (let index = lanes; index < count - lanes; index++) {
      const down = catalogNeighbour(index, count, lanes, "vertical", "ArrowDown");
      assert.equal(down, index + lanes);
      assert.equal(down % lanes, index % lanes);
      assert.equal(catalogNeighbour(down, count, lanes, "vertical", "ArrowUp"), index);
      const right = catalogNeighbour(index, count, lanes, "horizontal", "ArrowRight");
      assert.equal(right, index + lanes);
      assert.equal(right % lanes, index % lanes);
      assert.equal(catalogNeighbour(right, count, lanes, "horizontal", "ArrowLeft"), index);
    }
  }
});

test("les bords ne rebouclent pas et les dernières bandes incomplètes conservent la ligne", () => {
  assert.equal(catalogNeighbour(6, 100, 7, "vertical", "ArrowRight"), null);
  assert.equal(catalogNeighbour(7, 100, 7, "vertical", "ArrowLeft"), null);
  assert.equal(catalogNeighbour(99, 100, 7, "vertical", "ArrowRight"), null);
  assert.equal(catalogNeighbour(95, 100, 7, "vertical", "ArrowDown"), null);
  assert.equal(catalogNeighbour(2, 101, 3, "horizontal", "ArrowDown"), null);
  assert.equal(catalogNeighbour(3, 101, 3, "horizontal", "ArrowUp"), null);
  assert.equal(catalogNeighbour(98, 101, 3, "horizontal", "ArrowRight"), null);
  assert.equal(catalogNeighbour(7, 0, 7, "vertical", "Home"), null);
});

test("Accueil/Fin atteignent le catalogue complet et le clavier RTL suit les colonnes affichées", () => {
  assert.equal(catalogNeighbour(24, 10000, 7, "vertical", "Home"), 0);
  assert.equal(catalogNeighbour(24, 10000, 7, "vertical", "End"), 9999);
  assert.equal(catalogNeighbour(42, 10000, 3, "horizontal", "ArrowLeft", true), 45);
  assert.equal(catalogNeighbour(42, 10000, 3, "horizontal", "ArrowRight", true), 39);
  assert.equal(catalogNeighbour(1, 10000, 7, "vertical", "ArrowLeft", true), 2);
});

test("la fenêtre reste bornée pour un million de titres, même avec un focus hors écran", () => {
  for (const axisSize of [200,550,1200]) for (const lanes of [1,3,7,9]) {
    const args = {count:1000000, lanes, stride:180, viewport:axisSize, offset:7000000, retained:[0,999999]};
    const indices = visibleCatalogIndices(args);
    assert(indices.length <= (Math.ceil(axisSize / 180) + 5) * lanes + 2);
    assert.equal(new Set(indices).size, indices.length);
    assert(indices.every(i => i >= 0 && i < args.count));
    assert(indices.includes(0)); assert(indices.includes(999999));
  }
  assert.deepEqual(visibleCatalogIndices({count:0, lanes:7,stride:200,viewport:600,offset:0}), []);
});
