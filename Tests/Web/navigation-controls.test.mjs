import test from "node:test";
import assert from "node:assert/strict";
import { mountControls } from "../../web/controls.mjs";

function controls(t) {
  t.mock.method(Date, "now", () => 1800000000000);
  let writes = 0;
  class Node extends EventTarget {
    children = [];
    attributes = {};
    dataset = {};
    classList = {remove() {}};
    append(...nodes) { this.children.push(...nodes); }
    get firstChild() { return this.children[0]; }
    get lastChild() { return this.children.at(-1); }
    getAttribute(key) { return this.attributes[key]; }
    setAttribute(key, value) { writes++; this.attributes[key] = value; }
    querySelector() { return new Node(); }
    remove() {}
  }
  for (const [key, fallback] of Object.entries({hidden:false, disabled:false, textContent:"", value:""}))
    Object.defineProperty(Node.prototype, key, {
      get() { return this["_" + key] ?? fallback; },
      set(value) { writes++; this["_" + key] = value; },
    });
  globalThis.document = Object.assign(new EventTarget(), {createElement:()=>new Node()});
  globalThis.window = new EventTarget();
  t.after(() => { delete globalThis.document; delete globalThis.window; });
  const panel = new Node(), video = Object.assign(new Node(), {duration:100, currentTime:10, paused:true});
  video.dataset.kind = "movie";
  mountControls(panel, video, {liveRange:()=>null}, {
    skipSeconds:()=>15, timer:()=>{}, timerLabel:()=>"Minuterie",
  });
  const [progress, actions] = panel.lastChild.children;
  return {video, progress, actions, update() {
    writes = 0;
    video.dispatchEvent(new Event("timeupdate"));
    return writes;
  }};
}

test("les événements vidéo identiques ne réécrivent pas les commandes du lecteur", t => {
  const {video, progress, actions, update} = controls(t);
  assert.equal(update(), 0);
  video.currentTime = 11;
  assert.equal(update(), 2);
  assert.equal(progress.firstChild.textContent, "0:11");
  assert.equal(progress.children[1].value, "110");
  video.dataset.kind = "live";
  video.muted = true;
  update();
  assert.ok(progress.hidden);
  assert.equal(actions.lastChild.lastChild.textContent, "Muet");
  assert.equal(update(), 0);
});

test("25 000 chaînes : le zapping suit le filtre et retrouve la chaîne suivante sans reparcourir la liste", async () => {
  const {adjacentChannel} = await import("../../web/controls.mjs");
  const items = Array.from({length:25000},(_,id)=>({kind:"live",id}));
  let scans = 0;
  items.findIndex = function (...args) { scans++; return Array.prototype.findIndex.apply(this,args); };
  let at = items[24900];
  for (let i=0;i<100;i++) at = adjacentChannel(items, items, at.id, 1);
  assert.equal(at.id, 0);
  assert.equal(scans, 1);
  const filtered = [items[0],items[5]];
  assert.equal(adjacentChannel(filtered,items,0,-1),items[5]);
  assert.equal(adjacentChannel(filtered,items,6,-1),items[5]);
  assert.equal(adjacentChannel([items[0]],items,0,1),undefined);
  assert.equal(adjacentChannel([{kind:"movie",id:0}],items,0,-1),items.at(-1));
  assert.equal(adjacentChannel([],[],5,1),undefined);
});
