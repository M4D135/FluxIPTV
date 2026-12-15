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

test("chaque flux réattribué exige sa propre autorisation enfant, même pour deux versions du même film", async () => {
  const lib = createPersonalLibrary({ storage: storage() });
  const first = await projectCatalogue(rows, scope, lib, [], pause, signal);
  const next = rows.map((item, index) => ({ ...item, title: "Autre (2024) " + (index ? "4K" : "HD") }));
  const adult = await projectCatalogue(next, scope, lib, first.ledger, pause, signal);
  const [a, b] = next.map(item => adult.exactID(item.id));
  assert.notEqual(a, b);
  assert.equal(adult.stableID(next[0].id), adult.stableID(next[1].id));
  await lib.setParentalPIN("1234");
  const child = lib.addProfile("Enfant", true);
  lib.setAllowedIDs(child, [ref(a)]);
  await lib.switchProfile(child);
  const allowed = await projectCatalogue(next, scope, lib, adult.ledger, pause, signal);
  assert.deepEqual(allowed.rows, [next[0]]);
  assert.deepEqual(allowed.versions.variants(next[0].id), [next[0]]);
  assert.equal(allowed.versions.byID.has(next[1].id), false);
});

test("une représentation déjà enregistrée ne réintroduit pas une variante interdite dans l’index", async () => {
  const lib = createPersonalLibrary({ storage: storage() });
  const adult = await projectCatalogue(rows, scope, lib, [], pause, signal);
  await lib.setParentalPIN("1234");
  const child = lib.addProfile("Enfant", true);
  lib.setAllowedIDs(child, [ref(rows[0].id)]);
  await lib.switchProfile(child);
  const childView = await projectCatalogue(rows, scope, lib, adult.ledger, pause, signal);
  assert.deepEqual(childView.rows, [rows[0]]);
  assert.deepEqual(childView.versions.variants(rows[0].id), [rows[0]]);
  assert.equal(childView.versions.representative(rows[0].id), rows[0]);
});

test("un tri périmé ne livre aucun résultat même après la dernière tranche", async () => {
  const { sortedCatalogRows } = await import("../../web/profile-catalog.mjs");
  const sort = (a, b) => a - b;
  assert.equal((await sortedCatalogRows([2, 1], sort, pause, () => false)).length, 0);
  let calls = 0;
  const input = Array.from({ length: 1500 }, (_, i) => 1500 - i);
  const result = await sortedCatalogRows(input, sort, async () => { calls++; }, () => calls < 2);
  assert.equal(result.length, 0);
  assert.equal(input[0], 1500);
});

test("une ancienne variante ne ressuscite pas une reprise après la fin du film", () => {
  const aliases = new Map([["a", "b"]]);
  for (const [old, latest] of [["a", "b"], ["b", "a"]]) {
    const initial = { collections: {}, sections: [], recents: [], progress: { [old]: 80 },
      viewed: { [old]: { time: 10, resumable: true }, [latest]: { time: 20, completed: true, resumable: false } } };
    const merged = reconcileKeys(initial, aliases);
    assert.deepEqual(merged.progress, {});
    assert.equal(merged.viewed.b.completed, true);
    assert.deepEqual(reconcileKeys(merged, aliases), merged);
  }
});

test("une clé locale brute importée sans association ne réactive pas un favori ou une reprise", async () => {
  const library = createPersonalLibrary({ storage: storage() });
  const digest = "f".repeat(64), state = library.activeProfile.portableState;
  state.favoriteLists.push({ id: "local", kind: "movie", name: "Favoris", isDefault: true, itemIDs: [digest] });
  state.history.push({ id: digest, completed: false, seconds: 95, duration: 300, updated: "2026-01-02T10:00:00Z" });
  library.setPortableState(state);
  const preview = inspectReferences(library.exportBackup(), "", scope, () => true);
  assert.equal(preview.found, 0);
  const saved = await restorePortable(JSON.parse(preview.text).profiles[0].portableState, async id => id);
  assert.deepEqual(saved.collections.Favoris, ["unresolved:" + digest]);
  assert.equal(saved.progress[digest], undefined);
  assert.equal(saved.progress["unresolved:" + digest], 95);
});

