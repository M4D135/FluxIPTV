import { t } from "./interface-language.mjs";

export const canSaveSource = typeof indexedDB !== "undefined" && !!globalThis.crypto?.subtle;

async function record(method, value, signal, name = "active") {
  const db = await new Promise((resolve, reject) => {
    const open = indexedDB.open("flux.sources", 1);
    open.onupgradeneeded = () => open.result.createObjectStore("sources");
    open.onsuccess = () => resolve(open.result);
    open.onerror = () => reject(open.error);
  });
  try {
    return await new Promise((resolve, reject) => {
      if (signal?.aborted) { reject(signal.reason); return; }
      const tx = db.transaction("sources", method === "get" || method === "count" ? "readonly" : "readwrite");
      const store = tx.objectStore("sources");
      const request = method === "put" ? store.put(value, name) : store[method](name);
      const cancel = () => { try { tx.abort(); } catch {} };
      signal?.addEventListener("abort", cancel, { once: true });
      tx.oncomplete = () => { signal?.removeEventListener("abort", cancel); resolve(request.result); };
      tx.onabort = () => { signal?.removeEventListener("abort", cancel); reject(tx.error); };
    });
  } finally { db.close(); }
}

function storageError() {
  return new Error(t("Impossible d’accéder au stockage privé des identifiants. Vérifiez les permissions de l’application."));
}

export async function hasSavedSource() {
  if (!canSaveSource) return false;
  try { return (await record("count")) > 0; } catch { return false; }
}

export async function saveSource(source, signal) {
  try {
    const key = await crypto.subtle.generateKey({ name: "AES-GCM", length: 256 }, false, ["encrypt", "decrypt"]);
    const iv = crypto.getRandomValues(new Uint8Array(12));
    const data = new TextEncoder().encode(JSON.stringify(source));
    const ciphertext = await crypto.subtle.encrypt({ name: "AES-GCM", iv }, key, data);
    await record("put", { key, iv, ciphertext }, signal);
  } catch { throw storageError(); }
}

export async function savedSource() {
  if (!canSaveSource) return;
  try {
    const stored = await record("get");
    if (!stored) return;
    const data = await crypto.subtle.decrypt({ name: "AES-GCM", iv: stored.iv }, stored.key, stored.ciphertext);
    return JSON.parse(new TextDecoder().decode(data));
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
const keptList = "catalogue", listFormat = 1, slice = 4000;
const breath = () => new Promise(resolve => setTimeout(resolve));

// `list` is { items, account, transportOrigin }; `build` is the application that read it.
export async function saveCatalogue(list, build, signal) {
  if (!canSaveSource || !Array.isArray(list?.items) || !list.items.length) return;
  const savedAt = Date.now();
  // A long list is written in slices, so that the remote keeps its answer meanwhile.
  const lines = [JSON.stringify({ format: listFormat, account: list.account, transportOrigin: list.transportOrigin || "" })];
  for (let at = 0; at < list.items.length; at += slice) {
    lines.push(JSON.stringify(list.items.slice(at, at + slice)));
    await breath();
    if (signal?.aborted) return;
  }
  const key = await crypto.subtle.generateKey({ name: "AES-GCM", length: 256 }, false, ["encrypt", "decrypt"]);
  const iv = crypto.getRandomValues(new Uint8Array(12));
  const ciphertext = await crypto.subtle.encrypt({ name: "AES-GCM", iv }, key, new TextEncoder().encode(lines.join("\n")));
  await record("put", { key, iv, ciphertext, savedAt, build: build ?? null }, signal, keptList);
  return savedAt;
}

// The list kept by this very application: another build may read a provider otherwise. Its date
// is known before it is opened, which is what takes time: { savedAt, read() }.
export async function keptCatalogue(build) {
  if (!canSaveSource) return;
  const stored = await record("get", undefined, undefined, keptList);
  if (!stored || stored.build !== (build ?? null)) return;
  return { savedAt: stored.savedAt, async read() {
    const text = new TextDecoder().decode(await crypto.subtle.decrypt({ name: "AES-GCM", iv: stored.iv }, stored.key, stored.ciphertext));
    const [first, ...lines] = text.split("\n");
    const head = JSON.parse(first);
    if (head.format !== listFormat) return;
    const items = [];
    for (const line of lines) {
      for (const item of JSON.parse(line)) items.push(item);
      await breath();
    }
    if (!items.length) return;
    return { savedAt: stored.savedAt, items, account: head.account, transportOrigin: head.transportOrigin };
  } };
}

export async function forgetCatalogue() {
  if (!canSaveSource) return;
  try { await record("delete", undefined, undefined, keptList); } catch {}
}
