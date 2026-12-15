import test from "node:test";
import assert from "node:assert/strict";
import { createPlayer } from "../../web/player.mjs";

class Hls {
  static ErrorTypes={NETWORK_ERROR:"network"};
  static Events={ERROR:"error",MANIFEST_PARSED:"parsed"};
  static DefaultConfig={loader:class {}};
  static isSupported(){ return true; }
  static instances=[];
  constructor(config) {this.config=config; Hls.instances.push(this);}
  parsed=[];
  on(name,fn){
    if (name==="error") this.error=fn;
    if (name==="parsed") this.parsed.push(fn);
  }
  attachMedia(video){this.video=video;}
  loadSource(url){this.url=url;}
  destroy(){if(this.broken) throw Error("incomplete engine");}
}
function fixture(t, message=()=>{}) {
  globalThis.window={Hls};
  globalThis.document={createElement:()=>({remove(){}}),head:{append:script=>script.onload()}};
  const v=Object.assign(new EventTarget(),{
    dataset:{kind:"movie"}, pause(){}, play(){return Promise.resolve();},load(){},removeAttribute(name){delete this[name];},
    canPlayType:()=>"",disableRemotePlayback:false,
  });
  const p=createPlayer(v,message);
  t.after(()=>{delete globalThis.window;delete globalThis.document;p.stop();});
  return {p,v};
}
const tick=()=>new Promise(resolve=>setImmediate(resolve));
const source="https://media.invalid/example.m3u8";

test("un moteur de lecture mal initialisé reste rechargeable", async t => {
  const {p,v}=fixture(t);
  delete window.Hls;
  p.play(source);
  await tick();
  assert.equal(v.dataset.failed,"true");
  window.Hls=Hls;
  p.play(source);
  await tick();
  assert.equal(v.dataset.failed,undefined);
  assert.equal(Hls.instances.at(-1).video,v);
});

test("une erreur de destruction du moteur ne bloque pas la sortie",async t=>{
  const {p,v}=fixture(t);
  p.play(source);
  await tick();
  const engine=Hls.instances.at(-1);
  assert.equal(engine.video,v);
  engine.broken=true;
  v.src="blob:fixture";
  p.stop();
  assert.equal(v.src,undefined);
  assert.equal(v.hidden,true);
  assert.equal(v.disableRemotePlayback,false);
});

test("le refus HTTP 511 d’une ancienne adresse ne condamne pas la chaîne qui a pris le relais",async t=>{
  const {p,v}=fixture(t);
  t.mock.timers.enable({apis:["setTimeout","setInterval"]});
  v.dataset.kind="live";
  p.play(source,true,["https://media.invalid/second.mp4"]);
  await tick();
  Hls.instances.at(-1).error("error",{fatal:true,type:"network",response:{code:511}});
  Object.assign(v,{videoWidth:1280,readyState:4,currentTime:8,duration:Infinity});
  v.onloadeddata();
  v.dispatchEvent(new Event("playing"));
  v.dispatchEvent(new Event("ended"));
  assert.equal(p.report().reconnections,1);
  assert.equal(v.dataset.failed,undefined);
});

test("un HTTP 511 sans image ne disparaît pas derrière un second refus HLS",async t=>{
  const messages=[];
  const {p:player,v}=fixture(t,text=>messages.push(text));
  v.dataset.kind="live";
  player.play(source,true,["https://media.invalid/second.m3u8"]);
  await tick();
  for(const code of [511,503]) {
    Hls.instances.at(-1).error("error",{fatal:true,type:"network",response:{code}});
    await tick();
  }
  assert.equal(v.dataset.failed,"true");
  assert.match(messages.at(-1),/HTTP 511/);
});

test("HLS choisit la meilleure piste ordinaire dans la langue du profil, y compris au repli",async t=>{
  const {p,v}=fixture(t);
  const policy={audioLanguage:"en",manual:{}};
  p.play(source,true,["https://media.invalid/other.m3u8"],0,true,null,{policy});
  for (let n=0;n<2;n++) {
    await tick();
    const hls=Hls.instances.at(-1);
    hls.audioTracks=[
      {lang:"fra",name:"Français",attrs:{CHANNELS:"8"}},
      {lang:"eng",name:"Stereo",attrs:{CHANNELS:"2"}},
      {lang:"en",name:"English",attrs:{CHANNELS:"6/JOC"}},
      {lang:"eng",name:"Commentary",attrs:{CHANNELS:"8"}},
      {lang:"eng",name:"English AD",audioDescription:true,attrs:{CHANNELS:"8"}}
    ];
    hls.audioTrack=0;
    for(const fn of hls.parsed) fn();
    p.applyPolicy();
    assert.equal(hls.audioTrack,2);
    if (!n) hls.error("error",{fatal:true,type:"media"});
    else {
      policy.manual.audio={language:"eng",label:"Commentary"};
      p.selectTrack("audio",3);
      for(const fn of hls.parsed) fn();
      v.onloadeddata();
      assert.equal(hls.audioTrack,3);
    }
  }
});

test("après la première image HLS, un refus 421 ne redemande pas la playlist interdite",async t=>{
  const messages=[];
  const {p,v}=fixture(t,s=>messages.push(s));
  t.mock.timers.enable({apis:["setTimeout","setInterval"]});
  Object.assign(v,{currentTime:42,readyState:4,duration:5400,paused:false});
  p.play(source);
  await tick();
  v.onloadeddata();
  Hls.instances.at(-1).error("error",{fatal:true,type:"network",response:{code:421}});
  assert.equal(p.report().reconnections,0);
  assert.equal(p.report().state,"failed");
  assert.match(messages.at(-1),/autre fournisseur/);
});
