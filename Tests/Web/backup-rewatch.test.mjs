import test from "node:test";
import assert from "node:assert/strict";
import {capturePortable, restorePortable} from "../../web/personal-backup.mjs";
import {watchedEntry, unwatchedEntry} from "../../web/watched.mjs";

test("une relecture et une marque manuelle conservent leurs positions après transfert", async () => {
  const film = {time:Date.parse("2026-12-11T00:00:00Z"), duration:7200, fraction:75/7200, completed:true, resumable:true};
  const marked = watchedEntry(film,{legacy:75});
  const data = capturePortable({
    favorites:{}, sections:[], viewed:{replay:film, marked}, progress:{replay:75}, keyRef:key=>key, kindFor:()=>"movie"
  });
  const result = await restorePortable(data, async key=>key);
  assert.equal(result.progress.replay,75);
  assert.equal(result.viewed.replay.completed,true);
  assert.equal(result.viewed.replay.resumable,true);
  assert.equal(result.progress.marked,undefined);
  assert.equal(unwatchedEntry(result.viewed.marked).time,75);
});

test("the icon of a folder and the folder it stands in come back as another device wrote them", async () => {
  const shelf = [{id:"shortcuts",name:"Raccourcis",itemIDs:[],symbol:"star"},{id:"saga",name:"Sagas",itemIDs:["a"],symbol:"film.stack"},
    {id:"space",name:"Espace",itemIDs:["b"],parentID:"saga",symbol:"folder"}];
  const empty = {favorites:{Favoris:[]},viewed:{},progress:{},keyRef:key=>key,kindFor:()=>"movie"};
  const {sections} = await restorePortable({favoriteLists:[],dockSections:shelf,history:[]}, async key=>key);
  assert.deepEqual(sections.map(s=>s.folder),[false,true,true]);
  assert.deepEqual(capturePortable({...empty,sections}).dockSections,shelf);
  // Its parent is gone: the folder stays, on its own.
  assert.equal("parentID" in capturePortable({...empty,sections:sections.filter(s=>s.id!=="saga")}).dockSections.at(-1),false);
});

test("une position sans durée reste à reprendre après sauvegarde et restauration", async () => {
  const snapshot = capturePortable({
    favorites: {}, sections: [], viewed: {}, progress: { unknown: 120 }, keyRef: key => key, kindFor: () => "movie",
  });
  assert.equal(snapshot.history[0].duration, 0);
  const restored = await restorePortable(snapshot, async key => key);
  assert.equal(restored.viewed.unknown.resumable, true);
  assert.equal(restored.progress.unknown, 120);
});

test("les références restaurées sous le même alias gardent la dernière lecture quel que soit l’ordre", async () => {
  const first = { id: "v1", updated: "2026-01-01T10:00:00Z", seconds: 100, duration: 1000, completed: false };
  const last = { id: "v2", updated: "2026-01-02T10:00:00Z", seconds: 1000, duration: 1000, completed: true };
  for (const history of [[first, last], [last, first]]) {
    const restored = await restorePortable({ favoriteLists: [], dockSections: [], history }, async () => "alias");
    assert.equal(restored.progress.alias, undefined);
    assert.equal(restored.viewed.alias.completed, true);
    assert.equal(restored.viewed.alias.time, Date.parse(last.updated));
  }
});

test("les favoris, le Dock et l’historique partagent une résolution par référence en lots bornés", async () => {
  const itemIDs = Array.from({ length: 3000 }, (_, i) => "id-" + i);
  let count = 0, pending = 0, peak = 0;
  const restored = await restorePortable({
    favoriteLists: [{ name: "Mix", itemIDs }, { name: "Mix", itemIDs: itemIDs.slice(10) }],
    dockSections: [{ id: "saga", name: "Saga", itemIDs }],
    history: [{ id: "id-1", seriesID: "id-2", seconds: 1, duration: 30, updated: "2026-01-02T10:00:00Z" }],
  }, async ref => {
    count++;
    peak = Math.max(peak, ++pending);
    await Promise.resolve();
    pending--;
    return ref;
  });
  assert.equal(count, itemIDs.length);
  assert.ok(peak <= 256);
  assert.deepEqual(restored.collections.Mix, itemIDs);
  assert.deepEqual(restored.sections.at(-1).keys, itemIDs);
});

test("une saison hors limites dans un ancien historique ne bloque pas la sauvegarde du profil", () => {
  const snapshot = capturePortable({
    favorites: {}, sections: [], viewed: {
      old: { time: 1e17, code: "S99999 · E100001", completed: true },
      good: { time: 1000, code: "S0 · E3" },
    }, progress: {}, keyRef: key => key, kindFor: () => "series",
  });
  assert.equal(snapshot.history[0].completed, true);
  assert.equal(snapshot.history[0].updated, "1970-01-01T00:00:00.000Z");
  assert.equal(snapshot.history[0].season, undefined);
  assert.equal(snapshot.history[0].episode, undefined);
  assert.equal(snapshot.history[1].season, 0);
  assert.equal(snapshot.history[1].episode, 3);
});

test("la date ISO d’une ancienne reprise l’emporte sur une lecture plus ancienne en millisecondes", async () => {
  const stamp = "2026-03-01T22:00:00+02:00";
  const recent = { time: stamp, resumable: true, duration: 900 };
  const old = { time: Date.parse(stamp) - 1000, completed: true, duration: 900 };
  for (const viewed of [{ old, recent }, { recent, old }]) {
    const snapshot = capturePortable({
      favorites: {}, sections: [], viewed, progress: { recent: 91 }, keyRef: () => "film", kindFor: () => "movie",
    });
    assert.equal(snapshot.history[0].updated, "2026-03-01T20:00:00.000Z");
    assert.equal(snapshot.history[0].completed, true);
    assert.equal((await restorePortable(snapshot, async key => key)).progress.film, 91);
  }
});

test("la reprise reste transférable si seule la fraction visionnée a pu être enregistrée", async () => {
  const film = { time: Date.parse("2026-12-10T12:00:00Z"), duration: 7200, fraction: 0.125, resumable: true };
  const marked = watchedEntry(film);
  assert.equal(unwatchedEntry(marked)?.time, 900);
  const state = capturePortable({
    favorites: {}, sections: [], keyRef: key => key, kindFor: () => "movie",
    viewed: { film, marked, exact: film, played: { ...film, completed: true, resumable: false },
      invalid: { ...film, fraction: 1.1 }, short: { ...film, fraction: 0.001 } },
    progress: { exact: 912 },
  });
  const result = await restorePortable(state, async key => key);
  assert.deepEqual({ ...result.progress }, { film: 900, exact: 912 });
  assert.equal(unwatchedEntry(result.viewed.marked)?.time, 900);
});
