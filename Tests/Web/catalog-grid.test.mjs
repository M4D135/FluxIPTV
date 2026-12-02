import test from "node:test";
import assert from "node:assert/strict";
import { gridNeighbor } from "../../web/catalog-grid.mjs";

test("vertical catalogues cross former pages in both directions in the same column", () => {
  for (const boundary of [84, 100, 1000]) {
    const current = boundary - 1;
    assert.equal(gridNeighbor(current, 12013, 7, false, "ArrowDown"), current + 7);
    assert.equal(gridNeighbor(current + 7, 12013, 7, false, "ArrowUp"), current);
  }
  assert.equal(gridNeighbor(6, 25, 7, false, "ArrowRight"), -1);
  assert.equal(gridNeighbor(7, 25, 7, false, "ArrowLeft"), -1);
  assert.equal(gridNeighbor(24, 25, 7, false, "ArrowDown"), -1);
});

test("horizontal catalogues keep the row, reflect RTL and use the whole list for Home and End", () => {
  for (const current of [1, 83, 99, 1501]) {
    assert.equal(gridNeighbor(current, 12013, 3, true, "ArrowRight"), current + 3);
    assert.equal(gridNeighbor(current + 3, 12013, 3, true, "ArrowLeft"), current);
    assert.equal(gridNeighbor(current, 12013, 3, true, "ArrowLeft", true), current + 3);
  }
  assert.equal(gridNeighbor(83, 210, 3, true, "ArrowDown"), -1);
  assert.equal(gridNeighbor(83, 210, 3, true, "ArrowUp"), 82);
  assert.equal(gridNeighbor(5, 6, 2, true, "ArrowRight"), -1);
  assert.equal(gridNeighbor(99, 12013, 3, true, "End"), 12012);
  assert.equal(gridNeighbor(12012, 12013, 3, true, "Home"), 0);
});
