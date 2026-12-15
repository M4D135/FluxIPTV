import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { runInNewContext } from "node:vm";
import { rooms, catalogSearch, catalogGroups, normalized } from "../../web/desktop.mjs";
import { sortedCatalogRows } from "../../web/profile-catalog.mjs";

const app = await readFile(new URL("../../web/app.mjs", import.meta.url), "utf8");
const noop = () => {};
function element(tag, label, cls) {
  return {
    tag, label, cls, children:[], dataset:{}, classList:{add:noop, remove:noop},
    append(...nodes) { this.children.push(...nodes); },
    replaceChildren(...nodes) { this.children=nodes; },
    insertBefore(node) { this.append(node); },
    matches:()=>false, contains:()=>false, focus:noop, setAttribute:noop,
    addEventListener:noop, querySelector:()=>null,
  };
}
function catalog(path = "films", count = 3) {
  const movie = Array.from({length:count}, (_, index)=>({kind:"movie",id:String(index),title:"film"+index, group:"G"}));
  const buttons = new Map(), draws = [];
  function button(label, click, symbol, cls) {
    const node = Object.assign(element("button",label,cls), {click});
    buttons.set(label, node);
    return node;
  }
  const main = element("main");
  const projection = {byKind:{movie}, collapseAsync:async list=>list, sortedKind:async()=>movie.slice().reverse(), searchKey:i=>i.title};
  const page = {
    rooms, catalogGroups, catalogSearch, normalized, sortedCatalogRows, projection, main, draws, buttons,
    route:()=>path, source:{}, sourceScope:()=>"test", activeScope:"films", catalogGrid:null, gridObserver:null,
    catalogFront:null, clearCatalogFront:noop, frontDialog:noop, tvRemote:true, viewGeneration:0, library:{activeProfile:{}},
    el:element, button, namedButton:button, icon:noop, screenNavigation:noop, leaveScreen:noop, backLabel:noop,
    query:"", categoryQuery:"", subgroup:"", sublist:"", page:0, lastFocus:"", folded:false, sortOrder:"",
    selectedRegions:[], queryLanguages:[], activeQuery:{watched:"any"}, document:{activeElement:element("body")},
    refresh:noop, cycleZone:noop, uiText:key=>key, prefs:{}, localeFor:()=>"fr", localeName:value=>value,
    pause:async()=>{}, favoriteRow:noop, stopPreview:noop, hasFilters:()=>false, textCount:String,
    ResizeObserver:class {observe() {} disconnect() {}}, roomEntry:noop, restoreFocus:noop,
    currentRows:[], mountContinuousGrid:()=>({setItems:list=>draws.push(list.map(i=>i.id)),select:noop,destroy:noop}),
  };
  for (const name of ["browse","sideRow","resumeKeys"]) runInNewContext(app.match(new RegExp("^(?:async )?function "+name+"\\([^]*?^}", "m"))[0],page);
  return page;
}

test("un tri pendant la préparation des catégories s’applique au premier dessin", async () => {
  const page = catalog("films", 1025);
  const started = page.browse("films");
  page.buttons.get("Changer l’ordre des titres").click();
  await started;
  assert.equal(page.draws.length, 1);
  assert.equal(page.draws[0][0], "1024");
});

test("le filtre Vu attend les nouvelles clés après actualisation et ignore une grille quittée", async () => {
  for (const leave of [false,true]) {
    const page = catalog();
    page.activeQuery.watched = "seen";
    page.hasFilters = () => true;
    const seen = new Set();
    page.matchesQuery = item => seen.has(item.id);
    let reads = 0;
    page.indexItems = async () => {
      reads++;
      await Promise.resolve();
      if (leave) page.viewGeneration++;
      seen.add("1");
    };
    await page.browse("films");
    assert.equal(reads, 1);
    assert.deepEqual(page.draws.map(a=>[...a]), leave ? [] : [["1"]]);
  }
});

test("une frappe qui garde tous les résultats ne reconstruit pas la grille de 90 000 titres", async () => {
  const page = catalog("films",90000);
  await page.browse("films");
  const frame = page.main.children[0], search = frame.children[1].children[0].children[2].children[1];
  assert.equal(search.type,"search");
  search.value="fi";
  search.oninput();
  await new Promise(resolve=>setImmediate(resolve));
  search.value="fílm";
  search.oninput();
  await new Promise(resolve=>setImmediate(resolve));
  assert.equal(page.draws.length,1);
  search.value="film8999";
  search.oninput();
  await new Promise(resolve=>setImmediate(resolve));
  assert.equal(page.draws[1].length,11);
  page.buttons.get("Changer l’ordre des titres").click();
  await new Promise(resolve=>setImmediate(resolve));
  assert.equal(page.draws[2][0],"89999");
});

