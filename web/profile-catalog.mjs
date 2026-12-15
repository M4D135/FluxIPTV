import { buildCatalogVersionsAsync, chooseVersion } from "./catalog-versions.mjs";
import { naturalKey, compareNaturalKeys, sortCatalogPart } from "./catalog-discovery.mjs";
import { digest } from "./sources.mjs";
import { normalized } from "./desktop.mjs";

export function itemReference(scope, id) { return scope + ":" + id; }

export async function projectCatalogue(raw, scope, library, ledger, pause, signal) {
  const profileID = library.activeProfileID;
  function checkCurrent() {
    if (signal?.aborted || library.activeProfileID !== profileID) throw new DOMException("Aborted", "AbortError");
  }
  checkCurrent();
  const hidden = new Set(library.activeProfile.hiddenIDs);
  const grants = library.childGrants?.(scope);
  const saved = new Map(ledger || []), permitted = [];
  const ref = id => itemReference(scope, id);
  for (let at = 0; at < raw.length; at++) {
    if (at && at % 512 === 0) { await pause(); checkCurrent(); }
    const item = raw[at];
    if (saved.has(item.id) || library.allows(ref(item.id), { sourceID: scope, group: item.group })) permitted.push(item);
  }
  const versions = await buildCatalogVersionsAsync(permitted, { sourceID: scope }, pause, signal);
  checkCurrent();
  const retained = new Map(saved), byWork = new Map(), rows = [], byKind = {live: [], movie: [], series: []};
  const sortedKinds=new Map(), personalIDs=new Map(), byPersonalID=new Map();
  const byID = new Map(), searchKeys = new WeakMap(), sortKeys = new WeakMap(), workIDs = new Map();
  for (const [id, work] of saved) if (!byWork.has(work)) byWork.set(work, id);
  const identities = new Map(), batch = 64;
  async function identify(rawItem, previous, work) {
    const id = rawItem.id;
    // Keep evidence for granted single streams too, without indexing every title.
    let identity = work;
    if (!work && (!previous || previous.startsWith("grant:"))) {
      identity = "grant:" + await digest(JSON.stringify([scope,id,rawItem.kind,rawItem.title,rawItem.year,rawItem.tmdb]));
      checkCurrent();
    }
    if (!previous || previous === identity) {
      if (!previous) identities.set(id, { identity });
      return;
    }
    // A work key can be shared by two reassigned streams. Permission is per stream.
    const [revision, exact] = await Promise.all([
      digest(work || (previous.startsWith("grant:") ? identity : JSON.stringify([scope,id,rawItem.kind,rawItem.title,rawItem.year]))),
      work && digest(JSON.stringify([id, work])),
    ]);
    identities.set(id, { revision: "revision-" + revision, exact: "revision-" + (exact || revision) });
  }
  for (let at = 0; at < permitted.length; at++) {
    if (at && at % 512 === 0) { await pause(); checkCurrent(); }
    if ((saved.size || grants?.size) && at % batch === 0) {
      identities.clear();
      const tasks = [];
      for (let n = at; n < Math.min(at + batch, permitted.length); n++) {
        const item = permitted[n], previous = saved.get(item.id), work = versions.key(item.id);
        if (previous ? previous !== work : !work && grants?.has(item.id)) tasks.push(identify(item, previous, work));
      }
      if (tasks.length) { await Promise.all(tasks); checkCurrent(); }
    }
    const rawItem = permitted[at], id = rawItem.id, work = versions.key(id);
    const prepared = identities.get(id), revision = prepared?.revision, exact = prepared?.exact || id;
    if (revision) personalIDs.set(id, exact);
    if (!library.allows(ref(exact), {sourceID:scope,group:rawItem.group})) continue;
    if (prepared?.identity) retained.set(id, prepared.identity);
    if (work && (grants?.has(id) || revision || versions.groups.has(versions.representativeID(id)) || byWork.has(work))) {
      if (!byWork.has(work)) {
        const rep=versions.representativeID(id);
        byWork.set(work, revision || (saved.has(rep) && saved.get(rep) !== work ? exact : rep));
      }
      retained.set(byWork.get(work), work); retained.set(exact, work);
      workIDs.set(id, byWork.get(work));
    }
    const stable = workIDs.get(id) || exact;
    if (hidden.has(ref(stable))) continue;
    const item = library.corrected(rawItem, ref(stable));
    byID.set(id, item);
    if (exact !== id) byPersonalID.set(exact, item);
    rows.push(item); byKind[item.kind]?.push(item);
  }
  checkCurrent();
  if (versions.byID.size !== byID.size) {
    // The ledger was needed to recognize retired IDs. Only expose permitted variants.
    for (const id of versions.byID.keys()) if (!byID.has(id)) {
      versions.byID.delete(id);
      versions.workByID.delete(id);
      versions.aliases.delete(id);
    }
    for (const [rep, variants] of versions.groups) {
      const allowed = variants.filter(item => byID.has(item.id));
      if (allowed.length === variants.length) continue;
      versions.groups.delete(rep);
      if (!allowed.length) continue;
      const first = allowed.reduce((a, b) => a.id < b.id ? a : b);
      versions.aliases.delete(first.id);
      if (allowed.length > 1) versions.groups.set(first.id, allowed);
      for (const item of allowed) if (item !== first) versions.aliases.set(item.id, first.id);
    }
  }
  const currentWorks = new Map();
  for (const [id, stable] of workIDs) if (byID.has(id)) currentWorks.set(stable, byID.get(versions.representativeID(id)) || byID.get(id));
  function sortKey(item) {
    let key=sortKeys.get(item);
    if (key === undefined) { key=naturalKey(item.title); sortKeys.set(item,key); }
    return key;
  }
  function stableID(id) { return workIDs.get(id) || personalIDs.get(id) || id; }
  function collapse(list) {
    if (!workIDs.size) return list;
    const used = new Set();
    return list.filter(item => {
      const key = stableID(item.id);
      if (used.has(key)) return false;
      used.add(key);
      return true;
    });
  }
  // Only the projection's own lists are immutable. Never retain filtered
  // results or assume a caller's list still has the same order next time.
  const permanent = new WeakSet(Object.values(byKind)), collapsed = new WeakMap();
  async function collapseAsync(list, yieldInput, current) {
    if (!current()) return [];
    if (!workIDs.size) return list;
    if (collapsed.has(list)) return collapsed.get(list);
    const used = new Set();
    let result;
    for (let at=0; at<list.length; at++) {
      if (at && at % 1024 === 0) { await yieldInput(); if (!current()) return []; }
      const item = list[at], key = stableID(item.id);
      if (used.has(key)) {
        // Until the first duplicate the input is already the right answer.
        if (!result) result = list.slice(0,at);
      } else {
        used.add(key);
        if (result) result.push(item);
      }
    }
    const answer = result || list;
    if (permanent.has(list)) collapsed.set(list,answer);
    return answer;
  }
  return {
    scope, versions, rows, byKind, byID, ledger: [...retained], workIDs, currentWorks, collapse, collapseAsync,
    resolve(id) {
      return (!personalIDs.has(id) && byID.get(id)) || byPersonalID.get(id) ||
        currentWorks.get(id) || currentWorks.get(byWork.get(retained.get(id)));
    },
    stableID,
    exactID(id) { return personalIDs.get(id) || id; },
    choose(item, prefs) { const choice = chooseVersion(item, versions, prefs); return byID.get(choice?.id) || item; },
    searchKey(item) { if (!searchKeys.has(item)) searchKeys.set(item, normalized(item.title + " " + (item.group || ""))); return searchKeys.get(item); },
    async sortedKind(kind, order, pause, current) {
      const key=kind+":"+order;
      if (!current()) return [];
      if (sortedKinds.has(key)) return sortedKinds.get(key);
      const result = order === "az"
        ? await sortedCatalogRows(byKind[kind], compareNaturalKeys, pause, current, sortKey)
        : await sortedCatalogRows(byKind[kind], (a,b)=>(b.added || 0)-(a.added || 0), pause, current);
      if (!current()) return [];
      permanent.add(result);
      sortedKinds.set(key,result);
      return result;
    },
    compare(a,b) { return compareNaturalKeys(sortKey(a),sortKey(b)); },
  };
}