test("deux clés de lecture devenues une même œuvre ne bloquent pas le changement de profil", async () => {
  const library = createPersonalLibrary({ storage: storage() });
  const target = library.addProfile("Autre");
  const old = { completed: true, time: 100 }, recent = { time: 200, duration: 600, resumable: true };
  for (const viewed of [{ old, recent }, { recent, old }]) {
    const state = capturePortable({
      favorites: {}, sections: [], viewed, progress: { recent: 75 },
      keyRef: () => ref("movie-1"), kindFor: () => "movie",
    });
    library.setPortableState(state);
    assert.equal(state.history.length, 1);
    assert.equal(state.history[0].seconds, 75);
    assert.equal(state.history[0].completed, true);
    assert.equal(state.history[0].updated, new Date(200).toISOString());
  }
  await library.switchProfile(target);
  assert.equal(library.activeProfileID, target);
});

test("le tri A-Z lit au plus une fois la clé de chaque titre et reste stable entre tranches", async t => {
  const input = Array.from({ length: 4200 }, (_, i) =>
    ({ id: "movie-" + i, title: "Épisode " + (i * 13 % 87), kind: "movie" }));
  const library = createPersonalLibrary({ storage: storage() });
  const catalog = await projectCatalogue(input, scope, library, [], pause, signal);
  const known = new Set(input), original = WeakMap.prototype.get;
  let reads = 0;
  t.after(() => { WeakMap.prototype.get = original; });
  WeakMap.prototype.get = function (key) {
    if (known.has(key)) reads++;
    return original.call(this, key);
  };
  const sorted = await catalog.sortedKind("movie", "az", pause, () => true);
  assert.ok(reads <= input.length, String(reads));
  const expected = [...input].sort((a, b) => Number(a.title.split(" ")[1]) - Number(b.title.split(" ")[1]));
  assert.deepEqual(sorted, expected);
  assert.equal(sorted[0], input[0]);
  assert.equal(await catalog.sortedKind("movie", "az", pause, () => true), sorted);
});

test("une source non associée reste inactive lorsque cette source est ouverte plus tard", async () => {
  const library = createPersonalLibrary({ storage: storage() });
  await library.setParentalPIN("1234");
  const child = library.addProfile("Jeune", true);
  library.setAllowedIDs(child, [ref("movie-1")]);
  library.hideGroup(scope, "Ancienne");
  const other = portableScope("b".repeat(64)), raw = library.exportBackup();
  for (const active of [other, undefined]) {
    const declined = inspectReferences(raw, "", active, () => true);
    assert.deepEqual(declined.aliases, [scope]);
    assert.deepEqual(JSON.parse(declined.text).profiles[1].allowedIDs, ["unresolved:" + ref("movie-1")]);
    assert.equal(JSON.parse(declined.text).profiles[0].hiddenGroups[0].sourceID, "unresolved:" + scope);
  }
  const target = createPersonalLibrary({ storage: storage() });
  await target.setParentalPIN("1234");
  target.importBackup(inspectReferences(raw, "", other, () => true).text);
  const paired = inspectReferences(target.exportBackup(), scope, other, () => true);
  assert.deepEqual(JSON.parse(paired.text).profiles[2].allowedIDs, [other + ":movie-1"]);
  await target.switchProfile(target.document.profiles[2].id);
  assert.equal(target.canPlay(ref("movie-1")), false);
});

test("une autorisation enfant annoncée absente ne s’active pas à la prochaine actualisation", async () => {
  const library = createPersonalLibrary({ storage: storage() });
  await library.setParentalPIN("1234");
  const child = library.addProfile("Jeune", true);
  library.setAllowedIDs(child, [ref("movie-1"), ref("movie-2")]);
  const paired = inspectReferences(library.exportBackup(), scope, scope, id => id === "movie-2");
  assert.deepEqual(JSON.parse(paired.text).profiles[1].allowedIDs, ["unresolved:" + ref("movie-1"), ref("movie-2")]);
  assert.equal(paired.missing, 1);
});

