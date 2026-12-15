import assert from "node:assert/strict";
import test from "node:test";
import { loadXtream } from "../../web/catalogue.mjs";
import { openPlaylist, vaultSaveSource, vaultReadSource, vaultForgetSource, vaultMirrorSource } from "../../web/sources.mjs";

// "mise à jour playlist on doit pouvoir choisir fréquence, 1j 3j manuel" (David, 2/12): the list
// of a source stays on the device between two updates, and the source opens with it.

// The private store of a browser, as far as the application uses it.
function privateStore() {
  const bases = new Map();
  return { bases, open(name) {
    const request = {};
    queueMicrotask(() => {
      const fresh = !bases.has(name);
      if (fresh) bases.set(name, new Map());
      const records = bases.get(name);
      request.result = { createObjectStore() {}, close() {}, transaction() {
        const tx = { abort() {} };
        const done = answer => { queueMicrotask(() => tx.oncomplete?.()); return answer; };
        tx.objectStore = () => ({
          put: (value, key) => done((records.set(key, value), {})),
          get: key => {
            const read = { result: records.get(key) };
            queueMicrotask(() => { read.onsuccess?.(); done(); });
            return read;
          },
          add: (value, key) => {
            if (records.has(key)) throw new Error("ConstraintError");
            records.set(key, value);
            return done({});
          },
          delete: key => done((records.delete(key), {})),
          count: key => done({ result: records.has(key) ? 1 : 0 }),
        });
        return tx;
      } };
      if (fresh) request.onupgradeneeded?.();
      request.onsuccess?.();
    });
    return request;
  } };
}

test("the list of a source is kept on the device, closed to whoever reads its store", async t => {
  const store = privateStore();
  globalThis.indexedDB = store;
  t.after(() => { delete globalThis.indexedDB; });
  const { saveCatalogue, keptCatalogue, forgetCatalogue } = await import("../../web/saved-source.mjs?kept-list");
  const savedCatalogue = async build => (await keptCatalogue(build))?.read();
  // More titles than one slice holds, with what the names of a provider are made of.
  const items = Array.from({ length: 9001 }, (_, n) => ({ id: "live-" + n, kind: "live", title: "FR: Chaîne d’essai " + n + " ᴴᴰ\n«" + n + "»",
    url: "http://provider.invalid:8080/live/user/secret/" + n + ".ts", alternatives: [] }));
  const before = Date.now();
  const savedAt = await saveCatalogue({ items, account: { endpoints: ["http://provider.invalid:8080/"] }, transportOrigin: "https://abcd.flux-source.invalid" }, 91);
  assert.ok(savedAt >= before);
  const record = store.bases.get("flux.kept-list").get("catalogue");
  assert.deepEqual([record.savedAt, record.build], [savedAt, 91]);
  // Nothing of an address, and so nothing of an identifier, is written in clear.
  const written = Buffer.from(record.ciphertext).toString("latin1");
  for (const word of ["provider.invalid", "secret", "live-9000"]) assert.equal(written.includes(word), false);
  const kept = await savedCatalogue(91);
  assert.deepEqual(kept, { savedAt, items, account: { endpoints: ["http://provider.invalid:8080/"] }, transportOrigin: "https://abcd.flux-source.invalid" });
  // Its date is known before it is opened: whether its provider is asked again hangs on it.
  const opened = t.mock.method(crypto.subtle, "decrypt");
  assert.equal((await keptCatalogue(91)).savedAt, savedAt);
  assert.equal(opened.mock.callCount(), 0);
  opened.mock.restore();
  // « Garder la liste d'un build précédent quand le format (Stored.version) n'a pas changé »
  // (David, 7/12) : the build is written inside the list, and read() refuses another format.
  const whole = { savedAt, items, account: { endpoints: ["http://provider.invalid:8080/"] }, transportOrigin: "https://abcd.flux-source.invalid" };
  assert.deepEqual(await savedCatalogue(92), whole);
  assert.deepEqual(await savedCatalogue(), whole);
  // An empty list is not worth keeping, and a source that is left takes its list with it.
  assert.equal(await saveCatalogue({ items: [] }, 91), undefined);
  // Over the cap the list is not kept, and the refusal is told apart (audit of 0.9.61, finding 8):
  // null says « too large to stay on the device », undefined says nothing was even worth keeping.
  assert.equal(await saveCatalogue({ items, account: { endpoints: ["http://provider.invalid:8080/"] } }, 91, undefined, 10), null);
  assert.notEqual(await savedCatalogue(91), undefined, "the list kept before stays");
  await forgetCatalogue();
  assert.equal(await savedCatalogue(91), undefined);
});

