import test from "node:test";
import assert from "node:assert/strict";
import { recordObservation, acknowledgeObservation, saveAliases } from "../../web/catalog-observations.mjs";

function storage(t) {
  const values = new Map(), writes = [];
  globalThis.indexedDB = { open() {
    const open = {};
    queueMicrotask(() => {
      open.result = { close() {}, transaction() {
        const tx = { objectStore: () => ({
          get(key) {
            const read = { result: structuredClone(values.get(key)) };
            queueMicrotask(() => { read.onsuccess(); tx.oncomplete(); });
            return read;
          },
          put(value, key) { values.set(key, value); writes.push(key); },
        }) };
        return tx;
      } };
      open.onsuccess();
    });
    return open;
  } };
  t.after(() => { delete globalThis.indexedDB; });
  return writes;
}

test("un relevé identique n’est pas réécrit et le bilan attend son acquittement", async t => {
  const writes = storage(t);
  await recordObservation("catalog", ["1", "2"]);
  const changed = await recordObservation("catalog", ["2", "3"]);
  assert.deepEqual(await recordObservation("catalog", ["3", "2"]), changed);
  await recordObservation("catalog", []);
  assert.equal(writes.length, 2);
  assert.deepEqual((await acknowledgeObservation("catalog")).added, []);
  await acknowledgeObservation("catalog");
  assert.equal(writes.length, 3);
});

test("l’index des versions n’est réécrit que si une association change", async t => {
  const writes = storage(t);
  await saveAliases("aliases", [["a", "1"], ["b", "1"]]);
  await saveAliases("aliases", [["b", "1"]]);
  assert.equal(writes.length, 1);
  assert.deepEqual(await saveAliases("aliases", [["c", "1"]]), [["a", "1"], ["b", "1"], ["c", "1"]]);
  assert.equal(writes.length, 2);
});

test("une projection en retard ne réattribue pas le numéro déjà associé par une autre fenêtre", async t => {
  const writes = storage(t);
  const recent = [["movie-1", "oeuvre-initiale"], ["movie-3", "oeuvre-initiale"]];
  await saveAliases("aliases", recent);
  const stale = await saveAliases("aliases", [["movie-1", "autre"]]);
  assert.deepEqual(stale, recent);
  assert.equal(writes.length, 1);
  assert.deepEqual(await saveAliases("aliases", [["revision-2", "autre"]]), [...recent, ["revision-2", "autre"]]);
});
