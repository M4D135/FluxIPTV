import test from "node:test";
import assert from "node:assert/strict";
import { filmPreview } from "../../web/film-preview.mjs";

class Element extends EventTarget {
  children = [];
  classList = { add(){}, remove(){}, toggle(){} };
  isConnected = true;
  dataset = {};
  constructor(name) { super(); this.name=name; }
  append(...nodes) {
    for (const n of nodes) { n.parentNode=this; this.children.push(n); }
  }
  replaceChildren(...nodes) { this.children=[]; this.append(...nodes); }
  remove() { this.parentNode.children=this.parentNode.children.filter(c=>c!==this); this.isConnected=false; }
  contains(node) { return this===node || this.children.some(n=>n.contains?.(node)); }
  focus() { document.activeElement=this; }
  setAttribute(name,value) { this[name]=value; }
  removeAttribute(name) { delete this[name]; }
  play() { return Promise.resolve(); }
  pause() {}
  load() {}
}

function sheet(t, item={title:"Essai",trailer:"AAAAAAAAAAA"}, hidden=false) {
  t.mock.timers.enable({apis:["setTimeout","setInterval"]});
  const controller = new AbortController(), dialog = new Element("dialog"), host = new Element("aside"), slot = new Element("div");
  let next, covered = false;
  globalThis.document = Object.assign(new EventTarget(), {
    hidden, body:new Element("body"), createElement:name=>new Element(name),
    createTextNode:textContent=>({textContent}), querySelector:()=>covered ? {} : null,
  });
  globalThis.window = new EventTarget();
  globalThis.location = new URL("https://player.invalid");
  globalThis.MutationObserver = class { constructor(cb){next=cb;} observe(){} disconnect(){next=null;} };
  globalThis.requestAnimationFrame = () => 1;
  globalThis.cancelAnimationFrame = () => {};
  const requests = [];
  t.mock.method(globalThis,"fetch", async (url,{signal}) => {
    requests.push(signal);
    return new Promise(resolve=>signal.addEventListener("abort",()=>resolve(new Response("{}"))));
  });
  dialog.open = true;
  const preview=filmPreview(item,dialog,controller.signal);
  preview.update(item,host,slot,true);
  t.after(() => {
    controller.abort();
    for (const name of ["window","document","location","MutationObserver","requestAnimationFrame","cancelAnimationFrame"]) delete globalThis[name];
  });
  const button = host.children[0].children[0];
  return {preview, controller, slot, dialog, host, button, requests, cover(value){ covered=value; next?.(); }};
}

test("un épisode lancé au-dessus d’une bande-annonce coupe image et recherche même sans toggle", t => {
  const box=sheet(t);
  box.button.onclick();
  assert.equal(box.slot.children.length,1);
  box.cover(true);
  assert.equal(box.slot.children.length,0);
  assert.ok(box.requests.length && box.requests.every(signal=>signal.aborted));
  t.mock.timers.tick(10000);
  assert.equal(box.slot.children.length,0);
});

test("une fiche ouverte en arrière-plan ne charge ni vidéo ni recherche", t => {
  const box=sheet(t,undefined,true);
  t.mock.timers.tick(6000);
  assert.equal(box.requests.length,0);
  assert.equal(box.slot.children.length,0);
  document.hidden=false;
  document.dispatchEvent(new Event("visibilitychange"));
  assert.ok(box.requests.length);
  t.mock.timers.tick(6000);
  assert.equal(box.slot.children.length,0,"le retour ne lance pas un extrait tout seul");
});

test("un lecteur intégré sans réponse est retiré et rend le focus à la fiche", t => {
  const box=sheet(t);
  box.button.onclick();
  t.mock.timers.tick(15000);
  assert.equal(box.slot.children.length,0);
  assert.equal(document.activeElement,box.button);
  assert.equal(box.button.disabled,false);
});

test("le compte à rebours reste à cinq secondes et la sortie libère la vidéo du fournisseur", t => {
  const box=sheet(t,{title:"Extrait",trailer:"https://media.invalid/trailer.mp4"});
  t.mock.timers.tick(4999);
  assert.equal(box.slot.children.length,0);
  t.mock.timers.tick(1);
  const video=box.slot.children[0].children[0].children[0];
  assert.equal(video.src,"https://media.invalid/trailer.mp4");
  assert.ok(video.muted);
  box.controller.abort();
  t.mock.timers.tick(60000);
  assert.equal(video.src,undefined);
  assert.equal(video.onended,null);
  assert.equal(box.slot.children.length,0);
  assert.equal(box.requests.length,0);
});

