import { firstEpisode, historyKeys, trimHistory } from "../../web/watched.mjs";
import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { runInNewContext } from "node:vm";

// Run only the list handlers, without booting the page, storage or a player.
const app = await readFile(new URL("../../web/app.mjs", import.meta.url), "utf8");
function handlers(state, ...names) {
  for (const name of names) {
    const source = app.match(new RegExp("^(?:async )?function " + name + "\\([^]*?^}", "m"));
    assert.ok(source, name);
    runInNewContext('"use strict";\n' + source[0], state);
  }
  return state;
}
function delayed() {
  let resolve;
  return {promise: new Promise(done => { resolve = done; }), resolve};
}
const nothing = () => {};
const titles = title => ({items:[{title, group:"films"}]});
function setup() {
  const renders = [], saved = [];
  const state = {
    AbortController, source: titles("avant"), loading: null, restoring: false,
    refreshJob: null, listDate: 1, nowPlaying: null,
    document:{visibilityState:"visible"}, route:()=>"films", prefs:{}, isDue:()=>true, isDueWhileOpen:()=>true,
    openLoading:()=>({finish:nothing, end:nothing}), sameKey:nothing,
    render:()=>renders.push(state.projection?.rows[0].title), keepList:read=>saved.push(read.items[0].title),
    notice:()=>{throw Error("unexpected alert");}, uiText:s=>s, keptOrTold:nothing,
    projection:{rows:titles("avant").items}, projectionJob:null, indexed:null, visibleItems:[],
    itemKeys:new Map(), itemHistoryKeys:new Map(), homePicks:null, resultSelection:null, shelfCache:new Map(),
    observeSeriesJob:null, sourceScope:()=>"test", observationKey:()=>"test", library:{}, pause:nothing,
    readObservation:async()=>[], observation:null, recordObservation:async()=>({added:[]}),
    projectCatalogue:async rows=>({rows, ledger:[], collapse:items=>items, stableID:id=>id}),
    migrateVariantKeys:nothing, observeFollowed:nothing, forgetLocales:nothing, prepareIndex:nothing,
    homeDetails:new Map(), homeProgrammes:new Map(), metadataCache:new Map(), guideCache:new Map(),
    homeContent:null, currentRows:[], homeRestJob:null,
    renders, saved,
  };
  return handlers(state, "rebuildProjection", "silentListRefresh", "refresh");
}

test("Actualiser annule la lecture silencieuse, même si le fournisseur finit par répondre", async () => {
  const s = setup(), late = delayed();
  let signal;
  s.source.refresh = token => { signal = token; return late.promise; };
  const stale = s.silentListRefresh();
  s.source.refresh = async () => titles("manuel");
  await s.refresh();
  late.resolve(titles("périmé"));
  await stale;
  assert.ok(signal.aborted);
  assert.equal(s.source.items[0].title, "manuel");
  assert.deepEqual(s.saved, ["manuel"]);
});

test("l’ancien catalogue reste utilisable jusqu’au dessin du nouveau", async () => {
  const s = setup(), projecting = delayed(), ready = delayed();
  s.source.refresh = async () => titles("après");
  const project = s.projectCatalogue;
  s.projectCatalogue = async rows => { projecting.resolve(); await ready.promise; return project(rows); };
  const done = s.silentListRefresh();
  await projecting.promise;
  assert.equal(s.projection?.rows[0].title, "avant");
  assert.equal(s.source.items[0].title, "avant");
  assert.deepEqual(s.renders, []);
  ready.resolve();
  await done;
  assert.deepEqual(s.renders, ["après"]);
  assert.deepEqual(s.saved, ["après"]);
});

test("un relevé retardé ne remplace pas celui du nouveau profil", async () => {
  const s = setup(), entered = delayed(), late = delayed();
  s.recordObservation = () => { entered.resolve(); return late.promise; };
  const obsolete = s.rebuildProjection(true);
  await entered.promise;
  s.recordObservation = async () => ({added:["nouveau"]});
  await s.rebuildProjection(true);
  late.resolve({added:["ancien"]});
  await obsolete;
  assert.deepEqual(s.observation.added, ["nouveau"]);
});

test("une projection impossible ou une liste partielle ne détruit pas la liste affichée", async () => {
  const s = setup();
  s.source.refresh = async () => titles("illisible");
  s.projectCatalogue = async () => { throw Error("illisible"); };
  await s.silentListRefresh();
  assert.equal(s.refreshJob, null);
  s.source.refresh = async () => ({...titles("partiel"), partial:true});
  await s.silentListRefresh();
  assert.equal(s.projection.rows[0].title, "avant");
  assert.equal(s.source.items[0].title, "avant");
  assert.deepEqual(s.renders, []);
  assert.deepEqual(s.saved, []);
});

test("une écriture dépassée ne peut ni remplacer la liste ni effacer la date de la suivante", async () => {
  const started = delayed(), late = delayed();
  let signal;
  const s = handlers({
    AbortController, canSaveSource:true, source:titles("ancienne"), keepJob:null,
    hasSavedSource:async()=>true, installedRelease:async()=>({build:1}),
    recordRestoreCause:nothing, markSourceKept:nothing, keptCatalogue:async()=>null, listDate:1,
    saveCatalogue:async (list, build, token) => {
      if (list.items[0].title === "nouvelle") return 42;
      signal = token;
      started.resolve();
      return late.promise;
    },
  }, "keepList");
  const old = s.keepList(s.source);
  await started.promise;
  s.source = titles("nouvelle");
  await s.keepList(s.source);
  late.resolve(null);
  await old;
  assert.equal(s.listDate, 42);
  assert.ok(signal.aborted);
});

test("une fiche ou un programme tardif ne repeuple pas le cache après un changement de source", async () => {
  for (const kind of ["movie","live"]) {
    const late = delayed();
    let run;
    const s = handlers({
      AbortController, setTimeout:fn=>{run = fn;}, clearTimeout:nothing,
      source:{details:()=>late.promise, programmes:()=>late.promise}, route:()=>"accueil",
      homeDetails:new Map(), homeProgrammes:new Map(), homeRestJob:null, homeRest:null, resumeJob:null,
      sayProgramme:nothing, sayHome:nothing, stopPreview:nothing, previewItem:nothing,
      tileFacts:nothing, rememberGuide:nothing,
    }, "homeProgramme","restOnTile");
    s.restOnTile({item:{id:"7",kind}}, {isConnected:true, querySelector:nothing});
    const result = run();
    s.homeRestJob.abort();
    s.source = {};
    late.resolve(kind === "movie" ? {year:"2020"} : []);
    await result;
    assert.equal(s.homeDetails.size + s.homeProgrammes.size, 0, kind);
  }
});

test("une reprise lente ne lance pas un épisode après déplacement sur une autre tuile", async () => {
  const tile = {isConnected:true}, played = [], late = delayed(), entered = delayed();
  const s = handlers({
    AbortController, setTimeout, clearTimeout, READING:5000, resumeJob:null, viewGeneration:1,
    source:{episodes:()=>{entered.resolve(); return late.promise;}}, route:()=>"accueil",
    document:{activeElement:tile, querySelector:()=>null}, $:()=>({textContent:""}), sayHome:nothing,
    uiText:value=>value, keyFor:async item=>item.id, episodeOrder:items=>items, permitted:()=>true,
    resumeCandidates:items=>items, openPlayer:item=>played.push(item), openItem:item=>played.push(item),
  }, "resumeEpisode");
  const reading = s.resumeEpisode({item:{id:"series"}, resume:"episode"}, tile);
  await entered.promise;
  s.document.activeElement = {};
  late.resolve([{id:"episode"}]);
  await reading;
  assert.deepEqual(played, []);
});

