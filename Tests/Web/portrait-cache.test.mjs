import test from "node:test";
import assert from "node:assert/strict";
import { observeCastPortrait } from "../../web/metadata.mjs";

function sheet(t) {
  const images = [], visible = [];
  globalThis.IntersectionObserver = class {
    constructor(run) { visible.push(() => run([{ isIntersecting: true }])); }
    observe() {}
    disconnect() {}
  };
  globalThis.Image = class {
    constructor() { images.push(this); }
    removeAttribute(key) { delete this[key]; }
  };
  t.after(() => { delete globalThis.IntersectionObserver; delete globalThis.Image; });
  return { images, visible };
}

test("les portraits redessinés sur une même fiche ne relancent pas la demande en cours", async t => {
  const { images, visible } = sheet(t), job = new AbortController();
  const url = "https://static.tvmaze.com/portrait.jpg";
  const request = t.mock.method(globalThis, "fetch", async () =>
    Response.json([null, {}, { person: { name: "Essai", image: { medium: url } } }]));
  for (let n = 0; n < 2; n++) observeCastPortrait({ isConnected: true }, "Essai", job.signal);
  visible.forEach(run => run());
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(request.mock.callCount(), 1);
  assert.deepEqual(images.map(image => image.src), [url, url]);
  job.abort();
  assert.ok(images.every(image => !image.src));
});

test("une fiche fermée ou une carte retirée ne lance aucune recherche de portrait", async t => {
  const { visible } = sheet(t), job = new AbortController();
  const request = t.mock.method(globalThis, "fetch", async () => Response.json([]));
  observeCastPortrait({ isConnected: false }, "Retiré", job.signal);
  visible[0]();
  observeCastPortrait({ isConnected: true }, "En attente", job.signal);
  job.abort();
  visible[1]();
  observeCastPortrait({ isConnected: true }, "Fermé", job.signal);
  assert.equal(request.mock.callCount(), 0);
  assert.equal(visible.length, 2);
});
