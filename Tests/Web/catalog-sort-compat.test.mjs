import test from "node:test";
import assert from "node:assert/strict";

test("une WebView à tri instable conserve l’ordre des ex æquo dans chaque tranche", async t => {
  const native = Array.prototype.sort;
  t.after(() => { Array.prototype.sort = native; });
  Array.prototype.sort = function (compare) {
    if (compare && this.length > 10) this.reverse();
    return native.call(this, compare);
  };
  const { sortedCatalogRows } = await import("../../web/profile-catalog.mjs");
  const { filterCatalog } = await import("../../web/catalog-discovery.mjs");
  const rows = Array.from({ length: 2400 }, (_, id) => ({ id, added: id % 4 }));
  const expected = native.call([...rows], (a, b) => b.added - a.added);
  const recent = await sortedCatalogRows(rows, (a, b) => b.added - a.added, async () => {}, () => true);
  const keyed = await sortedCatalogRows(rows, (a, b) => b - a, async () => {}, () => true, row => row.added);
  const filtered = filterCatalog(rows, {}, { order: "recent" });
  for (const result of [recent, keyed, filtered]) {
    assert.equal(result.length, rows.length);
    assert.equal(result.findIndex((item, index) => item !== expected[index]), -1);
  }
  assert.equal(rows.findIndex((item, index) => item.id !== index), -1);
});