function smartShelf() {
  const films = Array.from({length:2048}, (_, n) => ({id:n, kind:"movie", title:"Film " + n}));
  const rule = {id:"rule",kind:"movie",query:{watched:"any"},order:"provider"};
  let checked = 0;
  const state = handlers({
    projection:{byKind:{movie:films}, collapse:items=>items},
    library:{activeProfile:{collections:[], smartShelves:[rule]}},
    shelfCache:new Map(), pause:async()=>{}, storeGet:()=>[], matchesQuery:()=>{checked++; return true;},
  }, "folderItems");
  return {state, rule, checked:()=>checked, films};
}

test("l’accueil et le dock partagent une seule évaluation du dossier en cours", async () => {
  const {state, films, checked} = smartShelf();
  const [dock, home] = await Promise.all([state.folderItems("rule"), state.folderItems("rule")]);
  assert.equal(checked(), films.length);
  assert.equal(dock, home);
  assert.equal(home.length, films.length);
});

test("une indexation de l’ancien profil ne remplit jamais le cache du suivant", async () => {
  const {state, rule, checked} = smartShelf();
  const waiting = delayed();
  rule.query.watched = "seen";
  state.indexItems = ()=>waiting.promise;
  const old = state.folderItems("rule");
  state.projection = {byKind:{movie:[]}};
  state.shelfCache = new Map();
  waiting.resolve();
  assert.equal((await old).length, 0);
  assert.equal(checked(), 0);
  assert.equal(state.shelfCache.size, 0);
});

test("les nouvelles tuiles lisent les étoiles à jour sans relire le dock pour chaque titre", () => {
  let reads = 0;
  const s = handlers({ favorites:{Favoris:["un"]}, starCache:null,
    pinnedKeys:()=>{ reads++; return ["dock"]; },
    document:{querySelectorAll:()=>[]},
  }, "starKeys", "showStar", "updateStars");
  for (let i=0; i<100; i++) assert.ok(s.starKeys().has("dock"));
  assert.equal(reads, 1);
  s.favorites.Favoris.push("ajout");
  s.updateStars();
  assert.ok(s.starKeys().has("ajout"));
  s.favorites = {Favoris:["autre"]};
  assert.ok(!s.starKeys().has("ajout"));
  assert.ok(s.starKeys().has("autre"));
  assert.equal(reads, 3);
});

test("À chaque démarrage attend la liste locale et respecte l’annulation ou un changement de source", async () => {
  for (const action of ["launch", "cancel", "switch", "manual"]) {
    const s = setup(), ready = delayed();
    let calls = 0, cancel;
    const kept = {savedAt:Date.now()};
    const local = {...titles("gardée"), refresh:async()=>{ calls++; return {}; }};
    Object.assign(s, {
      source:null, prefs:{listRefresh:action === "manual" ? "manual" : "launch"},
      document:{querySelector:()=>null}, $:()=>({}), route:()=>"accueil", listAge:()=>Infinity,
      openLoading:stop=>{ cancel = stop; return {show:nothing, end:nothing}; },
      savedSource:async()=>({}), vaultMirrorSource:nothing, installedRelease:async()=>({build:1}),
      keptCatalogue:async()=>({...kept, read:async()=>{ if (action === "cancel") cancel(); return kept; }}),
      openPlaylist:async()=>({source:local, key:"fixture", kept:true}), clearRestoreCause:nothing,
      setSource:origin=>{s.source=origin; return ready.promise;},
    });
    handlers(s, "restoreSource");
    await s.restoreSource();
    assert.equal(s.source, local);
    assert.equal(s.restoring, false);
    assert.equal(calls, 0);
    if (action === "switch") s.source = {...local};
    ready.resolve();
    await ready.promise;
    assert.equal(calls, action === "launch" ? 1 : 0, action);
  }
});

test("une sélection tardive ne mélange pas les favoris de deux sources ou profils", async () => {
  for (const change of ["source","profile","none"]) {
    let actions, saved, draws = 0;
    const pending = delayed();
    const s = handlers({
      source:{}, library:{activeProfileID:"principal",activeProfile:{collections:[]}},
      favorites:{Favoris:["gardé"]}, resultSelection:new Map([["id", {}]]), previousSelectionAction:null,
      openPersonalList:(_title,_items,_open,list)=>{actions = new Map(list);return {box:{open:true}};},
      storePut:(_key,value)=>{saved = value; return true;}, openItem:nothing, uiText:value=>value,
      keyFor:()=>pending.promise, profileChanged:()=>{draws++;},
    }, "selectionTools");
    s.selectionTools();
    const done = actions.get("Ajouter aux favoris")();
    if (change === "source") s.source = {};
    if (change === "profile") s.library.activeProfileID = "autre";
    pending.resolve("ajout");
    await done;
    if (change === "none") {
      assert.deepEqual([...saved.Favoris], ["gardé","ajout"]);
      s.previousSelectionAction();
      assert.deepEqual([...saved.Favoris], ["gardé"]);
      assert.equal(draws, 1);
    } else {
      assert.equal(saved, undefined, change);
      assert.equal(draws, 0);
      assert.equal(s.previousSelectionAction, null);
    }
  }
});

test("une sauvegarde interrompue n’écrase jamais le profil arrivé pendant l’indexation", async () => {
  for (const change of ["source","profile","projection"]) {
    const ready = delayed(), writes = [];
    const s = handlers({
      source:{}, projection:{}, library:{activeProfileID:"a",setPortableState:snapshot=>writes.push(snapshot)},
      indexItems:()=>ready.promise, uiText:value=>value, favorites:{}, viewed:{}, readSections:()=>[],
      capturePortable:()=>({}), storeGet:nothing, trackSettings:nothing,
    }, "captureCurrentProfile");
    const save = s.captureCurrentProfile();
    if (change === "profile") s.library.activeProfileID = "b";
    else s[change] = {};
    ready.resolve(new Map());
    await assert.rejects(save, /Impossible de garder les modifications/);
    assert.deepEqual(writes, []);
  }
});

test("le filtre de langue et le tri des Films ne vident pas la TV et reviennent avec Retour", () => {
  const s = handlers({
    byRoom:new Map(), regionPreferences:{}, normalizeCatalogQuery:()=>({watched:"any"}),
    query:"", categoryQuery:"", subgroup:"Comédie", sublist:"", page:0, lastFocus:"7",
    activeScope:"films", selectedRegions:[], folded:false, sortOrder:"recent",
    activeQuery:{watched:"seen"},queryLanguages:["fr"],
  }, "rememberRoom", "readRoom");
  s.rememberRoom("films");
  s.readRoom("direct");
  assert.equal(s.queryLanguages.length, 0);
  assert.equal(s.activeQuery.watched, "any");
  assert.equal(s.sortOrder, "");
  s.readRoom("films");
  assert.deepEqual(s.queryLanguages, ["fr"]);
  assert.equal(s.activeQuery.watched, "seen");
  assert.equal(s.sortOrder, "recent");
});