test("an account opens with its kept list, and asks its provider only for what is opened", async t => {
  const asked = [];
  t.mock.method(globalThis, "fetch", async url => {
    const address = new URL(url);
    asked.push(address.origin + address.pathname + "?" + address.searchParams.get("action") + ":" + (address.searchParams.get("vod_id") || address.searchParams.get("series_id")));
    return Response.json(address.searchParams.get("action") === "get_vod_info"
      ? { info: { plot: "Un film." }, movie_data: { container_extension: "mkv" } }
      : { episodes: { 1: [{ id: 41, episode_num: 1, title: "Premier", container_extension: "mp4" }] } });
  });
  const film = { id: "movie-7", kind: "movie", title: "Film", streamId: "7", url: "https://provider.invalid/movie/user/secret/7.mp4", alternatives: [] };
  const kept = { items: [{ id: "live-1", kind: "live", title: "Une", url: "https://provider.invalid/live/user/secret/1.m3u8", alternatives: [] },
    film, { id: "series-3", kind: "series", title: "Série" }], account: { endpoints: ["https://provider.invalid/", "https://provider.invalid:8443/"] } };
  const list = await loadXtream({ server: "https://provider.invalid", username: "user", password: "secret" }, new AbortController().signal, undefined, kept);
  assert.equal(list.items, kept.items);
  assert.deepEqual(asked, [], "the list is not asked of the provider");
  assert.deepEqual(list.account.endpoints, kept.account.endpoints);
  // A film and a series are still asked for when they are opened, by the doors the provider gave.
  const details = await list.details("movie-7");
  assert.deepEqual([details.url, ...details.alternatives], ["https://provider.invalid/movie/user/secret/7.mkv",
    "https://provider.invalid:8443/movie/user/secret/7.mkv", film.url]);
  const [episode] = await list.episodes("series-3");
  assert.equal(episode.url, "https://provider.invalid/series/user/secret/41.mp4");
  assert.deepEqual(asked, ["https://provider.invalid/player_api.php?get_vod_info:7", "https://provider.invalid/player_api.php?get_series_info:3"]);
});

test("a list read at its provider says the doors of the account and whether a part is missing", async t => {
  t.mock.method(globalThis, "fetch", async url => {
    const action = new URL(url).searchParams.get("action");
    if (!action) return Response.json({ user_info: { auth: 1, status: "Active" }, server_info: { url: "provider.invalid", https_port: "8443" } });
    if (action === "get_series") return new Response(null, { status: 500 });
    return Response.json(action === "get_live_streams" ? [{ name: "Une", stream_id: 1 }] : []);
  });
  const list = await loadXtream({ server: "https://provider.invalid", username: "user", password: "secret" }, new AbortController().signal);
  assert.deepEqual(list.account, { endpoints: ["https://provider.invalid/", "https://provider.invalid:8443/"] });
  assert.equal(list.partial, true);
  assert.equal(list.items.length, 1);
  // « Actualiser » : the part that did not answer keeps the titles on screen, which still open.
  const shown = [{ id: "live-9", kind: "live", title: "Ancienne" }, { id: "series-3", kind: "series", title: "Série" }];
  const again = await loadXtream({ server: "https://provider.invalid", username: "user", password: "secret" }, new AbortController().signal, undefined, undefined, shown);
  assert.deepEqual([again.partial, again.items.map(item => item.id)], [true, ["live-1", "series-3"]]);
  await again.episodes("series-3");
  assert.equal(new URL(globalThis.fetch.mock.calls.at(-1).arguments[0]).searchParams.get("series_id"), "3");
});

