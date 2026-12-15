import { buildCatalogVersionsAsync, chooseVersion } from "./catalog-versions.mjs";
import { naturalKey, compareNaturalKeys } from "./catalog-discovery.mjs";
import { digest } from "./sources.mjs";
import { normalized } from "./desktop.mjs";

export function itemReference(scope, id) { return scope + ":" + id; }

export async function projectCatalogue(raw, scope, library, ledger, pause, signal) {
  const hidden = new Set(library.activeProfile.hiddenIDs);
  const saved = new Map(ledger || []), permitted = [];
  const ref = id => itemReference(scope, id);
  for (let at = 0; at < raw.length; at++) {
    if (at && at % 512 === 0) { await pause(); if (signal.aborted) throw new DOMException("Aborted", "AbortError"); }
    const item = raw[at];
    if (saved.has(item.id) || library.allows(ref(item.id), { sourceID: scope, group: item.group })) permitted.push(item);
  }
  const versions = await buildCatalogVersionsAsync(permitted, { sourceID: scope }, pause, signal);
  const retained = new Map(saved), byWork = new Map(), rows = [], byKind = {live: [], movie: [], series: []};
  const sortedKinds=new Map(), personalIDs=new Map(), byPersonalID=new Map();
  const byID = new Map(), searchKeys = new WeakMap(), sortKeys = new WeakMap(), workIDs = new Map();
  for (const [id, work] of saved) if (!byWork.has(work)) byWork.set(work, id);
  for (let at = 0; at < permitted.length; at++) {
    if (at && at % 512 === 0) { await pause(); if (signal.aborted) throw new DOMException("Aborted", "AbortError"); }
    const rawItem = permitted[at], id = rawItem.id, work = versions.key(id);
    const previous=saved.get(id);
    const changed=previous && previous!==work;
    const exact=changed ? "revision-"+await digest(work || JSON.stringify([scope,id,rawItem.kind,rawItem.title,rawItem.year])) : id;
    if (changed) personalIDs.set(id,exact);
    if (!library.allows(ref(exact), {sourceID:scope,group:rawItem.group})) continue;
    // Persist only identities which have actually had variants, including retired variants.
    if (work && (versions.groups.has(versions.representativeID(id)) || byWork.has(work))) {
      if (!byWork.has(work)) {
        const rep=versions.representativeID(id);
        byWork.set(work, changed || (saved.has(rep) && saved.get(rep)!==work) ? exact : rep);
      }
      retained.set(byWork.get(work), work); retained.set(exact, work);
      workIDs.set(id, byWork.get(work));
    }
    const stable = workIDs.get(id) || exact;
    if (hidden.has(ref(stable))) continue;
    const item = library.corrected(rawItem, ref(stable));
    byID.set(id, item); byPersonalID.set(exact,item); rows.push(item); byKind[item.kind]?.push(item);
  }
  const currentWorks = new Map();
  for (const [id, stable] of workIDs) if (byID.has(id)) currentWorks.set(stable, byID.get(versions.representativeID(id)) || byID.get(id));
  function sortKey(item) {
    let key=sortKeys.get(item);
    if (!key) { key=naturalKey(item.title); sortKeys.set(item,key); }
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
    resolve(id) { return byPersonalID.get(id) || currentWorks.get(id) || currentWorks.get(byWork.get(retained.get(id))); },
    stableID,
    exactID(id) { return personalIDs.get(id) || id; },
    choose(item, prefs) { const choice = chooseVersion(item, versions, prefs); return byID.get(choice?.id) || item; },
    searchKey(item) { if (!searchKeys.has(item)) searchKeys.set(item, normalized(item.title + " " + (item.group || ""))); return searchKeys.get(item); },
    async sortedKind(kind, order, pause, current) {
      const key=kind+":"+order;
      if (sortedKinds.has(key)) return sortedKinds.get(key);
      const cmp=order==="az" ? (a,b)=>compareNaturalKeys(sortKey(a),sortKey(b)) : (a,b)=>(b.added || 0)-(a.added || 0);
      const result=await sortedCatalogRows(byKind[kind],cmp,pause,current);
      if (current()) { permanent.add(result); sortedKinds.set(key,result); }
      return result;
    },
    compare(a,b) { return compareNaturalKeys(sortKey(a),sortKey(b)); },
  };
}

// Short native sorts followed by a yielding, stable merge. A new search or source can
// discard a long sort before the grid adopts it. The caller retains provider order.
export async function sortedCatalogRows(rows, compare, pause, current) {
  const length=rows.length, chunk=1024;
  if (length<=chunk) return [...rows].sort(compare);
  let input=new Array(length), output=new Array(length);
  for (let at=0; at<length; at+=chunk) {
    if (!current()) return [];
    const sorted=rows.slice(at,at+chunk).sort(compare);
    for(let i=0;i<sorted.length;i++) input[at+i]=sorted[i];
    await pause();
  }
  for(let width=chunk; width<length; width*=2) {
    for(let start=0;start<length;start+=2*width) {
      let left=start,right=Math.min(start+width,length);
      const middle=right,end=Math.min(right+width,length);
      for(let pos=start;pos<end;pos++) {
        if (pos && pos % 4096===0) { await pause(); if(!current()) return []; }
        output[pos]=right>=end || (left<middle && compare(input[left],input[right])<=0) ? input[left++] : input[right++];
      }
    }
    const swap=input; input=output; output=swap;
  }
  return input;
}
