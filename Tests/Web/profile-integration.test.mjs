import test from "node:test";
import assert from "node:assert/strict";
import {createPersonalLibrary} from "../../web/personal-library.mjs";
import {capturePortable,restorePortable,inspectReferences,portableScope} from "../../web/personal-backup.mjs";
import {reconcileKeys} from "../../web/profile-aliases.mjs";
import {catalogueDelta} from "../../web/catalog-observations.mjs";
import {profileStorageKey} from "../../web/desktop.mjs";
import {projectCatalogue} from "../../web/profile-catalog.mjs";
const scope=portableScope("a".repeat(64)), ref=id=>scope+":"+id;
function storage(){const m=new Map();return {getItem:k=>m.get(k),setItem:(k,v)=>m.set(k,v)};}
const pause=async()=>{}, signal=new AbortController().signal;
const rows=["movie-7","movie-1"].map((id,n)=>({id,kind:"movie",title:"Épreuve ("+2020+") "+(n?"HD":"4K"),group:"Essais",url:"https://media.invalid/"+id}));
test("les choix de profil gardent les anciennes clés du profil principal et isolent les écritures des autres profils",()=>{
  assert.equal(profileStorageKey("viewed","principal"),"flux.web.viewed");
  assert.notEqual(profileStorageKey("viewed","junior"),profileStorageKey("viewed","principal"));
  assert.equal(profileStorageKey("tmdb-key","junior"),profileStorageKey("tmdb-key","principal"));
});
test("la projection filtre les variantes avant regroupement et garde la reprise quand la représentante disparaît après relancement",async()=>{
  const lib=createPersonalLibrary({storage:storage()});
  const first=await projectCatalogue(rows,scope,lib,[],pause,signal);
  assert.equal(first.collapse(rows).length,1); assert.equal(first.stableID("movie-7"),"movie-1");
  const second=await projectCatalogue([rows[0]],scope,lib,JSON.parse(JSON.stringify(first.ledger)),pause,signal);
  assert.equal(second.stableID("movie-7"),"movie-1"); assert.equal(second.resolve("movie-1").id,"movie-7");
  lib.setOverride(ref("movie-1"),{title:"Titre corrigé"});
  const corrected=await projectCatalogue(rows,scope,lib,first.ledger,pause,signal);
  assert.equal(corrected.byID.get("movie-7").title,"Titre corrigé"); assert.equal(corrected.byID.get("movie-7").url,rows[0].url);
  assert.match(rows[0].title,/Épreuve/);
  lib.hideItems([ref("movie-1")]);
  const hidden=await projectCatalogue(rows,scope,lib,first.ledger,pause,signal);
  assert.deepEqual(hidden.rows,[]);
});
test("l’ancienne variante garde l’historique le plus récent, les favoris et le Dock sans double migration",()=>{
  const initial={collections:{Favoris:["a","b","absent"]},sections:[{id:"s",keys:["a"]}],recents:["a"],viewed:{a:{time:20,resumable:true},b:{time:10,completed:true}},progress:{a:65,b:51}};
  const aliases=new Map([["a","b"]]), result=reconcileKeys(initial,aliases);
  assert.equal(result.progress.b,65);assert.ok(result.viewed.b.completed);assert.deepEqual(result.collections.Favoris,["b","absent"]); assert.deepEqual(result.sections[0].keys,["b"]);
  assert.deepEqual(reconcileKeys(result,aliases),result);
});
test("la sauvegarde conserve les positions, le Dock, les références absentes et exige une association explicite, même pour la même source",async()=>{
  const lib=createPersonalLibrary({storage:storage()}), orphan="f".repeat(64), target=scope;
  const state=capturePortable({favorites:{Favoris:["a",orphan]},sections:[{id:"shortcuts",name:"Raccourcis",keys:["a"]}],viewed:{a:{completed:false,time:33,resumable:true,duration:200}},progress:{a:85},keyRef:k=>k==="a"?ref("movie-7"):undefined,kindFor:()=>"movie"});
  lib.setPortableState(state);const raw=lib.exportBackup();
  const declined=inspectReferences(raw,"",target,()=>true), chosen=inspectReferences(raw,scope,target,id=>id==="movie-7");
  assert.equal(declined.found,0); assert.equal(chosen.found,1); assert.equal(chosen.missing,1);
  assert.ok(!JSON.parse(declined.text).profiles[0].portableState.history[0].id.startsWith(scope));
  const restored=await restorePortable(JSON.parse(chosen.text).profiles[0].portableState,async k=>k===ref("movie-7")?"a":k);
  assert.equal(restored.progress.a,85);assert.equal(restored.viewed.a.duration,200);assert.deepEqual(restored.sections[0].keys,["a"]);
});
test("le bilan n’annonce rien au premier catalogue ni sur un relevé vide et conserve un bilan non acquitté",()=>{
  const a=catalogueDelta(null,["a","b"]); assert.deepEqual(a.added,[]);assert.equal(catalogueDelta(a,[]),a);
  const b=catalogueDelta(a,["b","c"]);assert.deepEqual(b.added,["c"]);assert.deepEqual(b.removed,["a"]);assert.equal(catalogueDelta(b,["b","c"]),b);
});
test("un numéro de flux réattribué ne récupère pas l’identité de l’ancien film",async()=>{
  const lib=createPersonalLibrary({storage:storage()});
  const first=await projectCatalogue(rows,scope,lib,[],pause,signal);
  const a={...rows[1],title:"Autre œuvre (2023) HD"};
  const next=await projectCatalogue([a,rows[0]],scope,lib,first.ledger,pause,signal);
  assert.notEqual(next.stableID(a.id),a.id);assert.equal(next.resolve(a.id)?.title,rows[0].title);
  assert.equal(next.resolve(next.stableID(a.id))?.title,a.title);
});

