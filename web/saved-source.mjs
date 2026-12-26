import { t } from "./interface-language.mjs";

export const canSaveSource = typeof indexedDB !== "undefined" && !!globalThis.crypto?.subtle;

async function record(method, value, signal, name = "active", dbName = "flux.sources", storeName = "sources") {
  const db = await new Promise((resolve, reject) => {
    const open = indexedDB.open(dbName, 1);
    open.onupgradeneeded = () => open.result.createObjectStore(storeName);
    open.onsuccess = () => resolve(open.result);
    open.onerror = () => reject(open.error);
  });
  try {
    return await new Promise((resolve, reject) => {
      if (signal?.aborted) { reject(signal.reason); return; }
      const tx = db.transaction(storeName, /^get|^count$/.test(method) ? "readonly" : "readwrite");
      const store = tx.objectStore(storeName);
      const request = method === "put" ? store.put(value, name) : store[method](name);
      const cancel = () => { try { tx.abort(); } catch {} };
      signal?.addEventListener("abort", cancel, { once: true });
      tx.oncomplete = () => { signal?.removeEventListener("abort", cancel); resolve(request.result); };
      tx.onabort = () => { signal?.removeEventListener("abort", cancel); reject(tx.error); };
    });
  } finally { db.close(); }
}

function storageError() {
  // Tagged so the page can tell an unreadable storage from an empty one: the list of a user
  // must never disappear behind a home screen that says nothing (David, 5/12: « android il m'a
  // oublié la liste !!!!! »).
  return Object.assign(new Error(t("Impossible d’accéder au stockage privé des identifiants. Vérifiez les permissions de l’application.")), { storageFault: true });
}

// What the page of the application knows of its own kept state before it opens a source.
export async function savedSourceState() {
  if (!canSaveSource) return "none";
  for (let attempt = 0; ; attempt++) {
    try {
      if ((await record("count")) > 0) return "kept";
      if (await record("get", undefined, undefined, "catalogue", keptDB, keptStore)) return "kept";
      if (await record("get", undefined, undefined, "catalogue")) return "kept";
      return "none";
    } catch {
      if (attempt >= 2) return "error";
      await new Promise(resolve => setTimeout(resolve, 150 * (attempt + 1)));
    }
  }
}

export async function hasSavedSource() {
  if (!canSaveSource) return false;
  try { return (await record("count")) > 0; } catch { return false; }
}

async function sealed(value) {
  const key = await crypto.subtle.generateKey({ name: "AES-GCM", length: 256 }, false, ["encrypt", "decrypt"]);
  const iv = crypto.getRandomValues(new Uint8Array(12));
  return { key, iv, ciphertext: await crypto.subtle.encrypt({ name: "AES-GCM", iv }, key, new TextEncoder().encode(JSON.stringify(value))) };
}
const unsealed = async stored => JSON.parse(new TextDecoder().decode(await crypto.subtle.decrypt({ name: "AES-GCM", iv: stored.iv }, stored.key, stored.ciphertext)));
export async function saveSource(source, signal) {
  try { await record("put", await sealed(source), signal); } catch { throw storageError(); }
}

export async function savedSource() {
  if (!canSaveSource) return;
  try {
    const stored = await record("get");
    return stored && await unsealed(stored);
  } catch { throw storageError(); }
}

export async function forgetSource(signal) {
  if (!canSaveSource) return;
  try { await record("delete", undefined, signal); } catch { throw storageError(); }
}

// The list of the source, kept on the device between two updates: "mise à jour playlist on doit
// pouvoir choisir fréquence, 1j 3j manuel" (David, 2/12). It was read again at its provider each
// time the application opened. Its addresses carry the identifiers of the account: it is kept
// as the source is, under a key that does not leave the device.
// Format 2 (9/12): a list kept by an edition before the image relay of Android (0.9.58) holds
// image addresses its https page cannot show, and since 0.9.60 a list of an earlier build is
// reopened as it is — the box of David showed no sleeve at all. Such a list is read again once.
const keptList = "catalogue", listFormat = 2, slice = 4000;
// The kept list lives in a base of its own (David, 5/12: the whole origin data was evicted at
// once on a small box) and its size is measured and capped, so a list can never fill the device.
const keptDB = "flux.kept-list", keptStore = "kept", keptCap = 64 * 1024 * 1024;
const breath = () => new Promise(resolve => setTimeout(resolve));

// `list` is { items, account, transportOrigin, source }; `build` is the application that read it.
// `source` says whose list it is: where the one of a new source could not be written, the one of
// the source before it stayed, and opened in its place.
// `cap` is the room a kept list may take, for the tests that do not write sixty-four megabytes.
export async function saveCatalogue(list, build, signal, cap = keptCap) {
  if (!canSaveSource || !Array.isArray(list?.items) || !list.items.length) return;
  const savedAt = Date.now();
  // A 32-bit WebView cannot hold the catalogue, all its JSON, the joined text, the
  // UTF-8 copy and the encrypted buffer together. Seal one slice at a time. IndexedDB
  // stores the blobs by reference and commits the entire replacement in one put.
  const head = { format: listFormat, account: list.account, ...(list.guideURL ? {guideURL:list.guideURL} : {}),
    ...(list.source ? {source:list.source} : {}), transportOrigin: list.transportOrigin || "" };
  const key = await crypto.subtle.generateKey({ name: "AES-GCM", length: 256 }, false, ["encrypt", "decrypt"]);
  const parts = [], count = 1 + Math.ceil(list.items.length / slice);
  let size = 0;
  for (let i = 0; i < count; i++) {
    if (signal?.aborted) return;
    const value = i ? list.items.slice((i - 1) * slice, i * slice) : head;
    const bytes = new TextEncoder().encode(JSON.stringify(value));
    const iv = crypto.getRandomValues(new Uint8Array(12));
    size += iv.byteLength + bytes.byteLength + 16; // GCM tag
    if (size > cap) return null;
    const ciphertext = await crypto.subtle.encrypt(partOptions(iv, i, count), key, bytes);
    parts.push({ iv, data: new Blob([ciphertext]) });
    await breath();
  }
  if (signal?.aborted) return;
  try {
    await record("put", { key, parts, savedAt, build: build ?? null, size }, signal, keptList, keptDB, keptStore);
  } catch { throw storageError(); }
  return savedAt;
}

