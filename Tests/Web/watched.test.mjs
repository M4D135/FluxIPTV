import test from "node:test";
import assert from "node:assert/strict";
import { episodeCode, keptMarks, unwatchedEntry, watchedEntry } from "../../web/watched.mjs";

test("le badge d’un épisode n’existe que si la liste donne saison et numéro (audit 0.9.61, constat 5)", () => {
  assert.equal(episodeCode({ season: 2, episode: 5 }), "S2 · E5");
  assert.equal(episodeCode({ season: "0", episode: "3" }), "S0 · E3");
  for (const missing of [{ season: 1 }, { episode: 4 }, { season: 1, episode: undefined }, { season: 1, episode: "" },
    { season: "x", episode: 2 }, { season: 1, episode: 0 }, { season: 1.5, episode: 2 }, null])
    assert.equal(episodeCode(missing), undefined, JSON.stringify(missing));
});

test("« vu » par erreur puis « non vu » : la place reprise revient (audit 0.9.61, constat 4)", () => {
  const playing = { seriesKey: "s", code: "S1 · E2", resumable: true, completed: false, time: 1800, fraction: 0.3 };
  const seen = watchedEntry(playing, { code: "S1 · E2" });
  assert.equal(seen.completed, true);
  assert.equal(seen.resumable, false);
  assert.deepEqual(seen.kept, { time: 1800, fraction: 0.3 });
  const back = unwatchedEntry(seen);
  assert.deepEqual(back, { seriesKey: "s", code: "S1 · E2", resumable: true, completed: false, time: 1800, fraction: 0.3 });
  // Marked twice, the place survives; the place an older version kept apart is taken too.
  assert.deepEqual(unwatchedEntry(watchedEntry(watchedEntry(playing))).time, 1800);
  assert.deepEqual(watchedEntry(undefined, { legacy: "95" }).kept, { time: 95 });
  // A title never begun, or barely, is simply forgotten.
  assert.equal(unwatchedEntry(watchedEntry(undefined)), undefined);
  assert.equal(unwatchedEntry(watchedEntry({ resumable: true, time: 12 })), undefined);
  assert.equal(unwatchedEntry(undefined), undefined);
});

test("les marques gardées sur l’appareil : les dernières écrites, au plus la borne (audit 0.9.61, constat 7)", () => {
  const marks = {};
  for (let n = 0; n < 12; n++) marks["k" + n] = n;
  // Under the bound, the map itself comes back: nothing was let go.
  assert.equal(keptMarks(marks, 1000), marks);
  assert.equal(keptMarks(marks, 12), marks);
  // Over the bound, the ones written last are kept, in their order.
  const kept = keptMarks(marks, 5);
  assert.deepEqual(Object.keys(kept), ["k7", "k8", "k9", "k10", "k11"]);
  assert.deepEqual(Object.values(kept), [7, 8, 9, 10, 11]);
  assert.equal(Object.keys(marks).length, 12, "the map handed over is not touched");
  // Nothing, or nothing that is a map: an empty one, never a crash.
  assert.deepEqual(keptMarks(null, 5), {});
  assert.deepEqual(keptMarks(undefined, 0), {});
  assert.deepEqual(keptMarks({ a: 1 }, 0), {});
});

test("le badge ignore les numéros mal formés ou impossibles à conserver dans un profil", () => {
  for (const season of [10001, true, [1], "  ", "0x2"])
    assert.equal(episodeCode({ season, episode: 3 }), undefined);
  for (const episode of [100001, false, [5], "1e2"])
    assert.equal(episodeCode({ season: 2, episode }), undefined);
  assert.equal(episodeCode({ season: " 01 ", episode: "005" }), "S1 · E5");
});
