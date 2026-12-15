import test from "node:test";
import assert from "node:assert/strict";

test("une source sans mémorisation efface le compte précédent même si le comptage échoue", async t => {
  const commands = [];
  globalThis.indexedDB = { open() {
    const open = { result: { close() {}, transaction() {
      const store = {
        count() { commands.push("count"); throw Error("lecture impossible"); },
        delete(key) { commands.push("delete " + key); queueMicrotask(() => tx.oncomplete()); return {}; },
      };
      const tx = { objectStore: () => store };
      return tx;
    } } };
    queueMicrotask(() => open.onsuccess());
    return open;
  } };
  const fields = new Map();
  function field(key) {
    if (!fields.has(key)) fields.set(key, Object.assign(new EventTarget(), {
      value: "", setAttribute() {}, removeAttribute() {}, focus() {}, close() {},
    }));
    return fields.get(key);
  }
  const link = field("link");
  link.dataset = { format: "url" };
  globalThis.document = {
    querySelector: field, querySelectorAll: selector => selector === "[data-format]" ? [link] : [],
    body: { classList: { contains: () => false } },
  };
  t.after(() => { delete globalThis.document; delete globalThis.indexedDB; });
  const { bindSourceForm } = await import("../../web/sources.mjs");
  const fetch = t.mock.method(globalThis, "fetch", async () =>
    new Response("#EXTM3U\n#EXTINF:-1,Titre\nhttps://fixture.invalid/live.ts"));
  const installed = [];
  let end;
  const done = new Promise(resolve => { end = resolve; });
  bindSourceForm((source, key, remember) => installed.push([source.items.length, remember]),
    () => ({ end, finish: async () => {} }));
  link.onclick();
  field("#address").value = "https://fixture.invalid/tv.m3u";
  const submit = () => field("#source-form").onsubmit({ preventDefault() {} });
  submit();
  submit();
  await done;
  assert.equal(fetch.mock.callCount(), 1);
  assert.deepEqual(installed, [[1, false]]);
  assert.deepEqual(commands, ["delete pending", "delete active"]);
});

test("Android respecte le protocole HTTPS explicite même si la saisie a été réparée", async t => {
  const fields = new Map(), asked = [];
  function field(key) {
    if (!fields.has(key)) fields.set(key, Object.assign(new EventTarget(), {
      value: "", setAttribute() {}, removeAttribute() {}, focus() {}, close() {},
    }));
    return fields.get(key);
  }
  globalThis.document = { querySelector: field, querySelectorAll: () => [], body: { classList: { contains: () => false } } };
  globalThis.location = new URL("https://appassets.androidplatform.net/");
  globalThis.window = { prompt(name, data) { asked.push(JSON.parse(data).action); return "{}"; } };
  t.after(() => { delete globalThis.location; delete globalThis.window; delete globalThis.document; });
  const { bindSourceForm } = await import("../../web/sources.mjs");
  const calls = [];
  t.mock.method(globalThis, "fetch", async (url, options) => {
    calls.push([url.protocol, url.pathname, options.mode]);
    throw Error("offline");
  });
  let end;
  bindSourceForm(() => assert.fail("hors ligne"), () => ({ end, finish: async () => {} }));
  field("#username").value = field("#password").value = "fixture";
  for (const address of ["https//fixture.invalid/panel", "HTTPS :/fixture.invalid/panel", "https://fixture.invalid/panel"]) {
    field("#server").value = address;
    await new Promise(resolve => {
      end = resolve;
      field("#source-form").onsubmit({ preventDefault() {} });
    });
  }
  assert.deepEqual(asked, []);
  assert.deepEqual(calls, Array(3).fill(["https:", "/panel/player_api.php", undefined]));
  field("#server").value = "fixture.invalid/panel";
  await new Promise(resolve => {
    end = resolve;
    field("#source-form").onsubmit({ preventDefault() {} });
  });
  assert.deepEqual(asked, ["authorize"]);
  assert.deepEqual(calls.at(-1), ["https:", "/panel/player_api.php", "no-cors"]);
});
