import { openDatabase } from "./saved-source.mjs";

// Device-only, source-scoped records. IndexedDB avoids the synchronous localStorage quota
// for full provider inventories. Each read/modify/write runs in a single transaction.
async function update(key, transform) {
  if (!globalThis.indexedDB) return;
  const db = await openDatabase("dockiptv.catalog-observations", "records");
  try {
    return await new Promise((resolve, reject) => {
      const tx = db.transaction("records", transform ? "readwrite" : "readonly"), store = tx.objectStore("records");
      const read = store.get(key); let result;
      read.onsuccess = () => {
        try {
          const previous = read.result;
          result = transform ? transform(previous) : previous;
          if (result !== previous) store.put(result, key);
        } catch (error) { reject(error); }
      };
      tx.oncomplete = () => resolve(result);
      tx.onabort = tx.onerror = () => reject(tx.error);
    });
  } finally { db.close(); }
}
export const readObservation = key => update(key);
export const saveAliases = (key, rows) => update(key, old => {
  const aliases = new Map(old);
  let changed = false;
  for (const [id, work] of rows) {
    // Reassigned streams get revision IDs. A stale window cannot rebind the original.
    if (aliases.has(id)) continue;
    aliases.set(id, work);
    changed = true;
  }
  return changed ? [...aliases] : old;
});
export function catalogueDelta(previous, ids) {
  if (!ids?.length) return previous;
  // Most refreshes keep exactly the same order. Preserve any unread
  // report and avoid allocating two sets for the entire catalogue.
  if (Array.isArray(ids) && Array.isArray(previous?.ids) && ids.length === previous.ids.length &&
      ids.every((id,index) => id === previous.ids[index])) return previous;
  const next = new Set(ids), before = new Set(previous?.ids || []);
  const added = [], removed = [];
  if (previous) {
    for (const id of next) if (!before.has(id)) added.push(id);
    for (const id of before) if (!next.has(id)) removed.push(id);
  }
  if (previous && !added.length && !removed.length) return previous;
  return { ids: [...next], added, removed, observed: Date.now() };
}
export const recordObservation = (key, ids) => update(key, before => catalogueDelta(before, ids));
export const acknowledgeObservation = key => update(key, previous =>
  previous?.added?.length || previous?.removed?.length ? { ...previous, added: [], removed: [] } : previous);