// A fresh key for every catalogue. Bind each slice to its slot and the complete set.
function partOptions(iv, index, count) {
  return { name: "AES-GCM", iv, additionalData: new TextEncoder().encode(index + "/" + count) };
}

async function readPart({ parts, key }, index) {
  const { iv, data } = parts[index];
  // Response also works on television WebViews older than Blob.arrayBuffer().
  const bytes = await new Response(data).arrayBuffer();
  return JSON.parse(new TextDecoder().decode(await crypto.subtle.decrypt(partOptions(iv, index, parts.length), key, bytes)));
}

// « Garder la liste d'un build précédent quand le format (Stored.version) n'a pas changé »
// (David, 7/12) : the build is written inside the list, and read() refuses another format. Its
// date is known before it is opened, which is what takes time: { savedAt, read() }. A list kept
// by an earlier edition, in the base of the identifiers, is moved to its own base on the first read.
export async function keptCatalogue(build) {
  if (!canSaveSource) return;
  let stored;
  try { stored = await record("get", undefined, undefined, keptList, keptDB, keptStore); } catch { throw storageError(); }
  if (!stored) {
    try { stored = await record("get", undefined, undefined, keptList); } catch { throw storageError(); }
    if (stored) {
      try {
        await record("put", stored, undefined, keptList, keptDB, keptStore);
        await record("delete", undefined, undefined, keptList);
      } catch {}
    }
  }
  if (!stored) return;
  return { savedAt: stored.savedAt, async read() {
    let head, lines;
    if (stored.parts) head = await readPart(stored, 0);
    else {
      // Through 0.9.92 the whole list was sealed together.
      const text = new TextDecoder().decode(await crypto.subtle.decrypt({ name: "AES-GCM", iv: stored.iv }, stored.key, stored.ciphertext));
      lines = text.split("\n");
      head = JSON.parse(lines.shift());
    }
    if (head.format !== listFormat) return;
    const items = [];
    const count = lines ? lines.length : stored.parts.length - 1;
    for (let i = 0; i < count; i++) {
      const batch = lines ? JSON.parse(lines[i]) : await readPart(stored, i + 1);
      for (const item of batch) items.push(item);
      await breath();
    }
    if (!items.length) return;
    return { savedAt: stored.savedAt, items, account: head.account, ...(head.guideURL ? {guideURL:head.guideURL} : {}),
      ...(head.source ? {source:head.source} : {}), transportOrigin: head.transportOrigin };
  } };
}

export async function forgetCatalogue() {
  if (!canSaveSource) return;
  try { await record("delete", undefined, undefined, keptList, keptDB, keptStore); } catch {}
  try { await record("delete", undefined, undefined, keptList); } catch {}
}

// The device is asked to keep what the application keeps: without it a box under pressure may
// evict the whole origin data at once (David, 5/12). The answer is not held against the page.
export async function persistStorage() {
  try { return !!(await navigator.storage?.persist?.()); } catch { return false; }
}

// The sources that are not in use, as the Mac lists them under the active one (Windows, 18/12):
// each sealed like it, with what its row says, and its list kept beside that of the active one.
const other = "other:", listOf = id => keptList + ":" + id;
async function moveList(from, to) {
  try {
    const list = await record("get", undefined, undefined, from, keptDB, keptStore);
    if (list) await record("put", list, undefined, to, keptDB, keptStore);
    await record("delete", undefined, undefined, from, keptDB, keptStore);
  } catch {} // Without its list, the source is only read again at its provider.
}
/** [{ id, note, config }] — `note` is what its row says. One that cannot be read is left out. */
export async function otherSources() {
  if (!canSaveSource) return [];
  try {
    const names = await record("getAllKeys", undefined, undefined, IDBKeyRange.bound(other, other + "\uffff")), result = [];
    for (const name of names) {
      try { result.push({ id: name.slice(other.length), ...await unsealed(await record("get", undefined, undefined, name)) }); } catch {}
    }
    return result.sort((a, b) => (a.added || 0) - (b.added || 0));
  } catch { throw storageError(); }
}
/** The active source steps aside. It is written at its new place before it leaves the first. */
export async function setAside(note) {
  const config = await savedSource();
  if (!config) return;
  const id = crypto.randomUUID();
  try { await record("put", await sealed({ config, note, added: Date.now() }), undefined, other + id); } catch { throw storageError(); }
  await moveList(keptList, listOf(id));
  await forgetSource();
  return id;
}
/** One of them becomes the active one. */
export async function bringBack(id) {
  const one = (await otherSources()).find(source => source.id === id);
  if (!one) return false;
  await saveSource(one.config);
  await moveList(listOf(id), keptList);
  try { await record("delete", undefined, undefined, other + id); } catch { throw storageError(); }
  return true;
}
export async function forgetOther(id) {
  try {
    await record("delete", undefined, undefined, other + id);
    await record("delete", undefined, undefined, listOf(id), keptDB, keptStore);
  } catch { throw storageError(); }
}
