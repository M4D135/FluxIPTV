import test from "node:test";
import assert from "node:assert/strict";
import { mountHomeShelf, metrics } from "../../web/home-shelf.mjs";

function shelfFixture(t, leave = () => {}) {
  class Element extends EventTarget {
    children = [];
    style = {setProperty() {}};
    classList = {add() {}, remove() {}};
    dataset = {};
    scrollLeft = 0;
    append(...children) { this.children.push(...children); }
    contains(node) { return node === this || this.children.some(c => c.contains(node)); }
    replaceChildren(...children) {
      if (this.contains(document.activeElement)) document.activeElement = document.body;
      this.children = children;
    }
    focus() { document.activeElement = this; this.dispatchEvent(new Event("focus")); }
    getBoundingClientRect() { return {left:0, right:50}; }
  }
  const bar = new Element(), host = new Element();
  globalThis.document = host.ownerDocument = {
    createElement:()=>new Element(), defaultView:{getComputedStyle:()=>({})},
    documentElement:{}, body:new Element(), activeElement:bar,
  };
  t.after(() => { delete globalThis.document; });
  const control = mountHomeShelf(host, {
    bar:()=>bar.focus(), heading:()=>"Films", button:()=>new Element(), leave, rest() {},
  });
  const show = (shelf, h=400) => control.show("films", shelf, metrics(h,1));
  return {control, show, bar, strip:host.children[0]};
}
const group = (...ids) => [{shape:"cover", tiles:ids.map(id=>({id}))}];

test("un recalcul de taille sans changement de colonnes garde les mêmes boutons", t => {
  const {control, show} = shelfFixture(t);
  const films = group("a","b");
  show(films);
  const before = control.node("b");
  control.focus("b");
  show(films, 401);
  assert.equal(control.node("b"), before);
  assert.equal(document.activeElement, before);
});

test("l’accueil retrouve le titre de la télécommande même si le pointeur a survolé son voisin", t => {
  const {control, show} = shelfFixture(t);
  show(group("a","b"));
  control.focus("b");
  control.node("a").dispatchEvent(Object.assign(new Event("pointermove"), {movementX:3}));
  show(group("b","a"));
  assert.equal(document.activeElement, control.node("b"));
});

test("si le titre disparaît, le focus rejoint une autre tuile puis le dock si le rayon disparaît", t => {
  const {control, show, bar} = shelfFixture(t);
  show(group("a","b"));
  control.focus("b");
  show(group("c"));
  assert.equal(document.activeElement, control.node("c"));
  control.clear();
  assert.equal(document.activeElement, bar);
});

function right(control,node) {
  node.closest=()=>node;
  control.handleKey({target:node,key:"ArrowRight",preventDefault(){},stopPropagation(){}});
}

test("les flèches ne relisent pas les 2 000 tuiles après chaque appui",t=>{
  const {control,show}=shelfFixture(t);
  const items=group(...Array.from({length:2000},(_,n)=>String(n)));
  let reads=0;
  items[0].tiles=new Proxy(items[0].tiles,{get(target,key){if(typeof key==="string" && /^\d+$/.test(key)) reads++;return target[key];}});
  show(items);
  control.focus("1000");
  reads=0;
  for(let n=0;n<10;n++) right(control,document.activeElement);
  assert.equal(document.activeElement,control.node("1010"));
  assert.ok(reads<=20,reads+" accès aux titres");
});

test("le défilement programmé de l’accueil respecte la réduction des animations",t=>{
  const {control,show,strip}=shelfFixture(t),motions=[];
  show(group("a","b"));
  control.node("b").getBoundingClientRect=()=>({left:75,right:125});
  strip.scrollBy=options=>motions.push(options.behavior);
  for (const mode of ["normal","profile","system","fluid","off"]) {
    document.body.dataset.quality=mode;
    document.body.dataset.motion=mode==="off" ? "off" : "on";
    document.body.classList.contains=()=>mode==="profile";
    document.defaultView.matchMedia=()=>({matches:mode==="system"});
    control.focus("a");
    right(control,document.activeElement);
  }
  assert.deepEqual(motions,["smooth","auto","auto","auto","auto"]);
});

test("remplacer une rangée survolée arrête l’aperçu de la tuile détachée",t=>{
  let leaves=0;
  const {control,show}=shelfFixture(t,()=>leaves++);
  const films=group("a","b");
  show(films);
  control.node("a").dispatchEvent(Object.assign(new Event("pointermove"),{movementX:1}));
  show(films);
  assert.equal(leaves,0);
  show(group("c"));
  assert.equal(leaves,1);
  control.clear();
  assert.equal(leaves,1);
});