test("ouvrir le dossier du dock préserve la catégorie et la sélection de l’écran quitté", () => {
  const s = handlers({
    rooms:{films:{kind:"movie"},series:{kind:"series"}}, route:()=>"films",
    byRoom:new Map(), regionPreferences:{}, normalizeCatalogQuery:()=>({}), location:{hash:"films"},
    query:"", categoryQuery:"", subgroup:"Comédie", sublist:"", page:0, lastFocus:"7",
    activeScope:"films", selectedRegions:[], folded:false, sortOrder:"", activeQuery:{},queryLanguages:[],
  }, "rememberRoom", "readRoom", "openDockFolder");
  s.openDockFolder({kind:"series",id:"suite",personal:true},new Map());
  s.rememberRoom("films");
  s.readRoom("favoris");
  assert.equal(s.sublist,"personal:suite");
  assert.equal(s.activeScope,"series");
  s.readRoom("films");
  assert.equal(s.subgroup,"Comédie");
  assert.equal(s.sublist,"");
  assert.equal(s.lastFocus,"7");
});

test("un raccourci depuis le panneau Favoris ne laisse pas sa visite dans l’historique", () => {
  for (const [action, expected] of [["series",["#accueil","#films","#series"]],["home",["#accueil"]]]) {
    const stack = ["#accueil","#films","#films"];
    let draws = 0;
    const history = {
      state:{fluxCollection:true},
      replaceState(state, _title, url) {this.state=state; if(url) stack[stack.length-1]=url;},
      go(delta) {stack.splice(stack.length+delta);},
    };
    const s = handlers({
      loading:null, history, roomHistory:["accueil"], route:()=>stack.at(-1).slice(1),
      document:{querySelectorAll:()=>[{close:nothing}]},
      location:{set hash(path){stack.push("#"+path); history.state=null;}},
      changeRoom:()=>{draws++;},
    }, "executeRemoteAction");
    assert.equal(s.executeRemoteAction(action), true);
    assert.deepEqual(stack, expected);
    assert.equal(draws, action === "series" ? 1 : 0);
    assert.ok(!history.state?.fluxCollection);
  }
});

test("le guide propose aujourd’hui et demain en heure locale et exclut une fin à minuit", t => {
  const prior = process.env.TZ;
  process.env.TZ = "Europe/Paris";
  t.after(() => { if (prior === undefined) delete process.env.TZ; else process.env.TZ = prior; });
  let run;
  const fields = {}, rows = [];
  class LocalDate extends Date {
    static now() { return Date.parse("2026-03-28T23:30:00Z"); }
    constructor(time = LocalDate.now()) { super(time); }
  }
  const midnight = new LocalDate("2026-03-29T00:00:00").getTime();
  const panel = {
    body:{prepend:nothing,append:nothing}, action:(_name,fn)=>{run=fn;},
    field:(name,value="")=>fields[name]={value},
  };
  const s = handlers({
    Date:LocalDate, uiText:value=>value, openItem:nothing, openPersonalList:()=>panel,
    el:()=>({children:rows,replaceChildren:nothing,append:value=>rows.push(value)}), button:value=>value,
    guideCache:new Map([["id",[
      {start:midnight-60000,end:midnight,title:"veille"},
      {start:midnight-60000,end:midnight+60000,title:"en cours"},
    ]]]),
    projection:{byID:new Map([["id",{title:"TV"}]])}, permitted:()=>true,
    interfaceLocale:"fr", normalized:value=>value,
  }, "programmeSearch");
  s.programmeSearch();
  assert.equal(fields.Du.value,"2026-03-29");
  assert.equal(fields.Au.value,"2026-03-30");
  run();
  assert.equal(rows.length,1);
  assert.match(rows[0],/en cours$/);
});

test("en Fluide les tuiles d’accueil ne chargent ni le fond du titre ni celui de la fiche", async () => {
  for (const light of [true,false]) {
    const backgrounds = [];
    let run;
    const s = handlers({
      AbortController, setTimeout:fn=>{run=fn;}, clearTimeout:nothing, fluid:()=>light,
      homeRest:null, homeRestJob:null, homeDetails:new Map(), homeProgrammes:new Map(),
      source:{details:async()=>({backdrop:"fiche"})}, route:()=>"accueil", resumeJob:null,
      sayHome:nothing, stopPreview:nothing, tileFacts:nothing, homeLook:()=>"films",
      dress:(_room,image)=>backgrounds.push(image),
    }, "restOnTile");
    s.restOnTile({item:{kind:"movie",id:"a",backdrop:"tuile"}}, {isConnected:true});
    await run();
    assert.deepEqual(backgrounds,light ? [] : ["tuile","fiche"]);
  }
});

test("deux ouvertures des filtres ne superposent pas de panneaux après une lecture lente", async () => {
  for (const action of ["repeat","move","close"]) {
    const ready = delayed(), dialog = {open:true};
    let count = 0;
    const s = handlers({
      projection:{byKind:{movie:Array(1024).fill({})}}, viewGeneration:1, filterRequest:0,
      source:{}, library:{activeProfile:{}}, sameKey:nothing, document:{activeElement:{}},
      frontDialog:()=>dialog.open ? dialog : null, route:()=>"films", localeFor:()=>"fr", localeName:x=>x,
      query:"", queryLanguages:[], activeQuery:{}, filterPanel:()=>count++, pause:()=>ready.promise,
    }, "openFilters");
    const calls = [s.openFilters("movie","films")];
    if (action === "repeat") calls.push(s.openFilters("movie","films"));
    if (action === "move") s.document.activeElement = {};
    if (action === "close") dialog.open = false;
    ready.resolve();
    await Promise.all(calls);
    assert.equal(count, action === "repeat" ? 1 : 0, action);
  }
});

test("une lecture en attente ne consulte pas une projection retirée par les outils du profil", async () => {
  const ready = delayed();
  const s = handlers({
    source:{}, projection:{}, viewGeneration:0, playRequest:0, pendingChannel:null, playDialog:{open:true},
    permitted:()=>!!s.projection, keyFor:()=>ready.promise, storeGet:()=>({}),
    playableKey:()=>assert.fail("projection retirée"),
  }, "openPlayer");
  const launch = s.openPlayer({kind:"movie",id:"a"});
  s.projection = null;
  ready.resolve("a");
  await launch;
});

test("fermer le lecteur pendant un changement de chaîne empêche sa réouverture avant l’événement close", async () => {
  const ready = delayed();
  const s = handlers({
    source:{}, viewGeneration:0, playRequest:0, pendingChannel:null, playDialog:{open:true},
    permitted:()=>true, keyFor:()=>ready.promise, storeGet:()=>({}), playableKey:()=>"a",
    startPlayer:()=>assert.fail("lecteur rouvert"),
  }, "openPlayer");
  const launch = s.openPlayer({kind:"live",id:"a"});
  s.playDialog.open = false;
  ready.resolve("a");
  await launch;
});