test("a source opens with the list kept for it, and reads it again when asked", async t => {
  globalThis.location = new URL("https://flux.example/");
  t.after(() => { delete globalThis.location; });
  const read = t.mock.method(globalThis, "fetch", async () =>
    Object.defineProperty(new Response("#EXTM3U\n#EXTINF:-1,Nouvelle\nhttps://provider.invalid/live/2.ts\n"), "url", { value: "https://provider.invalid/list.m3u" }));
  const kept = { items: [{ id: "m3u-a", kind: "live", title: "Gardée", url: "https://provider.invalid/live/1.ts" }], transportOrigin: "" };
  const config = { format: "url", name: "", address: "https://provider.invalid/list.m3u" };
  const opened = await openPlaylist(config, new AbortController().signal, undefined, undefined, kept);
  assert.equal(opened.kept, true);
  assert.equal(opened.source.items, kept.items);
  assert.equal(read.mock.callCount(), 0);
  // « Actualiser » reads the list at its provider.
  assert.deepEqual((await opened.source.refresh(new AbortController().signal)).items.map(item => item.title), ["Nouvelle"]);
  assert.equal(read.mock.callCount(), 1);
  // A loading that was stopped shows the kept list, and asks nothing when it cannot be used.
  const back = await openPlaylist(config, new AbortController().signal, undefined, undefined, kept, true);
  assert.equal(back.source.items, kept.items);
  await assert.rejects(openPlaylist(config, new AbortController().signal, undefined, undefined, { items: [] }, true), { name: "AbortError" });
  assert.equal(read.mock.callCount(), 1);
  // The list of another source, which could not be replaced on the device, does not open under this one.
  const own = { ...kept, source: opened.source.filterID };
  assert.equal((await openPlaylist(config, new AbortController().signal, undefined, undefined, own)).source.items, kept.items);
  const other = { ...config, address: "https://provider.invalid/other.m3u" };
  await assert.rejects(openPlaylist(other, new AbortController().signal, undefined, undefined, own, true), { name: "AbortError" });
  assert.equal(read.mock.callCount(), 1);
  // Without a kept list, the source is read as before.
  const fresh = await openPlaylist(config, new AbortController().signal);
  assert.equal(fresh.kept, false);
  assert.deepEqual(fresh.source.items.map(item => item.title), ["Nouvelle"]);
});

test("on Android a kept list is used only with the way its titles were given", async t => {
  const proxy = "https://0123456789abcdef0123456789abcdef.flux-source.invalid";
  globalThis.location = new URL("https://appassets.androidplatform.net/index.html");
  globalThis.window = { prompt: (_name, payload) => JSON.stringify(JSON.parse(payload).action === "restore" ? { ok: true, proxyOrigin: proxy } : { ok: true }) };
  t.after(() => { delete globalThis.location; delete globalThis.window; });
  const read = t.mock.method(globalThis, "fetch", async () => new Response("#EXTM3U\n#EXTINF:-1,Relue\nhttp://provider.invalid/live/2.ts\n"));
  const config = { format: "url", name: "", address: "http://provider.invalid/list.m3u" };
  const item = { id: "m3u-a", kind: "live", title: "Gardée", url: "http://provider.invalid/live/1.ts" };
  const same = await openPlaylist(config, new AbortController().signal, undefined, undefined, { items: [item], transportOrigin: proxy });
  assert.deepEqual([same.kept, same.source.items[0].title, same.source.transportOrigin, read.mock.callCount()], [true, "Gardée", proxy, 0]);
  // Another way lent by the application: the addresses kept with the old one are not trusted.
  const other = await openPlaylist(config, new AbortController().signal, undefined, undefined,
    { items: [item], transportOrigin: "https://ffffffffffffffffffffffffffffffff.flux-source.invalid" });
  assert.deepEqual([other.kept, other.source.items[0].title, read.mock.callCount()], [false, "Relue", 1]);
});

