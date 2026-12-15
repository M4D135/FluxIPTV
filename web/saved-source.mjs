import { t } from "./interface-language.mjs";

// Some WebViews throw on the property lookup itself when storage is denied.
let denied = false;
export const canSaveSource = (() => {
  try { return !!globalThis.indexedDB && !!globalThis.crypto?.subtle; }
  catch { denied = true; return false; }
})();

function checkAbort(signal) {
  if (signal?.aborted) throw signal.reason || new DOMException("Aborted", "AbortError");
}

export function openDatabase(dbName, storeName, signal) {
  return new Promise((resolve, reject) => {
    checkAbort(signal);
    const open = indexedDB.open(dbName, 1);
    // IndexedDB cannot cancel an open request. Close its eventual connection.
    const stop = () => {
      signal?.removeEventListener("abort", stop);
      open.onsuccess = () => open.result.close();
      reject(signal?.aborted ? signal.reason || new DOMException("Aborted", "AbortError") : storageError());
    };
    signal?.addEventListener("abort", stop, { once: true });
    open.onupgradeneeded = () => open.result.createObjectStore(storeName);
    open.onsuccess = () => {
      signal?.removeEventListener("abort", stop);
      resolve(open.result);
    };
    open.onblocked = open.onerror = stop;
  });
}