test("les variantes sont préparées par lots bornés sans changer l’ordre des clés ni poursuivre après annulation", async () => {
  for (const cancel of [true,false]) {
    const ids = Array.from({length:400},(_,i)=>"f"+i), job = new AbortController();
    const catalog = {
      ledger:ids.map(id=>[id,"work"]), resolve:id=>({id,kind:"movie"}), stableID:()=>ids[0],
    };
    let reads = 0, pending = 0, peak = 0, keys;
    const s = handlers({
      viewed:{}, recent:["f1"], favorites:{Favoris:[]}, readSections:()=>[], storeGet:()=>({}),
      sourceKey:"fixture", itemReference:(_scope,id)=>id,
      digest:async key=>{ reads++; peak=Math.max(peak,++pending); await Promise.resolve(); pending--; return key.split("\n")[1]; },
      pause:()=>{if(cancel) job.abort();},
      reconcileKeys:(_before, aliases)=>{keys=[...aliases.keys()]; return {};},
    }, "migrateVariantKeys");
    await s.migrateVariantKeys(catalog, job);
    assert.ok(peak > 1 && peak <= 256, "concurrence bornée : " + peak);
    if (cancel) {
      assert.equal(keys, undefined);
      assert.ok(reads<=128);
    } else {
      assert.equal(reads, ids.length);
      assert.deepEqual(keys, ids.slice(1));
    }
  }
});

test("le bouton Favoris est utilisable avant l’index et seul son compteur encore visible est complété", async () => {
  for (const active of [true,false]) {
    const ready = delayed(), count = {textContent:""};
    const s = handlers({
      savedKeys:()=>["film","tv"], uiText:x=>x, sublist:"",subgroup:"série",
      indexItems:()=>ready.promise, sideRow:(_label,click)=>({click,querySelector:()=>count}),
    }, "favoriteRow");
    const row = s.favoriteRow("movie",fn=>fn(),()=>active);
    row.click();
    assert.equal(s.sublist,"Favoris");
    assert.equal(s.subgroup,"");
    ready.resolve(new Map([["film",{kind:"movie"}],["tv",{kind:"live"}]]));
    await ready.promise;
    assert.equal(count.textContent,active ? "1" : "");
  }
});

test("l’accueil affiche ses titres pendant que le dock prépare encore les clés", async () => {
  const keys = delayed(), draws = [];
  const s = handlers({
    homeRevision:0, viewGeneration:1, homeShelf:{}, homeContent:null,
    route:()=>"accueil", setTimeout:fn=>fn(), recent:["a"], indexed:keys.promise,
    indexItems:()=>keys.promise, buildHome:async map=>map.size,
    showHomeShelf:()=>draws.push(s.homeContent),
  }, "readHome");
  const done = s.readHome();
  await new Promise(resolve=>setImmediate(resolve));
  assert.deepEqual(draws,[0]);
  keys.resolve(new Map([["a",{}]]));
  await done;
  assert.deepEqual(draws,[0,1]);
});

test("changer de langue met à jour le lecteur et l’horloge une seule fois", async () => {
  const calls = [];
  const s = handlers({
    interfaceLocale:"fr", setInterfaceLanguage:async lang=>{s.interfaceLocale=lang;return true;},
    document:{dispatchEvent:event=>calls.push(event.type)}, Event,
    translateTemplate:()=>calls.push("text"), render:()=>calls.push("draw"), clock:()=>calls.push("clock"),
  }, "applyLanguage");
  await s.applyLanguage("en");
  await s.applyLanguage("en");
  assert.deepEqual(calls, ["text","flux-language-change","draw","clock"]);
});

test("un préréglage complet fait une seule écriture et signale le refus du stockage", () => {
  const writes = [], errors = [];
  const s = handlers({
    prefs:{quality:"auto"}, qualityState:()=>({effective:"fluid"}), television:true,
    presetSettings:()=>({glass:"off"}), document:{body:{dataset:{}}},
    storePut:(_key,value)=>{writes.push({...value});return false;}, uiText:value=>value,
    notice:(_title,message)=>errors.push(message), applyPrefs:nothing, route:()=>"direct",
  }, "applyQuality", "savePref");
  s.savePref("quality","fluid");
  assert.deepEqual(writes, [{quality:"fluid",qualityApplied:"fluid",glass:"off"}]);
  assert.deepEqual(errors, ["Impossible d’enregistrer sur cet appareil."]);
});

test("une liste refusée ou un nom réservé ne remplace jamais la liste en cours", () => {
  let writable = false, writes = 0;
  const before = {Favoris:["gardé"]};
  const s = handlers({
    favorites:before, storeGet:()=>before, storePut:()=>{writes++; return writable;},
  }, "createFavoriteList");
  for (const name of ["Favoris",":recents","personal:123","dock:test","__proto__",""])
    assert.equal(s.createFavoriteList(name,[]),undefined);
  assert.equal(writes,0);
  assert.equal(s.createFavoriteList("Nom",[]),false);
  assert.equal(s.favorites,before);
  assert.ok(!Object.hasOwn(before,"Nom"));
  writable = true;
  assert.equal(s.createFavoriteList("Nom",["b"]),true);
  assert.deepEqual(s.favorites.Nom,["b"]);
  assert.deepEqual(s.favorites.Favoris,["gardé"]);
});

test("Profils ne relit pas les 90 000 titres pour chaque élément masqué", () => {
  const hiddenIDs = ["autre",...Array.from({length:50},(_,i)=>"ici:"+(89999-i))];
  let reads = 0, ctx;
  const items = Array.from({length:90000},(_,i)=>({id:String(i),title:"T"+i}));
  const s = handlers({
    source:{items}, observation:null, library:{activeProfile:{hiddenIDs,smartShelves:[]}},
    localID:ref=>{reads++;return ref.startsWith("ici:") ? ref.slice(4) : null;},
    openProfilePanel:options=>{ctx=options;}, profileChanged:nothing, switchUser:nothing,
  }, "profilePanel");
  s.profilePanel();
  assert.equal(reads,0);
  assert.equal(ctx.rawTitle("autre"),undefined);
  assert.ok(reads<=hiddenIDs.length);
  for (const id of hiddenIDs.slice(1)) assert.equal(ctx.rawTitle(id),"T"+id.slice(4));
  assert.ok(reads<=hiddenIDs.length);
});

test("la fermeture tardive du lecteur ne vole pas le focus déjà revenu au dock", () => {
  let focused;
  const launcher = {focus:()=>{focused="film";}}, dock = {};
  const s = handlers({
    tvRemote:true, document:{activeElement:dock,querySelectorAll:()=>[]},
    holdsRemote:node=>node===launcher || node===dock, placeRemote:()=>{focused="autre";},
  }, "restoreLauncher");
  s.restoreLauncher(launcher);
  assert.equal(focused,undefined);
  s.document.activeElement = null;
  s.restoreLauncher(launcher);
  assert.equal(focused,"film");
});

test("une actualisation en échec ne peut pas annuler la première préparation encore en cours", async () => {
  const s = setup(), entered = delayed(), ready = delayed();
  const project = s.projectCatalogue;
  s.projectCatalogue = async rows => {
    if (rows[0].title !== "avant") throw Error("illisible");
    entered.resolve();
    await ready.promise;
    return project(rows);
  };
  s.projectionReady = s.rebuildProjection(true);
  await entered.promise;
  const first = s.projectionJob;
  s.source.refresh = async () => titles("après");
  const refresh = s.silentListRefresh();
  await new Promise(resolve=>setImmediate(resolve));
  assert.equal(first.signal.aborted, false);
  ready.resolve();
  await Promise.all([s.projectionReady,refresh]);
  assert.ok(!first.signal.aborted || s.projection);
  assert.equal(s.projection?.rows[0].title,"avant");
  assert.deepEqual(s.renders,["avant"]);
});

