// What the provider says of a title, kept on the computer (TitleReserve.swift on the Mac): its sheet
// opens without waiting, and still when the provider does not answer. Each source has a key of its
// own that does not leave the device: episodes carry the addresses of their streams.
const name = "flux.fiches", days = 86400000;
export const ficheAge = { info: 60 * days, episodes: days, silence: 7 * days };

let opened;
const database = () => opened ||= new Promise((resolve, reject) => {
  const open = indexedDB.open(name, 1);
  open.onupgradeneeded = () => {
    const fiches = open.result.createObjectStore("fiches");
    fiches.createIndex("size", "size");
    fiches.createIndex("at", ["source", "at"]);
    open.result.createObjectStore("keys");
  };
  open.onsuccess = () => { open.result.onversionchange = () => { open.result.close(); opened = undefined; }; resolve(open.result); };
  open.onerror = () => reject(open.error);
}).catch(error => { opened = undefined; throw error; });
async function run(stores, mode, work) {
  const db = await database();
  return new Promise((resolve, reject) => {
    const tx = db.transaction(stores, mode), request = work(...[].concat(stores).map(store => tx.objectStore(store)));
    tx.oncomplete = () => resolve(request?.result);
    tx.onabort = tx.onerror = () => reject(tx.error);
  });
}
const keys = new Map();
async function keyOf(source) {
  if (!keys.has(source)) keys.set(source, (async () => {
    const kept = await run("keys", "readonly", store => store.get(source));
    if (kept) return kept;
    const key = await crypto.subtle.generateKey({ name: "AES-GCM", length: 256 }, false, ["encrypt", "decrypt"]);
    await run("keys", "readwrite", store => store.put(key, source));
    return key;
  })().catch(error => { keys.delete(source); throw error; }));
  return keys.get(source);
}
const place = (source, leaf, id) => source + "|" + leaf + "|" + id;
const all = source => IDBKeyRange.bound(source + "|", source + "|\uffff");

/** `value` is null when the provider had nothing to say. True once it is written. */
export async function writeFiche(source, leaf, id, value, at = Date.now()) {
  try {
    const iv = crypto.getRandomValues(new Uint8Array(12));
    const data = value === null ? null : await crypto.subtle.encrypt({ name: "AES-GCM", iv }, await keyOf(source), new TextEncoder().encode(JSON.stringify(value)));
    if (value === null && await run("fiches", "readonly", store => store.getKey(place(source, leaf, id)))) return true; // What it said one day stays.
    await run("fiches", "readwrite", store => store.put({ source: source + (data ? "|" + leaf : "|silence"), id, iv, data, at, size: data?.byteLength || 0 }, place(source, leaf, id)));
    return true;
  } catch { return false; }
}
/** { value, at }, or nothing. */
export async function readFiche(source, leaf, id) {
  try {
    const kept = await run("fiches", "readonly", store => store.get(place(source, leaf, id)));
    if (!kept?.data) return;
    return { at: kept.at, value: JSON.parse(new TextDecoder().decode(await crypto.subtle.decrypt({ name: "AES-GCM", iv: kept.iv }, await keyOf(source), kept.data))) };
  } catch {}
}
/** The titles of a source that need not be asked again yet. */
export async function freshFiches(source) {
  const found = new Set(), now = Date.now();
  try {
    for (const leaf of ["info", "episodes", "silence"]) {
      const range = IDBKeyRange.bound([source + "|" + leaf, now - (leaf === "silence" ? ficheAge.silence : ficheAge.info)], [source + "|" + leaf, now + 60000]);
      for (const key of await run("fiches", "readonly", store => store.index("at").getAllKeys(range))) found.add(key.split("|").slice(2).join("|"));
    }
  } catch {}
  return found;
}
export async function countFiches() {
  let count = 0, bytes = 0;
  try {
    await run("fiches", "readonly", store => {
      const cursor = store.index("size").openKeyCursor(IDBKeyRange.lowerBound(1));
      cursor.onsuccess = () => { const at = cursor.result; if (at) { count++; bytes += at.key; at.continue(); } };
    });
  } catch {}
  return { count, bytes };
}
export async function forgetFiches(source) {
  keys.delete(source);
  try { await run(["fiches", "keys"], "readwrite", (fiches, keys) => { if (source) { fiches.delete(all(source)); keys.delete(source); } else { fiches.clear(); } }); } catch {}
}

/** A list read again may give the number of a title to another one: its name, printed, goes with it. */
export function ficheName(item) {
  let print = 0x811c9dc5;
  for (const sign of String(item.title || "")) print = Math.imul(print ^ sign.codePointAt(0), 0x01000193);
  return item.id + "#" + (print >>> 0).toString(36);
}
const said = value => value && Object.values(value).some(one => Array.isArray(one) ? one.length : one);
const patience = 6000;
/** The source whose answers are kept: what its provider says is written down, and what was written
    down stands in for it when it does not answer. Told again each time its list is read. */
export function keepFiches(source) {
  const id = source?.filterID;
  if (!id) return source;
  const { details, episodes, seriesDetails } = source;
  let named;
  const name = title => {
    named ||= new Map(source.items.filter(item => item.kind !== "live").map(item => [item.id, item]));
    return ficheName(named.get(title) || { id: title });
  };
  /** Asks the provider, and writes down its answer. */
  const asking = (leaf, ask, told) => async (title, signal) => {
    let answer;
    try { answer = await ask(title, signal); } catch (error) {
      const kept = error?.name !== "AbortError" && !signal?.aborted && await readFiche(id, leaf, name(title));
      if (kept) return kept.value;
      throw error;
    }
    if (answer) { const value = told(answer); void writeFiche(id, leaf, name(title), said(value) ? value : null); }
    return answer;
  };
  /** What was written down less than a day ago is enough; older, it waits a little for the provider. */
  const opening = (leaf, ask) => async (title, signal) => {
    const kept = await readFiche(id, leaf, name(title));
    signal?.throwIfAborted();
    if (!kept) return ask(title, signal);
    if (Date.now() - kept.at < ficheAge.episodes) return kept.value;
    return Promise.race([ask(title, signal), new Promise(resolve => setTimeout(resolve, patience, kept.value))]);
  };
  if (details) {
    source.keptDetails = async title => (await readFiche(id, "info", name(title)))?.value;
    // The stream is that of the catalogue, or of a fresh answer.
    source.details = asking("info", details, ({ url, alternatives, ...told }) => told);
  }
  if (episodes) {
    source.freshEpisodes = asking("episodes", episodes, answer => answer.length ? answer : null);
    source.episodes = opening("episodes", source.freshEpisodes);
  }
  if (seriesDetails) {
    source.freshSeries = asking("info", seriesDetails, answer => answer);
    source.seriesDetails = opening("info", source.freshSeries);
  }
  return source;
}