test("a list kept by an earlier edition is moved to the base of its own", async t => {
  const store = privateStore();
  globalThis.indexedDB = store;
  t.after(() => { delete globalThis.indexedDB; });
  const { keptCatalogue } = await import("../../web/saved-source.mjs?migration");
  // The record as an earlier edition left it: in the base of the identifiers, encrypted as ever.
  const items = [{ id: "live-1", kind: "live", title: "Ancienne", url: "https://provider.invalid/live/1.ts", alternatives: [] }];
  const account = { endpoints: ["https://provider.invalid/"] };
  const text = [JSON.stringify({ format: 2, account, transportOrigin: "" }), JSON.stringify(items)].join("\n");
  const key = await crypto.subtle.generateKey({ name: "AES-GCM", length: 256 }, false, ["encrypt", "decrypt"]);
  const iv = crypto.getRandomValues(new Uint8Array(12));
  const ciphertext = await crypto.subtle.encrypt({ name: "AES-GCM", iv }, key, new TextEncoder().encode(text));
  const savedAt = Date.now();
  store.bases.set("flux.sources", new Map([["catalogue", { key, iv, ciphertext, savedAt, build: 90 }]]));
  const moved = await keptCatalogue(90);
  assert.deepEqual(await moved.read(), { savedAt, items, account, transportOrigin: "" });
  assert.ok(store.bases.get("flux.kept-list").get("catalogue"), "the list now lives in its own base");
  assert.equal(store.bases.get("flux.sources").has("catalogue"), false, "the old record is gone");
  // An edition that reads it again finds it where the application keeps it now.
  assert.equal((await keptCatalogue(90)).savedAt, savedAt);
});

test("a list kept before the image relay of Android is read again", async t => {
  const store = privateStore();
  globalThis.indexedDB = store;
  t.after(() => { delete globalThis.indexedDB; });
  const { keptCatalogue } = await import("../../web/saved-source.mjs?format1");
  // Its sleeves point at http images the https page of Android cannot show (box of David, 9/12).
  const items = [{ id: "movie-1", kind: "movie", title: "Sans jaquette", art: "http://images.invalid/1.jpg" }];
  const text = [JSON.stringify({ format: 1, account: null, transportOrigin: "" }), JSON.stringify(items)].join("\n");
  const key = await crypto.subtle.generateKey({ name: "AES-GCM", length: 256 }, false, ["encrypt", "decrypt"]);
  const iv = crypto.getRandomValues(new Uint8Array(12));
  const ciphertext = await crypto.subtle.encrypt({ name: "AES-GCM", iv }, key, new TextEncoder().encode(text));
  store.bases.set("flux.kept-list", new Map([["catalogue", { key, iv, ciphertext, savedAt: Date.now(), build: 99 }]]));
  assert.equal(await (await keptCatalogue(102)).read(), undefined);
});

test("the page tells an empty storage, a kept source and an unreadable one apart", async t => {
  const store = privateStore();
  globalThis.indexedDB = store;
  t.after(() => { delete globalThis.indexedDB; });
  const { savedSourceState, saveSource } = await import("../../web/saved-source.mjs?state");
  assert.equal(await savedSourceState(), "none");
  await saveSource({ format: "url", address: "https://provider.invalid/list.m3u" });
  assert.equal(await savedSourceState(), "kept");
  // An unreadable storage is not an empty one: the page must say so, not show a welcome screen.
  delete globalThis.indexedDB;
  globalThis.indexedDB = { open: () => { const request = {}; queueMicrotask(() => request.onerror?.()); return request; } };
  assert.equal(await savedSourceState(), "error");
});

test("on Android the source is also kept by the application, and read back from it", async t => {
  globalThis.location = new URL("https://flux.example/");
  const vault = new Map();
  const asked = [];
  globalThis.window = { prompt: (name, payload) => {
    asked.push(name);
    if (name !== "flux-android-vault-v1") return "{}";
    const command = JSON.parse(payload);
    if (command.action === "save") vault.set("source", command.source);
    if (command.action === "clear") vault.delete("source");
    return JSON.stringify(command.action === "read" && vault.has("source") ? { ok: true, source: vault.get("source") } : { ok: true });
  } };
  t.after(() => { delete globalThis.location; delete globalThis.window; });
  const config = { format: "xtream", server: "https://provider.invalid", username: "user", password: "secret" };
  // Off Android the vault is never asked: the page keeps its own storage only.
  assert.equal(vaultReadSource(), undefined);
  vaultSaveSource(config);
  vaultForgetSource();
  assert.deepEqual(asked, []);
  // On Android the application keeps the source beside the page, and gives it back.
  globalThis.location = new URL("https://appassets.androidplatform.net/index.html");
  vaultSaveSource(config);
  assert.deepEqual(vaultReadSource(), config);
  vaultForgetSource();
  assert.equal(vaultReadSource(), undefined);
});