test("redessiner la recherche ou les catégories respecte le clavier tenu jusqu’à OK", async () => {
  for (const sidebar of [false,true]) for (const mode of ["none",""]) {
    const page = catalog();
    await page.browse("films");
    const frame = page.main.children[0], received=[];
    page.document.body={};
    page.document.activeElement={inputMode:mode, matches:()=>true, selectionStart:1, selectionEnd:2, selectionDirection:"forward",
      closest:selector=>selector===".catalog" ? frame : sidebar};
    page.main.replaceChildren = node=>{page.document.activeElement=page.document.body;page.main.children=[node];};
    page.el=(...args)=>{
      const node=element(...args);
      node.focus=()=>received.push(node.inputMode || "");
      node.setSelectionRange=(...args)=>received.push(args);
      return node;
    };
    await page.browse("films");
    assert.deepEqual(received,[mode,[1,2,"forward"]]);
  }
});

test("le choix des langues reste local au panneau et se valide après une actualisation de la même source",async()=>{
  for (const replace of [false,true]) {
    const page=catalog(), dialog=new EventTarget(), body=element("body"), saved=[];
    const button=page.button;
    page.button=(...args)=>Object.assign(button(...args),{firstElementChild:{style:{}}});
    page.$=selector=>selector==="#message-dialog" ? dialog : body;
    page.showDialog=noop;
    page.localeFor=i=>i.id==="0"?"fr":"it";
    page.source.filterID="origine";
    page.regionPreferences={};
    page.storePut=(name,prefs)=>{saved.push([name,...prefs.films]);return true;};
    await page.browse("films");
    page.buttons.get("Toutes les langues").click();
    const choose=page.buttons.get("it");
    choose.click();
    assert.equal(page.selectedRegions.length,0);
    if (replace) page.source={filterID:"autre"};
    await page.browse("films");
    dialog.dispatchEvent(new Event("close"));
    await new Promise(resolve=>setImmediate(resolve));
    assert.deepEqual(saved,replace ? [] : [["regions.origine","it"]]);
    assert.deepEqual([...page.selectedRegions],replace ? [] : ["it"]);
    assert.deepEqual([...page.draws.at(-1)],replace ? ["0","1","2"] : ["1","2"]);
  }
});

test("À reprendre écarte les films finis et retrouve les reprises au-delà des titres récents",async()=>{
  const page=catalog("films",5);
  page.recent=["1","0","2"];
  page.viewed={"0":{completed:true,resumable:false},"1":{resumable:true,time:100},"3":{resumable:true,time:200}};
  page.storeGet=()=>({"0":400,"1":65,"2":12,"3":31,"4":45});
  page.indexItems=async()=>new Map(page.projection.byKind.movie.map(i=>[i.id,i]));
  page.sublist=":recents";
  await page.browse("films");
  assert.deepEqual([...page.draws[0]],["3","1","4"]);
});

test("Gérer les listes depuis Films rouvre les listes de films même après un dossier de séries",async()=>{
  const page=catalog();
  page.location={};
  page.byRoom=new Map([["favoris",{scope:"series",sublist:"personal:ancien",folded:true}]]);
  page.regionPreferences={};
  page.normalizeCatalogQuery=()=>({watched:"any"});
  runInNewContext(app.match(/^function readRoom\([^]*?^}/m)[0],page);
  await page.browse("films");
  page.buttons.get("Gérer les listes").click();
  assert.equal(page.location.hash,"favoris");
  page.readRoom("favoris");
  assert.equal(page.activeScope,"films");
  assert.equal(page.sublist,"");
  assert.equal(page.folded,false);
});

test("Favoris compte les trois rubriques en un passage et abandonne les grandes listes quittées",async()=>{
  for (const leave of [false,true]) {
    const page=catalog("favoris"),keys=Array.from({length:90000},(_,i)=>String(i));
    let reads=0,sections=0;
    page.favorites={Favoris:keys};
    page.readSections=()=>{sections++;return [];};
    page.savedKeys=()=>keys;
    page.indexItems=async()=>({get:key=>{reads++;return page.projection.byKind.movie[Number(key)];}});
    page.pause=async()=>{if (leave) page.viewGeneration++;};
    await page.browse("favoris");
    if (leave) {
      assert.equal(page.draws.length,0);
      assert.ok(reads<=1024,reads+" accès malgré annulation");
    } else {
      assert.deepEqual([...page.draws[0]],["0","1","2"]);
      assert.ok(reads<=90000,reads+" accès pour le comptage et la grille");
      assert.equal(sections,1);
    }
  }
});

test("dans Favoris le tri des films ne réordonne pas les chaînes du dossier du dock",async()=>{
  const page=catalog("favoris");
  page.projection.byKind.live=[{id:"a",kind:"live",title:"A",added:1},{id:"b",kind:"live",title:"B",added:2}];
  page.readSections=()=>[{id:"liste",keys:["a","b","0"],folder:true}];
  page.favorites={Favoris:["b"]};
  page.activeScope="direct";
  page.sublist="dock:liste";
  page.sortOrder="recent";
  page.indexItems=async()=>new Map([...page.projection.byKind.live,...page.projection.byKind.movie].map(item=>[item.id,item]));
  for (const name of ["savedKeys","pinnedKeys"]) runInNewContext(app.match(new RegExp("^function "+name+"\\([^]*?^}", "m"))[0],page);
  await page.browse("favoris");
  assert.deepEqual([...page.draws[0]],["a","b"]);
  assert.equal(page.sortOrder,"recent");
  page.activeScope="films";
  await page.browse("favoris");
  assert.deepEqual([...page.draws[1]],["0"]);
});