test("une chaîne sans image attend son insertion et abandonne la tuile recyclée", async () => {
  const calls = [];
  const s = handlers({
    logoAddress:()=>"image", localeFor:nothing, logoMisses:new Set(), fluid:()=>false,
    image:address=>{ calls.push(address); return {complete:true,naturalWidth:16}; },
  }, "channelLogoFallback");
  const cover = () => ({isConnected:false, dataset:{}, append:nothing, classList:{add:nothing}});
  const visible = cover(), discarded = cover();
  for (const tile of [visible, discarded]) s.channelLogoFallback(tile,{kind:"live"});
  assert.deepEqual(calls, []);
  visible.isConnected = true;
  await Promise.resolve();
  assert.deepEqual(calls, ["image"]);
  assert.equal(visible.dataset.logoShown, "1");
  assert.equal(discarded.dataset.logoShown, undefined);
});

test("Retour annule la lecture des clés de saison, même avant le premier affichage du panneau", async () => {
  for (const hidden of [false,true]) {
    const ready = delayed();
    const panel = {hidden,contains:()=>false,replaceChildren:nothing};
    const s = handlers({
      episodePanelRequest:0, episodePanelPending:false, episodePanelLauncher:null,
      document:{activeElement:{}}, nowPlaying:{kind:"episode",sequence:[{season:2}]},
      playDialog:{open:true}, $:()=>panel, keyFor:()=>ready.promise,
      el:()=>assert.fail("la saison fermée est reconstruite"),
    }, "episodeKeys","openEpisodePanel","closeEpisodePanel");
    const open = s.openEpisodePanel("2");
    assert.equal(s.closeEpisodePanel(), true);
    assert.equal(s.closeEpisodePanel(), false);
    ready.resolve("épisode");
    await open;
    assert.equal(panel.hidden, true);
  }
});

test("les deux commandes Favoris du lecteur visent une entrée ouvrable, y compris en replay", async () => {
  const parents = new Map([["serie",{id:"serie",kind:"series"}],["chaine",{id:"chaine",kind:"live"}]]);
  const s = handlers({
    projection:{byID:parents}, permitted:i=>!!i, source:{}, favorites:{Favoris:[]},
    keptOrTold:ok=>ok, storePut:()=>true, keyFor:async i=>i.id,
    updateStars:nothing, document:{getElementById:()=>({setAttribute:nothing}),body:{append:nothing}}, frontDialog:nothing,
    uiText:x=>x, favoriteStatusTimer:null, clearTimeout:nothing, setTimeout:nothing,
    clearCatalogFront:nothing, stopPreview:nothing, route:()=>"direct", showDialog:nothing,
    $:()=>({replaceChildren:nothing,addEventListener:nothing}), el:()=>({}),
    history:{pushState:nothing}, window:{addEventListener:nothing},
  }, "favoriteTarget","addGeneralFavorite","openCollection");
  const calls = [];
  s.keyFor=async item=>{ calls.push(item.id); return item.id; };
  for (const media of [
    {id:"episode",parentalSeries:"serie",seriesKey:"serie"},
    {id:"replay",parentalChannel:"chaine"}, {id:"film"}, {id:"retiré",parentalChannel:"absente"},
  ]) {
    await s.addGeneralFavorite(media);
    await s.openCollection(media);
  }
  assert.deepEqual(s.favorites.Favoris,["serie","chaine","film"]);
  assert.deepEqual(calls,["serie","serie","chaine","chaine","film","film"]);
});

test("Changer de zone quitte une catégorie pour la recherche et rejoint la tuile choisie", () => {
  const page = {};
  const button = () => ({focus(){page.activeElement=this;},getClientRects:()=>[{}],parentElement:{contains:()=>false}});
  const zone = control => ({contains:node=>node===control});
  const first = button(), category = button(), search = button(), other = button(), selected = button(), dock = button();
  const selectors = {
    ".sidebar button":first, ".sidebar":zone(category), ".catalog-search input":search,
    ".media-item":other, '.media-item[aria-selected="true"]':selected, ".media-grid":zone(selected),
    ".catalog-top":zone(search),
  };
  const s = handlers({document:page, main:{querySelector:key=>selectors[key]},
    dock:{querySelector:()=>dock,contains:node=>node===dock}}, "cycleZone");
  category.focus();
  for (const target of [search,selected,dock,first]) {
    s.cycleZone();
    assert.equal(page.activeElement,target);
  }
});

test("une ligne de favoris garde la télécommande malgré un nouveau compte et trois noms identiques", () => {
  const keys = [], body = {};
  const s = handlers({
    route:()=>"favoris", document:{body}, main:{contains:()=>true,querySelectorAll:()=>keys},
    button:label=>({tagName:"BUTTON", textContent:label,dataset:{},closest:nothing,getAttribute:nothing,
      append(node){this.textContent += node;}}),
    el:(_tag,text)=>text, icon:()=>"",
  }, "sideRow","sameKey");
  const row = (n,k)=>s.sideRow("À voir",nothing,"star",false,n,"",k);
  s.document.activeElement = row(3,"series");
  const restore = s.sameKey();
  s.document.activeElement = body;
  keys.push(row(3,"direct"),row(4,"films"),row(4,"series"));
  assert.equal(restore(),keys[2]);
});

test("l’indexation après actualisation ne vide pas le rayon Favoris qui porte le focus", async () => {
  const keys = delayed(), draws = [];
  const s = handlers({
    homeRevision:0, viewGeneration:1, homeShelf:{shown:true,room:"favoris"}, homeContent:null,
    route:()=>"accueil", setTimeout:fn=>fn(), recent:["a"], indexed:keys.promise,
    indexItems:()=>keys.promise, buildHome:async map=>map.size,
    showHomeShelf:()=>draws.push(s.homeContent),
  }, "readHome");
  const done = s.readHome();
  await new Promise(resolve=>setImmediate(resolve));
  assert.deepEqual(draws,[]);
  keys.resolve(new Map([["a",{}]]));
  await done;
  assert.deepEqual(draws,[1]);
});

test("une mise à jour en arrière-plan ne détruit pas le formulaire en cours dans les réglages", async () => {
  for (const section of ["Dock","Apparence","Télécommande","Profils","Sources","Bibliothèque"]) {
    const s = setup(), calls = [];
    Object.assign(s, {section,route:()=>"reglages",drawDock:held=>calls.push(held)});
    s.source.refresh = async () => titles("après");
    await s.silentListRefresh();
    const counts = ["Sources","Bibliothèque"].includes(section);
    assert.deepEqual(s.renders,counts ? ["après"] : [], section);
    assert.deepEqual(calls,counts ? [] : [true], section);
  }
});

