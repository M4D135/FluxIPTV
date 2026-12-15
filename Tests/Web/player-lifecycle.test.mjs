import test from "node:test";
import assert from "node:assert/strict";
import { createPlayer } from "../../web/player.mjs";

class Video extends EventTarget {
  dataset = { kind: "movie" };
  currentTime = 0;
  duration = 600;
  videoWidth = 1280;
  readyState = 4;
  preload = "metadata";
  callbacks = new Map();
  serial = 0;
  loads = 0;
  requestVideoFrameCallback(fn) { this.callbacks.set(++this.serial, fn); return this.serial; }
  cancelVideoFrameCallback(id) { this.callbacks.delete(id); }
  play() { this.paused = false; return Promise.resolve(); }
  pause() { this.paused = true; }
  load() { this.loads++; }
  removeAttribute(name) { delete this[name]; }
  canPlayType() { return ""; }
}

test("un zapping en pleine reprise libère chaque rappel d’image et le préchargement", t => {
  const v = new Video(), p = createPlayer(v, () => {});
  t.after(() => p.stop());
  for (let n = 0; n < 30; n++) {
    p.play("https://media.invalid/" + n + ".mp4", true, [], 90);
    v.onloadeddata();
    v.onseeked();
    const id = v.serial, callback = v.callbacks.get(id);
    v.callbacks.delete(id);
    callback(0, { mediaTime: 0 });
    assert.equal(v.callbacks.size, 2);
    p.stop();
    assert.equal(v.callbacks.size, 0);
    assert.equal(v.src, undefined);
    assert.equal(v.preload, "metadata");
  }
  assert.equal(v.loads, 60);
});

test("une ancienne playlist HLS ne touche plus aux pistes du lecteur suivant", async t => {
  const manifests = [];
  class Hls {
    static isSupported() { return true; }
    static Events = { ERROR: "error", MANIFEST_PARSED: "ready" };
    static DefaultConfig = { loader: class {} };
    on(name, callback) { if (name === "ready") manifests.push(callback); }
    loadSource() {}
    attachMedia() {}
    destroy() {}
  }
  globalThis.window = { Hls };
  globalThis.document = { createElement: () => ({}), head: { append: script => script.onload() } };
  const v = new Video(), p = createPlayer(v, () => {});
  t.after(() => { p.stop(); delete globalThis.window; delete globalThis.document; });
  p.play("https://media.invalid/old.m3u8");
  await new Promise(resolve => setImmediate(resolve));
  p.play("https://media.invalid/current.mp4");
  assert.ok(manifests.length);
  for (const late of manifests) late();
  assert.equal(v.src, "https://media.invalid/current.mp4");
});

test("les pistes de métadonnées restent intactes pendant un changement de sous-titres", t => {
  const v = new Video(), p = createPlayer(v, () => {});
  t.after(() => p.stop());
  v.textTracks = [{kind:"metadata",mode:"hidden"}, {kind:"captions",mode:"disabled",language:"fr"}, {kind:"chapters",mode:"hidden"}];
  p.play("https://media.invalid/film.mp4", true, [], 0, true, null, { policy:{subtitleMode:"always"} });
  v.onloadeddata();
  assert.deepEqual(v.textTracks.map(track => track.mode), ["hidden","showing","hidden"]);
  assert.deepEqual(p.tracks().subtitles.map(t=>t.label), ["Désactivés","fr"]);
  p.selectTrack("subtitles",-1);
  assert.deepEqual(v.textTracks.map(track => track.mode), ["hidden","disabled","hidden"]);
});

test("Pause après le déplacement de reprise ne déclenche pas une erreur pour image manquante", t => {
  t.mock.timers.enable({apis:["setTimeout","setInterval"]});
  const v=new Video(),p=createPlayer(v,()=>{},()=>5);
  t.after(()=>p.stop());
  p.play("https://media.invalid/example.mp4",true,[],120);
  v.onloadeddata();
  v.onseeked();
  v.pause(); v.dispatchEvent(new Event("pause"));
  t.mock.timers.tick(10000);
  assert.equal(v.dataset.failed,undefined);
  assert.equal(v.dataset.positioning,undefined);
  assert.equal(p.lastPosition,120);
  assert.equal(p.report().state,"paused");
  assert.equal(v.callbacks.size,1);
});

test("Lecture après refus du démarrage automatique réarme le délai de réponse", async t => {
  t.mock.timers.enable({apis:["setTimeout","setInterval"]});
  const v=new Video(),p=createPlayer(v,()=>{},()=>5);
  t.after(()=>p.stop());
  v.readyState=0;
  v.play=async ()=>{throw new DOMException("denied","NotAllowedError");};
  p.play("https://media.invalid/example.mp4");
  await Promise.resolve();
  t.mock.timers.tick(6000);
  assert.equal(v.dataset.failed,undefined);
  delete v.play;
  await v.play();
  v.dispatchEvent(new Event("play"));
  t.mock.timers.tick(5000);
  assert.equal(v.dataset.failed,"true");
});

