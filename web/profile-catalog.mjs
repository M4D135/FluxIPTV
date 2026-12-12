import { buildCatalogVersionsAsync, chooseVersion } from "./catalog-versions.mjs";
import { naturalKey, compareNaturalKeys } from "./catalog-discovery.mjs";
import { normalized } from "./desktop.mjs";

export function itemReference(scope, id) { return scope + ":" + id; }

export async function projectCatalogue(raw, scope, library, ledger, pause, signal) {
  const hidden = new Set(library.activeProfile.hiddenIDs);
  const saved = new Map(ledger || []), permitted = [];
  const ref = id => itemReference(scope, id);
  for (let at = 0; at < raw.length; at++) {
    if (at && at % 512 === 0) { await pause(); if (signal.aborted) throw new DOMException("Aborted", "AbortError"); }
    const item = raw[at];
    if (library.allows(ref(item.id), { sourceID: scope, group: item.group })) permitted.push(item);
  }
  const versions = await buildCatalogVersionsAsync(permitted, { sourceID: scope }, pause, signal);
  const retained = new Map(saved), byWork = new Map(), rows = [], byKind = {live: [], movie: [], series: []};
  const byID = new Map(), searchKeys = new WeakMap(), sortKeys = new WeakMap(), workIDs = new Map();
  for (const [id, work] of saved) if (!byWork.has(work)) byWork.set(work, id);
  for (let at = 0; at < permitted.length; at++) {
    if (at && at % 512 === 0) { await pause(); if (signal.aborted) throw new DOMException("Aborted", "AbortError"); }
    const rawItem = permitted[at], id = rawItem.id, work = versions.key(id);
    // Persist only identities which have actually had variants, including retired variants.
    if (work && (versions.groups.has(versions.representativeID(id)) || byWork.has(work))) {
      if (!byWork.has(work)) byWork.set(work, versions.representativeID(id));
      retained.set(byWork.get(work), work); retained.set(id, work);
      workIDs.set(id, byWork.get(work));
    }
    const stable = workIDs.get(id) || id;
    if (hidden.has(ref(stable))) continue;
    const item = library.corrected(rawItem, ref(stable));
    byID.set(id, item); rows.push(item); byKind[item.kind]?.push(item);
  }
  const currentWorks = new Map();
  for (const [id, stable] of workIDs) if (byID.has(id)) currentWorks.set(stable, byID.get(versions.representativeID(id)) || byID.get(id));
  function sortKey(item) {
    let key=sortKeys.get(item);
    if (!key) { key=naturalKey(item.title); sortKeys.set(item,key); }
    return key;
  }
  function collapse(list) {
    if (!workIDs.size) return list;
    const used = new Set();
    return list.filter(item => { const key = workIDs.get(item.id) || item.id; if (used.has(key)) return false; used.add(key); return true; });
  }
  return {
    scope, versions, rows, byKind, byID, ledger: [...retained], workIDs, currentWorks, collapse,
    resolve(id) { return byID.get(id) || currentWorks.get(id) || currentWorks.get(byWork.get(retained.get(id))); },
    stableID(id) { return workIDs.get(id) || id; },
    choose(item, prefs) { const choice = chooseVersion(item, versions, prefs); return byID.get(choice?.id) || item; },
    searchKey(item) { if (!searchKeys.has(item)) searchKeys.set(item, normalized(item.title + " " + (item.group || ""))); return searchKeys.get(item); },
    compare(a,b) { return compareNaturalKeys(sortKey(a),sortKey(b)); },
  };
}