test("changer de catégorie TV ne relit pas les films et séries de l’accueil", () => {
  const calls = [];
  const page = handlers({
    homePicks:null, visibleItems:[], regionPreferences:{}, interfaceLocale:"fr", byRoom:new Map(),
    rooms:{direct:{kind:"live"},films:{kind:"movie"},series:{kind:"series"}},
    projection:{byKind:{movie:["movie"],series:["series"],live:["live"]}},
    homeShelves:{pickTitles:items=>calls.push(items[0]),categoryChannels:items=>calls.push(items[0])},
  }, "pickHomeTitles");
  page.pickHomeTitles();
  page.byRoom.set("direct",{subgroup:"sport"});
  page.pickHomeTitles();
  page.regionPreferences.films = ["de"];
  page.pickHomeTitles();
  assert.deepEqual(calls,["movie","series","live","live","movie"]);
  page.visibleItems=[];
  page.pickHomeTitles();
  assert.equal(calls.length,8);
});

test("les aperçus de collections s’arrêtent une fois les rangées remplies et ignorent les rubriques masquées", async () => {
  const count = 90000, items = [{kind:"movie",id:"m"},{kind:"series",id:"s"}];
  const collection = {id:"c",itemIDs:Array.from({length:count},(_,i)=>i)};
  const preferences = {homeSections:[]}, profile = {collections:[collection],preferences,followedSeries:[]};
  let reads = 0;
  const page = handlers({
    projection:{}, shelfCache:new Map(), pause:async()=>{}, library:{activeProfile:profile}, pickHomeTitles:()=>({movie:{items:[]},series:{items:[]},live:{}}),
    viewed:{},recent:[],uiText:v=>v,storeGet:()=>[],settingsPages:[],
    homeShelves:{makeShelf:groups=>groups,channelShelf:nothing,searchShelf:nothing,pageShelf:nothing,watchedShelf:nothing},
    itemForReference:id=>{reads++;return {...items[id%2],id};},
  },"buildHome","folderItems");
  await page.buildHome(new Map(),()=>true);
  assert.equal(reads,0);
  preferences.homeSections=["collections"];
  const home = await page.buildHome(new Map(),()=>true);
  assert.equal(home.films[0].tiles.at(-1).id,30);
  assert.equal(home.series[0].tiles.at(-1).id,31);
  assert.ok(reads<=64);
  assert.equal((await page.folderItems("c",profile,24)).length,24);
  assert.ok(reads<=88);
  assert.equal((await page.folderItems("c",profile)).length,count);
});

test("Retour remappé ferme les épisodes avant le lecteur et quitte le dock temporaire avant la page", () => {
  const calls = [], player = {classList:{contains:()=>false},close:()=>calls.push("player")};
  let opened = player, dock = true;
  const s = handlers({
    document:{querySelector:()=>opened,body:{classList:{contains:()=>dock}}},
    frontDialog:()=>opened,route:()=>"accueil",playDialog:player,
    closeOverPlayer:()=>{calls.push("episodes");return true;},leaveRemoteDock:()=>calls.push("dock"),
  },"executeRemoteAction","goBack","atHomeRoot");
  assert.ok(s.executeRemoteAction("back",{token:"Letter:b"}));
  assert.deepEqual(calls,["episodes"]);
  opened = null;
  assert.ok(s.executeRemoteAction("back",{token:"BrowserBack"}));
  assert.deepEqual(calls,["episodes","dock"]);
  dock = false;
  assert.equal(s.executeRemoteAction("back",{token:"BrowserBack"}),false);
});

test("Retour sur une longue saison arrête le calcul des clés au premier lot", async () => {
  const block = delayed();
  let asked = 0;
  const panel = {hidden:true,contains:()=>false,replaceChildren:nothing};
  const s = handlers({
    episodePanelRequest:0,episodePanelPending:false,episodePanelLauncher:null,document:{activeElement:{}},
    nowPlaying:{kind:"episode",sequence:Array.from({length:10000},(_,id)=>({id,season:1}))},
    playDialog:{open:true},$:()=>panel,pause:nothing,keyFor:()=>{asked++;return block.promise;},
  },"episodeKeys","openEpisodePanel","closeEpisodePanel");
  const task=s.openEpisodePanel();
  s.closeEpisodePanel();
  block.resolve("k");
  await task;
  assert.ok(asked>0 && asked<=128, asked+" clés");
});

function seriesSheet(episodes) {
  const document = {activeElement:null};
  const element = (tag, label, cls) => ({
    tag,label,cls,children:[],dataset:{},classList:{add:nothing},
    append(...nodes){this.children.push(...nodes);},
    replaceChildren(...nodes){this.children=nodes;},
    contains(child){return this===child || this.children.some(n=>n?.contains?.(child));},
    focus(){document.activeElement=this;this.onfocus?.();},
    get firstElementChild(){return this.children[0];},
    querySelector:nothing,setAttribute:nothing,removeAttribute:nothing,
  });
  const box=element("section"),detail=Object.assign(new EventTarget(),{open:true,contains:node=>box.contains(node)});
  const errors=[];
  return handlers({
    projection:{},firstEpisode,document,detail,box,errors,detailJob:null,shownItem:null,AbortController,$:()=>box,showDialog:nothing,el:element,
    uiText:value=>value,source:{episodes},permitted:()=>true,keyFor:i=>i.id,pause:nothing,
    library:{activeProfile:{followedSeries:[{id:"s"}]},observeEpisodes:()=>{throw Error("stockage plein");}},
    reference:i=>i.id,sourceScope:()=>"source",itemReference:(_,id)=>id,notice:(_,text)=>errors.push(text),
    storeGet:()=>({}),viewed:{},safeImage:nothing,button:label=>element("button",label),sleeve:element,badge:element,
    watchedButton:()=>element("button"),markItem:nothing,filmFavorite:()=>element("button"),
    filmPreview:()=>({update:nothing}),trailerOptions:nothing,profileSettings:()=>({}),textCount:String,
    prefs:{ficheFacts:"off"},spoiler:()=>false,cleanEpisode:i=>i,episodeCode:()=>"",tvRemote:true,
  },"episodeKeys","seriesScreen");
}

test("les épisodes restent accessibles quand la mise à jour du suivi échoue",async()=>{
  const s=seriesSheet(async()=>[{id:"ep",season:1,title:"Pilote"}]);
  await s.seriesScreen({id:"s"});
  assert.deepEqual(s.errors,["Impossible d’enregistrer sur cet appareil."]);
  assert.equal(s.box.dataset.layout,"episodes");
  assert.equal(s.document.activeElement.tag,"button");
});

test("une saison vide ou refusée laisse la télécommande sur Retour",async()=>{
  for (const episodes of [async()=>[],async()=>{throw Error("absent");}]) {
    const s=seriesSheet(episodes);
    await s.seriesScreen({id:"s"});
    assert.match(s.document.activeElement?.label||"",/^Retour/);
  }
});

test("revenir du lecteur actualise la saison sans quitter sa touche",async()=>{
  const s=seriesSheet(async()=>[{id:"ep",season:1}]);
  s.library.activeProfile.followedSeries=[];
  await s.seriesScreen({id:"s"});
  const back=s.box.children[0].children[0];
  back.focus();
  s.detail.dispatchEvent(new Event("flux-playback-return"));
  assert.equal(s.document.activeElement,back);
});