test("a source the page kept alone is mirrored into the application once", async t => {
  globalThis.location = new URL("https://flux.example/");
  const vault = new Map();
  globalThis.window = { prompt: (name, payload) => {
    if (name !== "flux-android-vault-v1") return "{}";
    const command = JSON.parse(payload);
    if (command.action === "save") vault.set("source", command.source);
    if (command.action === "clear") vault.delete("source");
    return JSON.stringify(command.action === "read" && vault.has("source") ? { ok: true, source: vault.get("source") } : { ok: true });
  } };
  t.after(() => { delete globalThis.location; delete globalThis.window; });
  const kept = { format: "xtream", server: "http://provider.invalid", username: "user", password: "secret" };
  // Off Android the mirror never asks, and nothing is written.
  vaultMirrorSource(kept);
  assert.equal(vault.size, 0);
  // On Android a source the vault does not hold yet is given to it.
  globalThis.location = new URL("https://appassets.androidplatform.net/index.html");
  vaultMirrorSource(kept);
  assert.deepEqual(vault.get("source"), kept);
  // A source already kept is not replaced by the mirror.
  const other = { ...kept, username: "autre" };
  vaultMirrorSource(other);
  assert.deepEqual(vault.get("source"), kept);
  // After forgetting, the mirror gives the vault its copy again.
  vaultForgetSource();
  vaultMirrorSource(kept);
  assert.deepEqual(vault.get("source"), kept);
});

test("une écriture lente ne ressuscite pas une liste après déconnexion", async t => {
  globalThis.indexedDB = privateStore();
  t.after(() => { delete globalThis.indexedDB; });
  const a = await import("../../web/saved-source.mjs?old-window");
  const b = await import("../../web/saved-source.mjs?disconnect-window");
  const pending = a.saveCatalogue({ items: Array(12000).fill({ id: "ancien" }) }, 91);
  await b.forgetCatalogue();
  assert.equal(await pending, undefined);
  assert.equal(await b.keptCatalogue(91), undefined);
});

test("la dernière actualisation garde la main même si la précédente finit après elle", async t => {
  globalThis.indexedDB = privateStore();
  t.after(() => { delete globalThis.indexedDB; });
  const a = await import("../../web/saved-source.mjs?slow-window");
  const b = await import("../../web/saved-source.mjs?fast-window");
  const slow = a.saveCatalogue({ items: Array(20000).fill({ id: "ancien" }) }, 91);
  const items = [{ id: "nouveau" }];
  await b.saveCatalogue({ items }, 91);
  assert.equal(await slow, undefined);
  assert.deepEqual((await (await b.keptCatalogue(91)).read()).items, items);
});

test("le plafond inclut les octets UTF-8 et le tag avant chiffrement", async t => {
  const store = globalThis.indexedDB = privateStore();
  t.after(() => { delete globalThis.indexedDB; });
  const { saveCatalogue, savedSourceState } = await import("../../web/saved-source.mjs?size");
  const list = { items: [{ id: "1", title: "été 漢字 🎬" }] };
  await saveCatalogue(list, 91);
  const record = store.bases.get("flux.kept-list").get("catalogue");
  const encrypt = t.mock.method(crypto.subtle, "encrypt");
  assert.equal(await saveCatalogue(list, 91, undefined, record.size - 1), null);
  assert.equal(encrypt.mock.callCount(), 0);
  assert.ok(await saveCatalogue(list, 91, undefined, record.size));
  const read = t.mock.method(store.bases.get("flux.kept-list"), "get");
  assert.equal(await savedSourceState(), "kept");
  assert.equal(read.mock.callCount(), 0, "le diagnostic ne copie pas le catalogue");
});

test("une liste trop volumineuse est arrêtée dès la première tranche", async t => {
  globalThis.indexedDB = privateStore();
  t.after(() => { delete globalThis.indexedDB; });
  const { saveCatalogue } = await import("../../web/saved-source.mjs?early-cap");
  const items = Array(8000).fill({ id: "movie-1" });
  Object.defineProperty(items, 4001, { get() { assert.fail("seconde tranche inutile"); } });
  assert.equal(await saveCatalogue({ items }, 91, undefined, 1024), null);
});