// Short native sorts followed by a yielding, stable merge. A new search or source can
// discard a long sort before the grid adopts it. The caller retains provider order.
export async function sortedCatalogRows(rows, compare, pause, current, keyFor) {
  const length=rows.length, chunk=keyFor ? 512 : 1024;
  if (!current()) return [];
  // Keep the key beside its row through every merge, without touching provider data.
  const order = keyFor ? (a, b) => compare(a.key, b.key) : compare;
  function sortedChunk(at) {
    const part = rows.slice(at, at + chunk);
    if (keyFor) for (let i = 0; i < part.length; i++) part[i] = { item: part[i], key: keyFor(part[i]) };
    return sortCatalogPart(part, order);
  }
  if (length <= chunk) {
    const sorted = sortedChunk(0);
    return keyFor ? sorted.map(row => row.item) : sorted;
  }
  let input=new Array(length), output=new Array(length);
  for (let at=0; at<length; at+=chunk) {
    if (!current()) return [];
    const sorted=sortedChunk(at);
    for(let i=0;i<sorted.length;i++) input[at+i]=sorted[i];
    await pause();
  }
  if (!current()) return [];
  for(let width=chunk; width<length; width*=2) {
    for(let start=0;start<length;start+=2*width) {
      let left=start,right=Math.min(start+width,length);
      const middle=right,end=Math.min(right+width,length);
      for(let pos=start;pos<end;pos++) {
        if (pos && pos % 4096===0) { await pause(); if(!current()) return []; }
        output[pos]=right>=end || (left<middle && order(input[left],input[right])<=0) ? input[left++] : input[right++];
      }
    }
    const swap=input; input=output; output=swap;
  }
  if (keyFor) for (let i = 0; i < input.length; i++) {
    if (i && i % 4096 === 0) { await pause(); if (!current()) return []; }
    input[i] = input[i].item;
  }
  return input;
}