test("le guide écarte les horaires hors calendrier sans programmer deux rappels",async()=>{
  const now=Date.now(), item={id:"chaine",kind:"live"},timers=[],line={replaceChildren:nothing,append:nothing};
  const programmes=async()=>[{title:"hors limites",start:now-1000,end:1e20},{title:"en cours",start:now-1,end:now+60000}];
  const s=handlers({
    guideJob:null,guideTimer:null,guideCache:new Map(),source:{programmes},nowPlaying:item,
    AbortController,permitted:()=>true,clearTimeout:nothing,setTimeout:(_,ms)=>timers.push(ms),
    $:()=>line,el:nothing,uiText:x=>x,interfaceLocale:"fr",
  },"showProgramme","rememberGuide");
  s.showProgramme(item);
  await new Promise(resolve=>setImmediate(resolve));
  assert.equal(timers.length,1);
  assert.equal(line.hidden,false);
  assert.deepEqual([...s.guideCache.get(item.id)].map(x=>x.title),["en cours"]);
});

test("l’accueil ne présente plus une émission terminée si le guide suivant est vide",async()=>{
  let run;
  const lines=[],label={textContent:"hier"},now={title:"hier",start:0,end:1};
  const page=handlers({
    AbortController, setTimeout:fn=>{run=fn;},clearTimeout:nothing,
    source:{programmes:async()=>[]},route:()=>"accueil",homeProgrammes:new Map([["tv",{now,until:1}]]),
    homeDetails:new Map(),homeRest:null,homeRestJob:null,resumeJob:null,interfaceLocale:"fr",tileFacts:nothing,
    sayHome:(_,line)=>lines.push(line),stopPreview:nothing,previewItem:nothing,rememberGuide:(_,rows)=>rows,
  },"homeProgramme","restOnTile","sayProgramme");
  page.restOnTile({item:{kind:"live",id:"tv",group:"TV"}},{isConnected:true,querySelector:()=>label});
  await run();
  assert.deepEqual(lines,["TV","TV"]);
  assert.equal(label.textContent,"TV");
});

test("le survol continu d’une chaîne conserve le délai puis sa vidéo",()=>{
  const timers=[], videos=[], stopped=[];
  const page=handlers({
    preview:null,previewTimer:null,prefs:{preview:"on"},permitted:()=>true,matchMedia:()=>({matches:false}),
    clearTimeout:nothing,setTimeout:run=>timers.push(run),document:{querySelector:nothing},el:()=>({dataset:{},remove:nothing}),
    createPlayer:(v,report)=>({play:()=>videos.push({v,report}),stop:()=>stopped.push(v)}),
  },"previewItem","stopPreview");
  const cover={isConnected:true,append:nothing},item={kind:"live",url:"test"};
  for(let n=0;n<100;n++) page.previewItem(item,cover);
  assert.equal(timers.length,1);
  timers[0]();
  page.previewItem(item,cover);
  assert.equal(stopped.length,0);
  page.previewItem({...item,url:"autre"},cover);
  timers[1]();
  videos[0].v.dataset.failed="true";
  videos[0].report();
  assert.equal(stopped.length,1);
  page.stopPreview();
  assert.equal(stopped.length,2);
});

test("Retour annule le changement de profil en attente de l’index ou de la restauration",async()=>{
  for (const stage of ["index","restore"]) {
    const owner={open:true}, entered=delayed(), wait=delayed(), writes=[];
    const block=()=>{entered.resolve();return wait.promise;};
    const s=handlers({
      frontDialog:()=>owner,recordPosition:nothing,uiText:x=>x,
      source:{},projection:{},favorites:{},viewed:{},readSections:()=>[],storeGet:nothing,trackSettings:nothing,
      capturePortable:()=>({}),indexItems:async()=>{if(stage==="index") await block();return new Map();},
      localStorage:{getItem:nothing,setItem:()=>writes.push("import")},restorePortable:async()=>{await block();return {};},
      library:{activeProfileID:"a",setPortableState:()=>{if(!owner.open) writes.push("export");},
        document:{profiles:[{id:"b"}]},switchProfile:async(id,{apply})=>{
        if(stage==="index") writes.push("demande");
        await apply({},{id});
        writes.push("profil");
      }},
    },"captureCurrentProfile","switchUser");
    const result=s.switchUser("b").catch(err=>err.message);
    await entered.promise;
    owner.open=false;
    wait.resolve();
    const status=await result;
    assert.deepEqual(writes,[]);
    if(status) assert.equal(status,"Impossible de garder les modifications.");
  }
});

test("quitter les actions de sélection avant la fin des clés annule l’écriture demandée",async()=>{
  for (const action of ["Ajouter aux favoris","Marquer comme vu","Marquer comme non vu"]) {
    const box={open:true}, pending=delayed(), writes=[];
    let actions;
    const s=handlers({
      projection:{},historyKeys,pause:nothing,source:{},library:{activeProfileID:"a",activeProfile:{collections:[]}},resultSelection:new Map([["id",{kind:"movie"}]]),
      favorites:{Favoris:[]},viewed:{},previousSelectionAction:null,openItem:nothing,uiText:x=>x,
      openPersonalList:(_t,_items,_open,list)=>{actions=new Map(list);return {box};},
      keyFor:()=>pending.promise,storeGet:()=>({}),storePut:()=>writes.push("favoris"),
      profileChanged:()=>writes.push("dessin"),writeWatchMaps:()=>writes.push("vus"),
      watchedEntry:()=>({}),unwatchedEntry:nothing,episodeCode:nothing,keptMarks:x=>x,MARKS_KEPT:1000,
    },"selectionTools","changeWatched");
    s.selectionTools();
    const run=actions.get(action)();
    box.open=false;
    pending.resolve("k");
    await run;
    assert.deepEqual(writes,[],action);
    assert.equal(s.resultSelection.size,1);
  }
});

test("Annuler après Masquer ou Ajouter à la collection cible la dernière action de sélection",async()=>{
  for (const action of ["Masquer","Ajouter à la collection · Films"]) {
    const calls=[];
    let actions;
    const s=handlers({
      source:{},library:{activeProfileID:"a",activeProfile:{collections:[{id:"c",name:"Films",itemIDs:[]}]},
        hideItems:nothing,updateCollection:nothing,canUndo:true,undo:()=>calls.push("dernier")},
      resultSelection:new Map([["id",{}]]),previousSelectionAction:()=>calls.push("ancien"),
      openItem:nothing,profileChanged:nothing,uiText:x=>x,
      openPersonalList:(_t,_items,_open,list)=>{actions=new Map(list);return {box:{open:true}};},
    },"selectionTools");
    s.selectionTools();
    await actions.get(action)();
    s.resultSelection=new Map();
    s.selectionTools();
    await actions.get("Annuler la dernière modification")();
    assert.deepEqual(calls,["dernier"]);
  }
});

test("une liste de session ne récupère pas l’indication de mémorisation après Actualiser",async()=>{
  let loaded, writes=0, cleared=false;
  const s={
    AbortController,canSaveSource:true,bindSourceForm:accept=>{loaded=accept;},openLoading:nothing,
    $:()=>({dataset:{}}),setSource:next=>{s.source=next;},listDate:9,forgetCatalogue:nothing,
    clearHadSource:()=>{cleared=true;},clearRestoreCause:nothing,keepJob:null,hasSavedSource:async()=>true,
    installedRelease:async()=>({build:1}),saveCatalogue:async()=>{writes++;return 10;},markSourceKept:nothing,
    interfaceLocale:"fr",sample:()=>titles("démo"),
  };
  handlers(s,"keepList","listDay","demo");
  runInNewContext(app.match(/^bindSourceForm\([^]*?^}, openLoading\);/m)[0],s);
  loaded(titles("session"),"fixture",false);
  s.source={...s.source,...titles("mise à jour")};
  await s.keepList(s.source);
  assert.equal(writes,0);
  assert.ok(cleared);
  assert.equal(s.listDay(s.listDate),"");
  s.demo();
  assert.equal(s.listDate,0);
});

