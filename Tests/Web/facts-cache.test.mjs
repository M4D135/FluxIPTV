import test from "node:test";
import assert from "node:assert/strict";
import { followFacts } from "../../web/fiche-facts.mjs";

function cache(t, initial = {}) {
  let bytes = JSON.stringify(initial), writes = 0;
  globalThis.localStorage = { getItem: () => bytes, setItem(_, value) { writes++; bytes = value; } };
  t.after(() => { delete globalThis.localStorage; });
  return () => writes;
}

test("une coupure ne met pas en cache trois jours d’absence de fiche", async t => {
  const writes = cache(t);
  let offline = true;
  const fetch = t.mock.method(globalThis, "fetch", async () => {
    if (offline) throw Error("offline");
    return Response.json({ search: [] });
  });
  const item = { kind: "movie", title: "Essai de reprise", year: 2020 };
  await followFacts(item, "fr");
  assert.equal(writes(), 0);
  offline = false;
  const before = fetch.mock.callCount();
  await followFacts(item, "fr");
  assert.ok(fetch.mock.callCount() > before);
  assert.equal(writes(), 1);
  await followFacts(item, "fr");
  assert.equal(writes(), 1);
});

test("une demande de fiche partagée n’écrit qu’une fois même avec un ancien cache abîmé", async t => {
  const writes = cache(t, { broken: null });
  t.mock.method(globalThis, "fetch", async () => Response.json({ search: [] }));
  const item = { kind: "movie", title: "Essai simultané", year: 2022 };
  const [a, b] = await Promise.all([followFacts(item, "fr"), followFacts(item, "fr")]);
  assert.deepEqual(a, b);
  assert.equal(writes(), 1);
});

test("si le cache est plein, une fiche récente remplace les plus anciennes", async t => {
  let bytes = JSON.stringify({ old: { asked: Date.now() - 10, result: { synopsis: "x".repeat(900) } } });
  globalThis.localStorage = { getItem: () => bytes, setItem(_, value) {
    if (value.length > 1000) throw new DOMException("full", "QuotaExceededError");
    bytes = value;
  } };
  t.after(() => { delete globalThis.localStorage; });
  const fetch = t.mock.method(globalThis, "fetch", async () => Response.json({ search: [] }));
  const item = { kind: "movie", title: "Essai de quota" };
  await followFacts(item, "fr");
  const count = fetch.mock.callCount();
  await followFacts(item, "fr");
  assert.equal(fetch.mock.callCount(), count);
  assert.equal(JSON.parse(bytes).old, undefined);
});

test("une erreur de service renvoyée avec HTTP 200 n’est pas une fiche absente", async t => {
  const writes = cache(t);
  let reply;
  t.mock.method(globalThis, "fetch", async () => Response.json(reply));
  const item = { kind: "movie", title: "Essai de réponse illisible" };
  for (reply of [{ error: { code: "maxlag" } }, {}, { search: [null] }, null]) {
    await followFacts(item, "fr");
    assert.equal(writes(), 0);
  }
  reply = { search: [] };
  await followFacts(item, "fr");
  assert.equal(writes(), 1);
});

test("des fiches portant un titre abrégé identique ne partagent pas leurs résultats", async t => {
  const writes = cache(t);
  t.mock.method(globalThis, "fetch", async () => Response.json({ search: [] }));
  const items = [
    { kind: "movie", title: "Room" }, { kind: "movie", title: "The Room" },
    { kind: "movie", title: "Room", originalTitle: "Autre titre" },
  ];
  await Promise.all(items.map(item => followFacts(item, "en")));
  assert.equal(writes(), 3);
  for (const item of items) await followFacts(item, "en");
  assert.equal(writes(), 3);
});