test("une autorisation accordée après l’import ne rend pas la sauvegarde invalide", async () => {
  const library = createPersonalLibrary({ storage: storage() });
  await library.setParentalPIN("1234");
  const child = library.addProfile("Jeune", true);
  library.setAllowedIDs(child, ["unresolved:" + ref("movie-1"), ref("movie-1")]);
  assert.deepEqual(library.document.profiles[1].allowedIDs, [ref("movie-1")]);
  assert.deepEqual(JSON.parse(library.exportBackup()).profiles[1].allowedIDs, [ref("movie-1")]);
});

test("un titre ajouté après un import sans association coexiste avec sa référence en attente", () => {
  const library = createPersonalLibrary({ storage: storage() });
  const active = ref("movie-1"), pending = "unresolved:" + active;
  library.createCollection("À revoir", [pending, active]);
  library.setOverride(pending, { title: "Autre source" });
  library.setOverride(active, { title: "Actuel" });
  const output = library.exportBackup();
  const saved = JSON.parse(output).profiles[0];
  assert.deepEqual(saved.collections[0].itemIDs, [pending, active]);
  assert.deepEqual(saved.overrides.map(o => [o.id, o.title]), [[pending, "Autre source"], [active, "Actuel"]]);
  for (const alias of ["", scope]) {
    const target = createPersonalLibrary({ storage: storage() });
    target.importBackup(inspectReferences(output, alias, scope, () => true).text);
    const copy = target.document.profiles[1];
    assert.equal(copy.overrides.length, 2);
    assert.deepEqual(copy.collections[0].itemIDs, copy.overrides.map(o => o.id));
    assert.equal(copy.collections[0].itemIDs.includes(active), alias === scope);
  }
});

test("un numéro autorisé puis réattribué ne donne pas accès à un titre sans variantes", async () => {
  const lib = createPersonalLibrary({ storage: storage() });
  await lib.setParentalPIN("1234");
  const child = lib.addProfile("Jeune", true);
  const items = [
    { id: "series-1", kind: "series", title: "Dessin animé" },
    { id: "live-2", kind: "live", title: "Jeunesse" },
    { id: "movie-3", kind: "movie", title: "Aventure", year: "2020" },
    { id: "movie-4", kind: "movie", title: "Comédie", tmdb: "123" },
  ];
  lib.setAllowedIDs(child, items.map(item => ref(item.id)));
  const adult = await projectCatalogue([...items, { id: "movie-5", kind: "movie", title: "Autre" }], scope, lib, [], pause, signal);
  await lib.switchProfile(child);
  const same = await projectCatalogue(items, scope, lib, adult.ledger, pause, signal);
  assert.deepEqual(same.rows, items);
  const replaced = items.map(i => ({ ...i, title: "Autre programme", tmdb: "456" }));
  const restricted = await projectCatalogue(replaced, scope, lib, same.ledger, pause, signal);
  assert.deepEqual(restricted.rows, []);
  assert.equal(restricted.versions.byID.size, 0);
  assert.equal(adult.ledger.length, items.length);
  await lib.switchProfile("principal", { pin: "1234" });
  const reviewed = await projectCatalogue(replaced, scope, lib, restricted.ledger, pause, signal);
  const revised = reviewed.exactID(items[0].id);
  assert.notEqual(revised, items[0].id);
  assert.ok(await lib.unlock("1234"));
  lib.setAllowedIDs(child, [ref(revised)]);
  await lib.switchProfile(child);
  const selected = await projectCatalogue(replaced, scope, lib, reviewed.ledger, pause, signal);
  assert.deepEqual(selected.rows, [replaced[0]]);
});

test("l’import garde deux autorisations absentes de sources différentes malgré le même numéro", async () => {
  const lib = createPersonalLibrary({ storage: storage() });
  await lib.setParentalPIN("1234");
  const child = lib.addProfile("Jeune", true), other = portableScope("b".repeat(64));
  const ids = [ref("movie-1"), other + ":movie-1"];
  lib.setAllowedIDs(child, ids);
  const mapped = inspectReferences(lib.exportBackup(), scope, other, () => false);
  assert.equal(mapped.missing, 2);
  lib.importBackup(mapped.text);
  const imported = lib.document.profiles.at(-1);
  assert.deepEqual(imported.allowedIDs, ids.map(id => "unresolved:" + id));
  assert.deepEqual(JSON.parse(lib.exportBackup()).profiles.at(-1).allowedIDs, ids);
});