test("deux anciennes reprises de montages différents restent consultables après regroupement",()=>{
  const initial={collections:{},sections:[],recents:[],viewed:{a:{duration:900,time:"2026-07-14T20:00:00Z"},b:{duration:600,time:1}},progress:{a:95,b:50}};
  const physical=new Map([["a",{ref:ref("movie-9"),separate:ref("version-movie-9")}],["b",{ref:ref("movie-8"),separate:ref("version-movie-8")}]]);
  const merged=reconcileKeys(initial,new Map([["a","b"]]),physical);
  assert.equal(merged.progress[ref("version-movie-9")],95);assert.equal(merged.progress.b,50);
  assert.equal(merged.viewed.b.physicalID,ref("movie-8"));
  const equal=reconcileKeys({...initial,viewed:{a:initial.viewed.a,b:{duration:900,time:1}}},new Map([["a","b"]]),physical);
  assert.equal(equal.progress.b,95);
});

test("la grille réutilise les versions d’une liste stable et abandonne une recherche interrompue",async()=>{
  const lib=createPersonalLibrary({storage:storage()});
  const channels=Array.from({length:2500},(_,i)=>({id:"live-"+i,kind:"live",title:"Chaîne "+i,group:"TV"}));
  const catalog=await projectCatalogue([...rows,...channels],scope,lib,[],pause,signal);
  let pauses=0, active=true;
  const list=catalog.byKind.live, current=()=>active;
  const stale=await catalog.collapseAsync(list,async()=>{pauses++;active=false;},current);
  assert.deepEqual(stale,[]);
  assert.equal(pauses,1);
  active=true;
  assert.equal(await catalog.collapseAsync(list,pause,current),list);
  const movies=catalog.byKind.movie;
  const once=await catalog.collapseAsync(movies,pause,current);
  assert.deepEqual(once,[movies[0]]);
  assert.equal(await catalog.collapseAsync(movies,pause,current),once);
  const sorted=await catalog.sortedKind("movie","az",pause,current);
  const ordered=await catalog.collapseAsync(sorted,pause,current);
  assert.deepEqual(ordered,[sorted[0]]);
  assert.equal(await catalog.collapseAsync(sorted,pause,current),ordered);
  const mutable=[...movies];
  assert.deepEqual(await catalog.collapseAsync(mutable,pause,current),[movies[0]]);
  mutable.reverse();
  assert.deepEqual(await catalog.collapseAsync(mutable,pause,current),[movies[1]]);
  active=false;
  assert.deepEqual(await catalog.collapseAsync(movies,pause,current),[]);
});

test("un relevé identique garde le bilan sans réindexer les 90 000 titres",()=>{
  const ids=Array.from({length:90000},(_,i)=>"movie-"+i);
  const old={ids,added:["movie-4"],removed:[],observed:123};
  const fresh=ids.slice();
  fresh[Symbol.iterator]=()=>{throw Error("un relevé inchangé a été entièrement réindexé");};
  assert.equal(catalogueDelta(old,fresh),old);
  assert.equal(catalogueDelta(old,["movie-0",...ids]),old);
  const change=catalogueDelta(old,["movie-0","movie-0","movie-1","movie-new"]);
  assert.deepEqual(change.added,["movie-new"]);
  assert.deepEqual(change.ids,["movie-0","movie-1","movie-new"]);
  assert.equal(change.removed.length,89998);
});
