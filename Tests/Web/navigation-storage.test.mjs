import test from "node:test";
import assert from "node:assert/strict";
import {storeGet, useStorageProfile} from "../../web/desktop.mjs";
import {readSections} from "../../web/dock-sections.mjs";

function storage(t, data) {
  globalThis.localStorage = {getItem:key=>data[key] === undefined ? null : JSON.stringify(data[key])};
  t.after(() => { delete globalThis.localStorage; useStorageProfile("principal"); });
}

test("un scalaire à la place des préférences ou des marques ne casse pas le démarrage", t => {
  storage(t, {"flux.web.preferences":"abîmé", "flux.web.viewed":false, "flux.web.recents":{}});
  assert.deepEqual(storeGet("preferences", {}), {});
  assert.deepEqual(storeGet("viewed", {}), {});
  assert.deepEqual(storeGet("recents", []), []);
});

test("la copie d’un profil importé reçoit les mêmes contrôles que le stockage principal", t => {
  storage(t, {"flux.web.import.junior": {preferences:[], viewed:42, collections:{Favoris:null, Bons:["a", 0], Vide:4}}});
  useStorageProfile("junior");
  assert.deepEqual(storeGet("preferences", {}), {});
  assert.deepEqual(storeGet("viewed", {}), {});
  assert.deepEqual(storeGet("collections", {Favoris:[]}), {Favoris:[], Bons:["a"], Vide:[]});
});

test("des entrées abîmées ne font pas disparaître les raccourcis et les recherches lisibles", t => {
  storage(t, {"flux.web.sections":[{id:"shortcuts"}, {id:"f",name:"Films",folder:true,keys:["1",null]}],
    "flux.web.raccourcis":["2",false], "flux.web.searches":[null,"",3,"Été"]});
  assert.deepEqual(readSections(), [
    {id:"shortcuts", name:"Raccourcis", folder:false, keys:["2"]},
    {id:"f", name:"Films", folder:true, keys:["1"]},
  ]);
  assert.deepEqual(storeGet("searches",[]), ["Été"]);
});

test("après création ou renommage seule la ligne écrite prend le focus", async t => {
  const {saveSections, focusFolderWhenReady} = await import("../../web/dock-sections.mjs");
  const calls = [];
  storage(t, {});
  globalThis.requestAnimationFrame = fn=>fn();
  t.after(() => { delete globalThis.requestAnimationFrame; });
  const button = {isConnected:true, focus:()=>calls.push("focus"), scrollIntoView:()=>calls.push("scroll")};
  const sections = [{id:"film", name:"Films", folder:true, keys:[]}];
  assert.equal(saveSections(sections, "film"), false);
  focusFolderWhenReady("film", button);
  assert.deepEqual(calls, []);
  globalThis.localStorage.setItem = ()=>{};
  assert.equal(saveSections(sections, "film"), true);
  focusFolderWhenReady("autre", button);
  assert.deepEqual(calls, []);
  focusFolderWhenReady("film", button);
  focusFolderWhenReady("film", button);
  assert.deepEqual(calls, ["scroll", "focus"]);
});

test("Sources et Bibliothèque ne recomptent la liste qu’après son remplacement", async () => {
  const {sourceCounts} = await import("../../web/settings.mjs");
  let reads = 0;
  const examples = ["movie","series","live"].map(value=>({get kind() {reads++; return value;}}));
  const items = Array.from({length:90000}, (_,i)=>examples[i%3]);
  assert.equal(sourceCounts(items).movie, 30000);
  assert.equal(sourceCounts(items).series, 30000);
  assert.equal(sourceCounts(items).live, 30000);
  assert.equal(reads, 90000);
  assert.equal(sourceCounts([{kind:"live"}]).movie, 0);
  assert.equal(sourceCounts().live, 0);
});

test("une collection importée sans liste par défaut reste utilisable après une nouvelle lecture", t => {
  storage(t, {"flux.web.collections": {Films:["un"]}});
  const lists = storeGet("collections", {Favoris:[]});
  assert.deepEqual(lists, {Favoris:[], Films:["un"]});
  lists.Favoris.push("autre");
  assert.deepEqual(storeGet("collections", lists).Favoris, []);
});

test("une date de lecture hors limites ne bloque ni la sauvegarde ni le changement de profil", async t => {
  const {capturePortable} = await import("../../web/personal-backup.mjs");
  const {createPersonalProfile,validatePersonalProfile} = await import("../../web/personal-library.mjs");
  const viewed = {a:{time:1e60,completed:true}, b:{time:253402300800000}, c:{time:123456}, d:{time:"Infinity"}};
  storage(t, {"flux.web.viewed":viewed,"flux.web.import.junior":{viewed}});
  for (const id of ["principal","junior"]) {
    useStorageProfile(id);
    const portableState = capturePortable({
      viewed:storeGet("viewed",{}), favorites:{}, sections:[], progress:{}, keyRef:key=>key,
    });
    const profile = validatePersonalProfile({...createPersonalProfile("Test",false,id),portableState});
    assert.deepEqual(profile.portableState.history.map(h=>Date.parse(h.updated)),[0,0,123456,0]);
    assert.ok(profile.portableState.history[0].completed);
  }
  assert.equal(viewed.a.time,1e60);
});
