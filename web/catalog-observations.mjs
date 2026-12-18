// Device-only, source-scoped records. IndexedDB avoids the synchronous localStorage quota
// for full provider inventories. Each read/modify/write runs in a single transaction.
async function update(key, transform) {
  if (!globalThis.indexedDB) return;
  const db = await new Promise((resolve, reject) => {
    const open = indexedDB.open("dockiptv.catalog-observations", 1);
    open.onupgradeneeded = () => open.result.createObjectStore("records");
    open.onerror = () => reject(open.error);
    open.onsuccess = () => resolve(open.result);
  });
  try {
    return await new Promise((resolve, reject) => {
      const tx = db.transaction("records", transform ? "readwrite" : "readonly"), store = tx.objectStore("records");
      const read = store.get(key); let result;
      read.onsuccess = () => { result = read.result; if (transform) { result = transform(result); if (result !== read.result) store.put(result, key); } };
      tx.oncomplete = () => resolve(result);
      tx.onabort = tx.onerror = () => reject(tx.error);
    });
  } finally { db.close(); }
}
export const readObservation = key => update(key);
export const saveAliases = (key, rows) => update(key, old => [...new Map([...(old || []), ...rows])]);
export function catalogueDelta(previous, ids) {
  if (!ids?.length) return previous;
  const next = new Set(ids), before = new Set(previous?.ids || []);
  const added = previous ? [...next].filter(id => !before.has(id)) : [], removed = previous ? [...before].filter(id => !next.has(id)) : [];
  if (previous && !added.length && !removed.length) return previous;
  return { ids: [...next], added, removed, observed: Date.now() };
}
export const recordObservation = (key, ids) => update(key, before => catalogueDelta(before, ids));
export const acknowledgeObservation = key => update(key, previous => previous && ({...previous, added: [], removed: []}));