test("parcourir les épisodes actualise seulement l’étoile de la fiche",async()=>{
  let scans=0,reads=0;
  const s=handlers({
    uiText:x=>x,keyFor:async()=>"s",onHold:node=>node,starCache:null,favorites:{Favoris:["s"]},
    pinnedKeys:()=>{reads++;return [];},document:{querySelectorAll:()=>{scans++;return [];}},
    button:()=>({dataset:{},isConnected:true,classList:{contains:()=>true,toggle:nothing},setAttribute:nothing,lastChild:{}}),
  },"starKeys","showStar","updateStars","filmFavorite");
  const actions=Array.from({length:100},()=>s.filmFavorite({id:"s"}));
  await new Promise(resolve=>setImmediate(resolve));
  assert.equal(scans,0);
  assert.equal(reads,1);
  assert.equal(actions[99].lastChild.textContent,"Dans les favoris");
});

test("une migration des seules sections de dock invalide les étoiles de la grille",async()=>{
  const keys=["alias"];
  const s=handlers({
    starCache:null,pinnedKeys:()=>keys,viewed:{},recent:["alias"],favorites:{Favoris:[]},readSections:()=>[{keys:[...keys]}],
    sourceKey:"fixture",itemReference:(_,id)=>id,digest:async key=>key.split("\n")[1],pause:nothing,
    reconcileKeys:()=>({sections:[{keys:["cible"]}]}),storeGet:()=>({}),keptOrTold:x=>x,
    storePut:(_key,sections)=>{keys[0]=sections[0].keys[0];return true;},
  },"migrateVariantKeys","starKeys");
  assert.ok(s.starKeys().has("alias"));
  await s.migrateVariantKeys({ledger:[["alias","travail"]],resolve:id=>({id,kind:"movie"}),stableID:()=>"cible"},new AbortController());
  assert.deepEqual([...s.starKeys()],["cible"]);
});

test("en Fluide la hauteur de l’accueil ne réserve rien au zoom du dock",()=>{
  const page=handlers({
    prefs:{magnify:"maximum"},fluid:()=>true,document:{body:{append:nothing},documentElement:{clientWidth:1000}},
    dock:{getBoundingClientRect:()=>({height:100,top:600}),querySelector:()=>({offsetHeight:90,offsetParent:{}})},
    $:()=>({getBoundingClientRect:()=>({bottom:80})}),homeShelves:{place:({foot})=>foot},
    el:()=>({style:{},remove:nothing,getBoundingClientRect:()=>({width:1000})}),
  },"homePlace","dockMagnification","dockZoom");
  assert.equal(page.homePlace(),600);
  page.fluid=()=>false;
  assert.ok(page.homePlace()<540);
  page.prefs.magnify="off";
  assert.equal(page.homePlace(),600);
});

test("une reconstruction locale refusée ne laisse pas les anciens titres à l’écran ou au zapping",async()=>{
  const s=setup();
  s.currentRows=s.projection.rows;
  const notices=[];
  s.notice=title=>notices.push(title);
  s.projectCatalogue=async()=>{throw Error("catalogue invalide");};
  await s.rebuildProjection();
  assert.equal(s.projection,null);
  assert.deepEqual(notices,["Bibliothèque"]);
  assert.deepEqual(s.renders,[undefined]);
  assert.equal(s.currentRows.length,0);
});

function progressFixture() {
  const prior={completed:false,resumable:true,fraction:.3,time:1000,duration:600};
  const media={currentTime:240,duration:600,dataset:{}},records={viewed:{film:prior},progress:{film:180}},errors=[];
  const s=handlers({
    lastSavedPosition:null,trimHistory,resumeKey:"film",viewed:{film:prior},nowPlaying:{},$:()=>media,document:{querySelectorAll:()=>[]},
    storeGet:key=>({...records[key]}),storePut:(key,value)=>{records[key]={...value};return true;},
    keptOrTold:ok=>{if(!ok)errors.push(ok);return ok;},shelfCache:new Map(),keptMarks:x=>x,MARKS_KEPT:1000,
  },"recordPosition","saveWatchMaps","writeWatchMaps");
  return {s,media,records,errors};
}

test("un instant ou une durée de lecture invalide ne détruit pas la reprise",()=>{
  for(const [currentTime,duration] of [[NaN,600],[Infinity,600],[240,0],[240,-1]]) {
    const {s,media,records}=progressFixture();
    Object.assign(media,{currentTime,duration});
    s.recordPosition();
    assert.equal(records.progress.film,180);
    assert.equal(records.viewed.film.fraction,.3);
  }
});

test("la reprise et la marque de lecture restent ensemble en cas de refus du stockage",()=>{
  for (const fail of ["progress","viewed",null]) {
    const {s,records,errors}=progressFixture();
    const write=s.storePut;
    s.storePut=(name,data)=>name===fail ? false : write(name,data);
    s.recordPosition();
    assert.equal(records.progress.film,fail ? 180 : 240);
    assert.equal(records.viewed.film.fraction,fail ? .3 : .4);
    assert.equal(s.viewed.film.fraction,records.viewed.film.fraction);
    assert.equal(errors.length,fail ? 1 : 0);
  }
});

test("un dossier filtré par visionnage ne retarde pas les premières affiches de l’accueil",async()=>{
  const keys=delayed(),draws=[];
  const profile={preferences:{homeSections:["recent","smart"]},smartShelves:[{id:"s",kind:"movie",name:"Vus",query:{watched:"seen"}}],followedSeries:[]};
  const page=handlers({
    homeRevision:0,viewGeneration:1,homeShelf:{},homeContent:null,route:()=>"accueil",setTimeout:fn=>fn(),
    library:{activeProfile:profile},viewed:{film:{completed:true}},recent:[],indexed:keys.promise,indexItems:()=>keys.promise,
    pickHomeTitles:()=>({movie:{items:[{id:"affiche",kind:"movie"}]},series:{items:[]},live:{}}),
    folderItems:async()=>{await keys.promise;return [{id:"film",kind:"movie"}];},
    homeShelves:{makeShelf:groups=>groups,channelShelf:nothing,searchShelf:nothing,pageShelf:nothing,watchedShelf:nothing,
      limits:{watched:12},isAdult:()=>false},
    uiText:x=>x,storeGet:()=>[],settingsPages:[],showHomeShelf:()=>draws.push(page.homeContent.films.flatMap(g=>g.tiles.map(t=>t.id)).join()),
  },"readHome","buildHome");
  const task=page.readHome();
  await new Promise(resolve=>setImmediate(resolve));
  assert.deepEqual(draws,["affiche"]);
  keys.resolve(new Map([["film",{id:"film",kind:"movie"}]]));
  await task;
  assert.deepEqual(draws,["affiche","affiche,film"]);
});
