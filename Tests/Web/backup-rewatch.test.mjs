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