// One pending write per database, reserved before the slow encryption step.
const pendingWrite = "pending", pendingMigration = "migration";
const newTicket = () => Date.now() + "-" + Math.random();
async function record(method, value, signal, name = "active", dbName = "flux.sources", storeName = "sources", ticket) {
  const db = await openDatabase(dbName, storeName, signal);
  try {
    return await new Promise((resolve, reject) => {
      if (signal?.aborted) { reject(signal.reason); return; }
      const tx = db.transaction(storeName, method === "get" || method === "count" ? "readonly" : "readwrite");
      const store = tx.objectStore(storeName);
      let request;
      if (ticket) {
        // Check and publish in the same transaction, across windows too.
        const reservation = method === "add" ? pendingMigration : pendingWrite;
        const read = store.get(reservation);
        read.onsuccess = () => {
          if (read.result !== ticket) return;
          try {
            request = store[method](value, name);
            store.delete(reservation);
            if (dbName === keptDB && method === "put") store.delete(pendingMigration);
          } catch (error) { reject(error); tx.abort(); }
        };
      } else {
        if (method === "delete" && (dbName === keptDB || name === "active")) store.delete(pendingWrite);
        if (method === "delete" && dbName === keptDB) store.delete(pendingMigration);
        request = method === "put" || method === "add" ? store[method](value, name) : store[method](name);
      }
      const cancel = () => { try { tx.abort(); } catch {} };
      signal?.addEventListener("abort", cancel, { once: true });
      tx.oncomplete = () => { signal?.removeEventListener("abort", cancel); resolve(ticket ? !!request : request.result); };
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
  if (!canSaveSource) return denied ? "error" : "none";
  for (let attempt = 0; ; attempt++) {
    try {
      if ((await record("count")) > 0) return "kept";
      if (await record("count", undefined, undefined, "catalogue", keptDB, keptStore)) return "kept";
      if (await record("count", undefined, undefined, "catalogue")) return "kept";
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

export async function saveSource(source, signal) {
  checkAbort(signal);
  try {
    const ticket = newTicket();
    await record("put", ticket, signal, pendingWrite);
    checkAbort(signal);
    const key = await crypto.subtle.generateKey({ name: "AES-GCM", length: 256 }, false, ["encrypt", "decrypt"]);
    checkAbort(signal);
    const iv = crypto.getRandomValues(new Uint8Array(12));
    const data = new TextEncoder().encode(JSON.stringify(source));
    const ciphertext = await crypto.subtle.encrypt({ name: "AES-GCM", iv }, key, data);
    if (!await record("put", { key, iv, ciphertext }, signal, "active", undefined, undefined, ticket)) throw storageError();
  } catch { checkAbort(signal); throw storageError(); }
}

export async function savedSource() {
  if (denied) throw storageError();
  if (!canSaveSource) return;
  try {
    const stored = await record("get");
    if (!stored) return;
    const data = await crypto.subtle.decrypt({ name: "AES-GCM", iv: stored.iv }, stored.key, stored.ciphertext);
    return JSON.parse(new TextDecoder().decode(data));
  } catch { throw storageError(); }
}

export async function forgetSource(signal) {
  if (denied) throw storageError();
  if (!canSaveSource) return;
  try { await record("delete", undefined, signal); } catch { checkAbort(signal); throw storageError(); }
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
  if (signal?.aborted) return;
  const savedAt = Date.now(), ticket = newTicket();
  try { await record("put", ticket, signal, pendingWrite, keptDB, keptStore); }
  catch { if (signal?.aborted) return; throw storageError(); }
  // A long list is written in slices, so that the remote keeps its answer meanwhile.
  if (signal?.aborted) return;
  const encoder = new TextEncoder();
  const lines = [encoder.encode(JSON.stringify({ format: listFormat, account: list.account, ...(list.guideURL ? {guideURL:list.guideURL} : {}),
    ...(list.source ? {source:list.source} : {}), transportOrigin: list.transportOrigin || "" }))];
  let size = lines[0].length;
  for (let at = 0; at < list.items.length;) {
    // Thousands of large synopses must not become one unbounded JSON string.
    const rows = [];
    let units = 2;
    do {
      const row = JSON.stringify(list.items[at++]) ?? "null";
      units += row.length + (rows.length ? 1 : 0);
      if (size + 1 + units + 16 > cap) return null;
      rows.push(row);
    } while (at < list.items.length && rows.length < slice && units < 1024 * 1024);
    // Include the line separator and the 16-byte GCM tag, even for non-ASCII lists.
    const bytes = encoder.encode("[" + rows.join(",") + "]");
    size += 1 + bytes.length;
    if (size + 16 > cap) return null;
    lines.push(bytes);
    await breath();
    if (signal?.aborted) return;
  }
  const key = await crypto.subtle.generateKey({ name: "AES-GCM", length: 256 }, false, ["encrypt", "decrypt"]);
  const iv = crypto.getRandomValues(new Uint8Array(12));
  if (signal?.aborted) return;
  const data = new Uint8Array(size);
  let offset = 0;
  for (const bytes of lines) {
    if (offset) data[offset++] = 10;
    data.set(bytes, offset);
    offset += bytes.length;
  }
  lines.length = 0;
  const ciphertext = await crypto.subtle.encrypt({ name: "AES-GCM", iv }, key, data);
  if (signal?.aborted) return;
  // Over the cap the list is not kept and the one kept before it stays: a box must not be filled.
  // The refusal is told apart (audit of 0.9.61, finding 8): the page must never say the list
  // stays on the device when it does not.
  if (ciphertext.byteLength > cap) return null;
  try {
    const written = await record("put", { key, iv, ciphertext, savedAt, build: build ?? null, size: ciphertext.byteLength },
      signal, keptList, keptDB, keptStore, ticket);
    if (!written) return;
  } catch { if (signal?.aborted) return; throw storageError(); }
  return savedAt;
}

// « Garder la liste d'un build précédent quand le format (Stored.version) n'a pas changé »
// (David, 7/12) : the build is written inside the list, and read() refuses another format. Its
// date is known before it is opened, which is what takes time: { savedAt, read() }. A list kept
// by an earlier edition, in the base of the identifiers, is moved to its own base on the first read.
export async function keptCatalogue(build) {
  if (!canSaveSource) return;
  const current = () => record("get", undefined, undefined, keptList, keptDB, keptStore);
  const legacy = () => record("get", undefined, undefined, keptList);
  let stored;
  try {
    stored = await current();
    if (!stored && await record("count", undefined, undefined, keptList)) {
      // Reserve before reading the other database. Sign-out revokes this
      // permission without needing room to write a marker on a full disk.
      try {
        await record("put", true, undefined, pendingMigration, keptDB, keptStore);
        stored = await legacy();
        if (stored && await record("add", stored, undefined, keptList, keptDB, keptStore, true)) {
          await record("delete", undefined, undefined, keptList).catch(() => {});
        } else stored = await current();
      } catch {
        // A competing write or a full disk can prevent the move.
        stored = await current() || await legacy();
      }
    }
  } catch { throw storageError(); }
  if (!stored) return;
  return { savedAt: stored.savedAt, async read() {
    const bytes = new Uint8Array(await crypto.subtle.decrypt({ name: "AES-GCM", iv: stored.iv }, stored.key, stored.ciphertext));
    const decoder = new TextDecoder();
    let offset = 0;
    function nextLine() {
      const newline = bytes.indexOf(10, offset);
      const end = newline < 0 ? bytes.length : newline;
      const line = decoder.decode(bytes.subarray(offset, end));
      offset = end + 1;
      return JSON.parse(line);
    }
    const head = nextLine();
    if (head.format !== listFormat) return;
    const items = [];
    while (offset < bytes.length) {
      for (const item of nextLine()) items.push(item);
      await breath();
    }
    if (!items.length) return;
    return { savedAt: stored.savedAt, items, account: head.account, ...(head.guideURL ? {guideURL:head.guideURL} : {}),
      ...(head.source ? {source:head.source} : {}), transportOrigin: head.transportOrigin };
  } };
}

export async function forgetCatalogue() {
  if (!canSaveSource) return;
  try { await record("delete", undefined, undefined, keptList); } catch {}
  try { await record("delete", undefined, undefined, keptList, keptDB, keptStore); } catch {}
}

// The device is asked to keep what the application keeps: without it a box under pressure may
// evict the whole origin data at once (David, 5/12). The answer is not held against the page.
export async function persistStorage() {
  try { return !!(await navigator.storage?.persist?.()); } catch { return false; }
}
