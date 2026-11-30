import { t } from "./interface-language.mjs";

export const canSaveSource = typeof indexedDB !== "undefined" && !!globalThis.crypto?.subtle;

async function record(method, value, signal) {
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
      const request = method === "put" ? store.put(value, "active") : store[method]("active");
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