test("annuler une mémorisation avant le chiffrement ne touche pas au stockage", async t => {
  const store = globalThis.indexedDB = privateStore();
  t.after(() => { delete globalThis.indexedDB; });
  const { saveSource, forgetSource } = await import("../../web/saved-source.mjs?cancel");
  const generate = t.mock.method(crypto.subtle, "generateKey"), open = t.mock.method(store, "open");
  const job = new AbortController();
  job.abort();
  await assert.rejects(saveSource({ format: "file", text: "#EXTM3U" }, job.signal), { name: "AbortError" });
  await assert.rejects(forgetSource(job.signal), { name: "AbortError" });
  assert.equal(generate.mock.callCount(), 0);
  assert.equal(open.mock.callCount(), 0);
});

test("une base bloquée ne laisse pas la source en attente et ferme une ouverture tardive", async t => {
  let request, closed = false;
  globalThis.indexedDB = { open() { request = {}; return request; } };
  t.after(() => { delete globalThis.indexedDB; });
  const { savedSource } = await import("../../web/saved-source.mjs?blocked");
  const pending = savedSource();
  assert.equal(typeof request.onblocked, "function");
  request.onblocked();
  await assert.rejects(pending, { storageFault: true });
  request.result = { close() { closed = true; } };
  request.onsuccess();
  assert.ok(closed);
});

test("Annuler n’attend pas une ouverture IndexedDB en retard", async t => {
  let request, closed = false;
  globalThis.indexedDB = { open() { request = {}; return request; } };
  t.after(() => { delete globalThis.indexedDB; });
  const { forgetSource } = await import("../../web/saved-source.mjs?abort-open");
  const job = new AbortController(), pending = forgetSource(job.signal);
  job.abort();
  await assert.rejects(Promise.race([pending, new Promise(resolve => setImmediate(resolve))]), { name: "AbortError" });
  request.result = { close() { closed = true; } };
  request.onsuccess();
  assert.ok(closed);
});

test("une liste ancienne sans empreinte ne traverse pas les formats ni les serveurs Xtream", async t => {
  const request = t.mock.method(globalThis, "fetch", async () => { throw Error("unexpected"); });
  const a = { format: "xtream", server: "https://fixture.invalid/", username: "test", password: "test" };
  const b = { format: "url", address: "https://fixture.invalid/lists/one.m3u" };
  const streams = { items: [{ id: "series-1", kind: "series" }], account: { endpoints: [a.server] } };
  const m3u = { items: [{ id: "m3u-one", kind: "live" }] };
  const reopen = (config, kept) => openPlaylist(config, new AbortController().signal, undefined, undefined, kept, true);
  await assert.rejects(reopen(a, m3u), { name: "AbortError" });
  await assert.rejects(reopen(b, streams), { name: "AbortError" });
  await assert.rejects(reopen({ ...a, server: "https://other.invalid/" }, streams), { name: "AbortError" });
  assert.equal((await reopen(a, streams)).kept, true);
  assert.equal((await reopen(b, m3u)).kept, true);
  assert.equal(request.mock.callCount(), 0);
});

test("une réouverture ne reprend pas les flux signés avec l’ancien compte Xtream", async () => {
  const config = { format: "xtream", server: "https://fixture.invalid/panel", username: "essai", password: "fixture" };
  const kept = { items: [{ id: "movie-2", kind: "movie", streamId: "2", url: "https://fixture.invalid/panel/movie/essai/fixture/2.mp4" }],
    account: { endpoints: ["https://fixture.invalid/panel/"] } };
  const reopen = value => openPlaylist(value, new AbortController().signal, undefined, undefined, kept, true);
  kept.source = (await reopen(config)).source.filterID;
  await assert.rejects(reopen({ ...config, password: "autre" }), { name: "AbortError" });
  assert.equal((await reopen(config)).kept, true);
});

test("les portes mémorisées ne peuvent changer ni le serveur ni le répertoire du compte", async () => {
  const account = { server: "https://fixture.invalid/panel/", username: "test", password: "test" };
  const endpoints = [account.server, "https://other.invalid/panel/", "https://fixture.invalid:8443/other/", "https://fixture.invalid:9443/panel/"];
  const list = await loadXtream(account, undefined, undefined, { items: [], account: { endpoints } });
  assert.deepEqual(list.account.endpoints, [account.server, endpoints[3]]);
});

