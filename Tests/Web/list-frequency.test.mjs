import assert from "node:assert/strict";
import test from "node:test";
import { isDue, isDueWhileOpen, listAge } from "../../web/list-frequency.mjs";

// « la liste doit se lancer une fois par jour ou une fois tous les 3 jours ou à chaque demarage,
// on doit pouvoir choisir ça et ça doit fonctionner » (David, 7/12) — the page says it as
// CatalogStore.swift says it for the applications of an Apple.
const day = 86400000;
const hour = 3600000;
const now = Date.UTC(2026, 11, 7, 12);

test("the age of a kept list, by the choice of its user", () => {
  assert.equal(listAge("launch"), 0);
  assert.equal(listAge("1"), day);
  assert.equal(listAge(), day);
  assert.equal(listAge("7"), day);
  assert.equal(listAge("3"), 3 * day);
  assert.equal(listAge("manual"), Infinity);
});

test("a list is due when it is older than its user chose", () => {
  assert.equal(isDue(now - 23 * hour, "1", now), false);
  assert.equal(isDue(now - 25 * hour, "1", now), true);
  assert.equal(isDue(now - 71 * hour, "3", now), false);
  assert.equal(isDue(now - 73 * hour, "3", now), true);
  assert.equal(isDue(now - 400 * day, "manual", now), false);
});

test("a clock set back says nothing of the age of a list: its provider is asked", () => {
  assert.equal(isDue(now + 2 * hour, "1", now), true);
  assert.equal(isDue(now + 2 * hour, "3", now), true);
  assert.equal(isDue(now + 2 * hour, "manual", now), true);
});

test("« À chaque démarrage » is due at each launch, never while the page is open", () => {
  assert.equal(isDue(now, "launch", now), true);
  assert.equal(isDue(now - 400 * day, "launch", now), true);
  assert.equal(isDueWhileOpen(now, "launch", now), false);
  assert.equal(isDueWhileOpen(now - 400 * day, "launch", now), false);
  assert.equal(isDueWhileOpen(now - 25 * hour, "1", now), true);
  assert.equal(isDueWhileOpen(now - 23 * hour, "1", now), false);
  assert.equal(isDueWhileOpen(now - 73 * hour, "3", now), true);
  assert.equal(isDueWhileOpen(now - 400 * day, "manual", now), false);
});
test("un léger recul de l’horloge ne saute pas la relecture à chaque lancement", () => {
  const saved = now + 30000;
  assert.equal(isDue(saved, "launch", now), true);
  assert.equal(isDueWhileOpen(saved, "launch", now), false);
  for (const choice of ["1", "3", "manual"]) assert.equal(isDue(saved, choice, now), false);
});