for (const afterSeek of [false,true]) test("un nouveau déplacement pendant la reprise prévaut " +
  (afterSeek ? "après le premier seeked" : "avant le premier seeked"), t => {
  t.mock.timers.enable({apis:["setTimeout","setInterval"]});
  const v=new Video(),p=createPlayer(v,()=>{},()=>5);
  t.after(()=>p.stop());
  p.play("https://media.invalid/example.mp4",true,[],120);
  v.onloadeddata();
  v.seeking=true;
  v.dispatchEvent(new Event("seeking"));
  if (afterSeek) {
    v.seeking=false;
    v.onseeked();
  }
  t.mock.timers.tick(4000);
  v.currentTime=afterSeek ? 90 : 150;
  v.seeking=true;
  v.dispatchEvent(new Event("seeking"));
  t.mock.timers.tick(1500);
  assert.equal(v.dataset.failed,undefined);
  assert.equal(p.lastPosition,120);
  v.seeking=false;
  v.onseeked();
  const id=v.serial, frame=v.callbacks.get(id);
  v.callbacks.delete(id);
  frame(0,{mediaTime:v.currentTime});
  assert.equal(v.callbacks.size,1);
  assert.equal(p.lastPosition,v.currentTime);
  assert.equal(v.dataset.positioning,undefined);
  t.mock.timers.tick(6000);
  assert.equal(v.dataset.failed,undefined);
});

test("le refus de lecture automatique laisse un délai à la recherche de position déjà engagée", async t => {
  t.mock.timers.enable({apis:["setTimeout","setInterval"]});
  const v=new Video(),p=createPlayer(v,()=>{},()=>5);
  t.after(()=>p.stop());
  v.play=async ()=>{throw new DOMException("denied","NotAllowedError");};
  p.play("https://media.invalid/example.mp4",true,[],120);
  v.onloadeddata();
  await Promise.resolve();
  t.mock.timers.tick(5000);
  assert.equal(v.dataset.failed,"true");
  assert.equal(v.dataset.positioning,undefined);
  assert.equal(p.lastPosition,120);
});

test("un déplacement après les métadonnées et avant loadeddata garde la priorité sur la reprise", t=>{
  t.mock.timers.enable({apis:["setTimeout","setInterval"]});
  const v=new Video(),p=createPlayer(v,()=>{},()=>5);
  t.after(()=>p.stop());
  v.readyState=1;
  p.play("https://media.invalid/example.mp4",true,[],120);
  v.dispatchEvent(new Event("loadedmetadata"));
  v.seeking=true; v.currentTime=165;
  v.dispatchEvent(new Event("seeking"));
  v.readyState=2;
  v.onloadeddata();
  assert.equal(v.currentTime,165);
  assert.equal(p.lastPosition,120);
  v.seeking=false;
  v.onseeked();
  const id=v.serial, frame=v.callbacks.get(id);
  v.callbacks.delete(id);
  frame(0,{mediaTime:165});
  assert.equal(p.lastPosition,165);
  assert.equal(v.dataset.positioning,undefined);
});

test("une recherche déjà terminée avant loadeddata ne demande pas un second seeked",t=>{
  t.mock.timers.enable({apis:["setTimeout","setInterval"]});
  const v=new Video(),p=createPlayer(v,()=>{},()=>5);
  t.after(()=>p.stop());
  v.readyState=1;
  p.play("https://media.invalid/example.mp4",false,[],120);
  v.seeking=true; v.currentTime=0;
  v.dispatchEvent(new Event("seeking"));
  v.seeking=false; v.dispatchEvent(new Event("seeked"));
  v.readyState=4;
  v.onloadeddata();
  t.mock.timers.tick(5000);
  assert.equal(v.currentTime,0);
  assert.equal(p.lastPosition,0);
  assert.equal(v.dataset.failed,undefined);
});

test("la fin de l’épisode pendant la confirmation de reprise annule le délai d’image",t=>{
  t.mock.timers.enable({apis:["setTimeout","setInterval"]});
  const v=new Video(),p=createPlayer(v,()=>{},()=>5);
  t.after(()=>p.stop());
  v.dataset.kind="episode";
  p.play("https://media.invalid/example.mp4",true,[],120);
  v.onloadeddata();
  v.seeking=true; v.currentTime=599.9;
  v.dispatchEvent(new Event("seeking"));
  v.seeking=false;
  v.onseeked();
  v.currentTime=v.duration; v.ended=true; v.paused=true;
  v.dispatchEvent(new Event("ended"));
  t.mock.timers.tick(10000);
  assert.equal(p.report().state,"ended");
  assert.equal(v.dataset.positioning,undefined);
  assert.equal(v.dataset.failed,undefined);
  assert.equal(v.callbacks.size,0);
  assert.equal(p.lastPosition,600);
});

test("Pause avant la première image suspend le délai et Lecture le réarme", t=>{
  t.mock.timers.enable({apis:["setTimeout","setInterval"]});
  const v=new Video(),p=createPlayer(v,()=>{},()=>5);
  t.after(()=>p.stop());
  v.readyState=1;
  p.play("https://media.invalid/example.mp4");
  v.pause(); v.dispatchEvent(new Event("pause"));
  t.mock.timers.tick(10000);
  assert.equal(v.dataset.failed,undefined);
  assert.equal(p.report().state,"paused");
  v.play(); v.dispatchEvent(new Event("play"));
  t.mock.timers.tick(5000);
  assert.equal(v.dataset.failed,"true");
});

test("un catalogue restauré avec des adresses de secours invalides laisse lire le flux principal", t=>{
  const v=new Video(),p=createPlayer(v,()=>{});
  t.after(()=>p.stop());
  for(const invalid of [null,{url:"invalide"}]) {
    p.play("https://media.invalid/example.mp4",true,invalid);
    assert.equal(v.src,"https://media.invalid/example.mp4");
    v.onloadeddata();
    assert.equal(p.report().state,"playing");
    p.stop();
    assert.equal(v.src,undefined);
  }
});