test("le refus d’accès à IndexedDB au démarrage laisse la page signaler une panne du stockage", async t => {
  Object.defineProperty(globalThis, "indexedDB", { configurable: true, get() {
    throw new DOMException("Accès refusé", "SecurityError");
  } });
  t.after(() => { delete globalThis.indexedDB; });
  const denied = await import("../../web/saved-source.mjs?denied");
  assert.equal(denied.canSaveSource, false);
  assert.equal(await denied.savedSourceState(), "error");
  await assert.rejects(denied.savedSource(), { storageFault: true });
  await assert.rejects(denied.forgetSource(), { storageFault: true });
});

test("une mémorisation en attente ne reconnecte pas une source oubliée ou remplacée ailleurs", async t => {
  globalThis.indexedDB = privateStore();
  t.after(() => { delete globalThis.indexedDB; });
  const slow = await import("../../web/saved-source.mjs?late-source");
  const other = await import("../../web/saved-source.mjs?next-source");
  const generate = crypto.subtle.generateKey.bind(crypto.subtle);
  let hold;
  t.mock.method(crypto.subtle, "generateKey", async (...args) => {
    const wait = hold;
    hold = undefined;
    if (wait) await wait;
    return generate(...args);
  });
  for (const next of [undefined, { format: "file", text: "#EXTM3U\n# nouvelle" }]) {
    let resume;
    hold = new Promise(resolve => { resume = resolve; });
    const first = slow.saveSource({ format: "file", text: "#EXTM3U\n# ancienne" });
    await new Promise(resolve => setImmediate(resolve));
    if (next) await other.saveSource(next);
    else await other.forgetSource();
    resume();
    await assert.rejects(first, { storageFault: true });
    assert.deepEqual(await other.savedSource(), next);
  }
});

test("une fiche hors plafond arrête la lecture au milieu de la première tranche", async t => {
  globalThis.indexedDB = privateStore();
  t.after(() => { delete globalThis.indexedDB; });
  const { saveCatalogue } = await import("../../web/saved-source.mjs?single-cap");
  const items = [{ title: "x".repeat(4096) }, { title: "suite" }];
  Object.defineProperty(items, 1, { get() { assert.fail("titre suivant inutile"); } });
  assert.equal(await saveCatalogue({ items }, 91, undefined, 1024), null);
});

test("les tranches de grandes fiches conservent les caractères et leur ordre", async t => {
  globalThis.indexedDB = privateStore();
  t.after(() => { delete globalThis.indexedDB; });
  const { saveCatalogue, keptCatalogue } = await import("../../web/saved-source.mjs?wide-records");
  const items = Array.from({ length: 10 }, (_, n) => ({ id: n, title: ("Été\n" + n).repeat(30000) }));
  assert.ok(await saveCatalogue({ items }, 91));
  assert.deepEqual((await (await keptCatalogue(91)).read()).items, items);
});

test("une migration en retard respecte la déconnexion ou la nouvelle liste de l’autre fenêtre", async t => {
  const store = globalThis.indexedDB = privateStore();
  t.after(() => { delete globalThis.indexedDB; });
  const a = await import("../../web/saved-source.mjs?old-database");
  const b = await import("../../web/saved-source.mjs?other-database");
  const open = store.open.bind(store);
  for (const replace of [false, true]) {
    store.bases.clear();
    const legacy = new Map([["catalogue", { savedAt: 12 }]]);
    store.bases.set("flux.sources", legacy);
    let release, ready;
    const holding = new Promise(resolve => { ready = resolve; });
    const read = t.mock.method(legacy, "get");
    store.open = name => {
      if (name !== "flux.kept-list" || !read.mock.callCount()) return open(name);
      store.open = open;
      const request = {};
      release = () => {
        const resumed = open(name);
        resumed.onsuccess = () => { request.result = resumed.result; request.onsuccess(); };
      };
      ready();
      return request;
    };
    const pending = a.keptCatalogue(90);
    await holding;
    if (replace) await b.saveCatalogue({ items: [{ id: "nouveau" }] }, 91);
    else await b.forgetCatalogue();
    release();
    const moved = await pending;
    const current = await b.keptCatalogue(91);
    if (replace) assert.deepEqual((await moved.read()).items, [{ id: "nouveau" }]);
    else assert.equal(moved, undefined);
    assert.equal(moved?.savedAt, current?.savedAt);
    assert.equal(legacy.has("catalogue"), replace);
  }
});