test("une fiche enrichie avant la réponse du fournisseur garde sa bande-annonce tardive", t => {
  const box=sheet(t,{title:"Extrait"});
  assert.ok(box.button.disabled);
  box.preview.update({title:"Extrait",trailer:"https://media.invalid/trailer.mp4"},box.host,box.slot,true);
  assert.equal(box.button.disabled,false);
  assert.ok(box.requests.every(signal=>signal.aborted));
  box.button.onclick();
  const video=box.slot.children[0].children[0].children[0];
  assert.equal(video.src,"https://media.invalid/trailer.mp4");
});

test("l’année reçue après la première fiche remplace la recherche de l’homonyme",async t=>{
  const result=url=>({asked:Date.now(),result:{found:[{url,speech:{}}]}});
  const old="https://media.invalid/old.mp4",current="https://media.invalid/current.mp4";
  globalThis.localStorage={getItem:()=>JSON.stringify({
    "essai|||fr||":result(old),"essai|2021||fr||":result(current)
  })};
  t.after(()=>delete globalThis.localStorage);
  const box=sheet(t,{title:"Essai"});
  await Promise.resolve();
  box.preview.update({title:"Essai",year:2021},box.host,box.slot,true);
  box.button.onclick();
  const video=box.slot.children[0].children[0].children[0];
  assert.equal(video.src,current);
  box.preview.update({title:"Essai",year:"2021",synopsis:"Suite"},box.host,box.slot,true);
  assert.equal(video.src,current);
  assert.equal(box.requests.length,0);
});

test("une fiche qui identifie tardivement l’extrait comme le film arrête la vidéo",t=>{
  const trailer="https://media.invalid/movie.mp4";
  const box=sheet(t,{title:"Essai",trailer});
  box.button.onclick();
  const video=box.slot.children[0].children[0].children[0];
  box.preview.update({title:"Essai",trailer,url:trailer},box.host,box.slot,true);
  assert.equal(video.src,undefined);
  assert.equal(box.slot.children.length,0);
});

test("YouTube qui répond par son état seul libère la relance et ne réécrit pas les commandes", t=>{
  const box=sheet(t);
  box.button.onclick();
  const embed=box.slot.children[0].children[0].children[0];
  const play=box.host.children[0].children[1].children[0];
  const outgoing=[];
  const source=embed.contentWindow={postMessage:s=>outgoing.push(JSON.parse(s))};
  const notify=state=>window.dispatchEvent(Object.assign(new Event("message"),{
    origin:"https://www.youtube-nocookie.com",source,data:{event:"infoDelivery",info:{playerState:state}}
  }));
  t.mock.timers.tick(500);
  assert.equal(outgoing.length,1);
  notify(1);
  assert.equal(play.textContent,"Pause");
  let writes=0, label=play.textContent;
  Object.defineProperty(play,"textContent",{get:()=>label,set:value=>{writes++;label=value;}});
  for(let n=0;n<50;n++) notify(1);
  t.mock.timers.tick(20000);
  assert.equal(outgoing.filter(m=>m.event==="listening").length,1);
  assert.equal(writes,0);
  notify(2);
  assert.equal(label,"Lecture");
  assert.equal(box.slot.children.length,1);
});

test("le repli YouTube vers Dailymotion laisse la télécommande sur la commande de la fiche", t=>{
  const result={asked:Date.now(),result:{found:[{dailymotion:"x123456",speech:{}}]}};
  globalThis.localStorage={getItem:()=>JSON.stringify({"essai|||fr||":result})};
  t.after(()=>delete globalThis.localStorage);
  const box=sheet(t);
  box.button.onclick();
  const youtube=box.slot.children[0].children[0].children[0];
  assert.ok(youtube.src.includes("youtube-nocookie"));
  assert.notEqual(document.activeElement,box.button);
  youtube.onerror();
  const daily=box.slot.children[0].children[0].children[0];
  assert.ok(daily.src.includes("dailymotion"));
  assert.equal(document.activeElement===box.button,true);
  box.button.onclick();
  assert.equal(box.slot.children.length,0);
});