test("une référence locale et sa copie déjà inactive restent distinctes à l’import", () => {
  const lib = createPersonalLibrary({ storage: storage() });
  const digest = "d".repeat(64);
  lib.createCollection("À revoir", [digest, "unresolved:" + digest]);
  const preview = inspectReferences(lib.exportBackup(), "", scope, () => false);
  lib.importBackup(preview.text);
  const ids = lib.document.profiles.at(-1).collections[0].itemIDs;
  assert.equal(new Set(ids).size, 2);
  assert.ok(ids.every(id => id.startsWith("unresolved:")));
});

test("les réattributions sont calculées par lots bornés sans inverser l’ordre des titres", async t => {
  const library = createPersonalLibrary({ storage: storage() });
  const input = Array.from({ length: 1025 }, (_, i) =>
    ({ id: "movie-" + i, title: "Film " + i, kind: "movie", year: "2024" }));
  const prior = input.map(item => [item.id, "old:" + item.id]);
  let pending = 0, peak = 0;
  const digest = crypto.subtle.digest.bind(crypto.subtle);
  t.mock.method(crypto.subtle, "digest", async (...args) => {
    peak = Math.max(peak, ++pending);
    try { return await digest(...args); } finally { pending--; }
  });
  const catalog = await projectCatalogue(input, scope, library, prior, pause, signal);
  assert.ok(peak > 1 && peak <= 128, String(peak));
  assert.deepEqual(catalog.rows, input);
  assert.equal(catalog.resolve(catalog.exactID(input[2].id)), input[2]);
  assert.equal(catalog.resolve(input[2].id), undefined);
  assert.equal(catalog.resolve(catalog.stableID(input[2].id)), input[2]);
});

test("une projection annulée pendant une réattribution ne démarre pas le lot suivant", async t => {
  const library = createPersonalLibrary({ storage: storage() });
  const input = Array.from({ length: 2048 }, (_, i) =>
    ({ id: "movie-" + i, title: "Film " + i, kind: "movie", year: "2024" }));
  const prior = input.map(item => [item.id, "old:" + item.id]);
  const job = new AbortController();
  const digest = crypto.subtle.digest.bind(crypto.subtle);
  const started = t.mock.method(crypto.subtle, "digest", async (...args) => {
    const value = await digest(...args);
    job.abort();
    return value;
  });
  await assert.rejects(projectCatalogue(input, scope, library, prior, pause, job.signal), { name: "AbortError" });
  assert.ok(started.mock.callCount() > 0 && started.mock.callCount() <= 128);
});

test("la reprise propre à un montage conserve sa dernière lecture pendant une nouvelle migration", () => {
  const aliases = new Map([["a", "b"]]);
  const physical = new Map([["a", { ref: "version-a", separate: "alone" }], ["b", { ref: "version-b", separate: "other" }]]);
  const initial = { collections: {}, sections: [], recents: [], progress: { a: 120, b: 40 },
    viewed: { a: { time: 100, duration: 900, resumable: true }, b: { time: 120, duration: 600, resumable: true },
      alone: { time: 200, duration: 900, completed: true, resumable: false } } };
  const ended = reconcileKeys(initial, aliases, physical);
  assert.deepEqual(ended.progress, { b: 40 });
  assert.equal(ended.viewed.alone.time, 200);
  initial.viewed.alone = { time: 80, duration: 900, resumable: true };
  initial.progress.alone = 50;
  const recent = reconcileKeys(initial, aliases, physical);
  assert.deepEqual(recent.progress, { b: 40, alone: 120 });
  assert.equal(recent.viewed.alone.time, 100);
  assert.deepEqual(reconcileKeys(recent, aliases, physical), recent);
});
