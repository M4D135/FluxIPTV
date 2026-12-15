import test from "node:test";
import assert from "node:assert/strict";
import {createPlayer} from "../../web/player.mjs";
import {createSleepTimer,archiveItem,chooseTrack,recoveryDelay,movieResumeKey,sameCut} from "../../web/playback-experience.mjs";
import {parseM3U} from "../../web/catalogue.mjs";

test("la minuterie privilégie l’arrêt, consomme une fin par session et compte la pause",()=>{
  let now=0; const t=createSleepTimer(()=>now);
  assert.ok(t.episodes(2,"s"));assert.equal(t.end(1,"s"),false);assert.equal(t.end(1,"s"),false);assert.ok(t.end(2,"s"));assert.equal(t.end(2,"s"),false);
  t.episodes(1,"s");t.enter("different");assert.equal(t.end(3,"s"),false);
  t.minutes(3);now+=180000;assert.ok(t.expired());assert.equal(t.expired(),false);
  t.minutes(3);t.cancel();now+=180000;assert.equal(t.expired(),false);
});
test("le replay n’utilise que la fenêtre, la chaîne et le modèle explicitement annoncés",()=>{
  const now=Date.parse("2026-03-29T05:00:00Z"),p={start:now-7200000,end:now-3600000,title:"Matin"};
  const [ch]=parseM3U('#EXTM3U\n#EXTINF:-1 tvg-type="live" catchup="append" catchup-source="?utc={utc}&duration={duration:60}" catchup-days="3",Chaîne\nhttps://media.invalid/channel.ts');
  const replay=archiveItem(ch,p,now);
  assert.equal(new URL(replay.url).searchParams.get("duration"),"60");assert.equal(replay.parentalChannel,ch.id);assert.notEqual(ch.id,replay.id);
  for(const entry of [{...p,start:now+1,end:now+1000},{...p,start:now-7*86400000},{...p,end:p.start}]) assert.equal(archiveItem(ch,entry,now),null);
  assert.equal(archiveItem({...ch,archive:null},p,now),null);
  assert.equal(archiveItem({...ch,archive:{...ch.archive,template:"?bad={unknown}"}},p,now),null);
  const xt={...ch,streamId:"12",archive:{mode:"xc",days:5,zone:"Europe/Paris"},url:"https://media.invalid/live/user/test/12.ts"};
  assert.match(new URL(archiveItem(xt,p,now).url).pathname,/timeshift\/user\/test\/60\/2026-03-29:05-00\/12.ts$/);
  assert.equal(archiveItem({...xt,archive:{...xt.archive,zone:undefined}},p,now),null);
  const overlap=Date.parse("2026-10-25T01:15:00Z");
  assert.equal(archiveItem(xt,{...p,start:overlap,end:overlap+60000},overlap+180000),null);
});
test("les choix de langues survivent au changement d’ordre sans inférer une piste forcée de son libellé",()=>{
  const a=[{id:2,label:"Commentaire",language:"fr"},{id:4,label:"VF",language:"fr"}];
  assert.equal(chooseTrack(a,{kind:"audio",preference:"fr"}),4);
  assert.equal(chooseTrack([{...a[1],id:9},a[0]],{kind:"audio",manual:a[1],preference:"en"}),9);
  assert.equal(chooseTrack([{id:1,label:"Forced",language:"en"}],{kind:"subtitles",mode:"forced",preference:"en"}),-1);
  assert.equal(chooseTrack([{id:1,forced:true,language:"fr"}],{kind:"subtitles",mode:"forced",preference:"fr"}),1);
  assert.equal(chooseTrack([{id:1,language:"fr"}],{kind:"subtitles",manual:{off:true},mode:"always"}),-1);
});
class Video extends EventTarget {
  dataset={kind:"movie"};paused=false;currentTime=0;duration=600;readyState=4;videoWidth=1280;videoHeight=720;audioTracks=[];
  play(){this.paused=false;return Promise.resolve();}pause(){this.paused=true;}load(){}
  removeAttribute(name){delete this[name];}canPlayType(){return "probably";}
}
test("une coupure VOD reprend à la dernière position au délai prévu ; l’arrêt annule la tâche et le diagnostic reste à champs fermés",t=>{
  t.mock.timers.enable({apis:["setTimeout","setInterval"]});
  const v=new Video(),p=createPlayer(v,()=>{});p.play("https://media.invalid/private.mp4?token=hidden",true);
  v.onloadeddata();v.dispatchEvent(new Event("playing"));v.currentTime=83;v.dispatchEvent(new Event("timeupdate"));
  v.error={code:2};v.onerror();assert.equal(p.report().state,"reconnecting");assert.equal(p.report().reconnections,1);
  v.error=null;t.mock.timers.tick(1000);assert.ok(v.src.includes("private.mp4"));
  v.currentTime=0;v.onloadeddata();assert.equal(v.currentTime,83);v.onseeked();v.dispatchEvent(new Event("playing"));
  v.error={code:2};v.onerror();p.stop();t.mock.timers.tick(30000);assert.equal(v.src,undefined);
  assert.ok(!JSON.stringify(p.report()).includes("hidden"));assert.equal(p.report().hardwareDecoding,null);
});
test("une pause, un refus HTTP ou une fin normale ne déclenchent pas une reconnexion",()=>{
  const options={transient:true,wanted:true,ended:false,remaining:100};
  assert.deepEqual([0,1,2,3].map(n=>recoveryDelay(n,options)),[1000,2500,5000,null]);
  for(const patch of [{status:403},{transient:false},{wanted:false},{ended:true},{remaining:0}]) assert.equal(recoveryDelay(0,{...options,...patch}),null);
});


test("la reprise partagée accepte uniquement le même flux ou deux durées mesurées compatibles",()=>{
  const shared="œuvre", separate="source:version-movie-17", physical="source:movie-17";
  const base={shared,separate,physical,duration:undefined,progress:{},history:{}};
  assert.equal(movieResumeKey(base),shared);
  const known={...base,progress:{[shared]:95},history:{[shared]:{duration:600,physicalID:"source:movie-16"}}};
  assert.equal(movieResumeKey(known),separate);
  assert.equal(movieResumeKey({...known,duration:960}),separate);
  assert.equal(movieResumeKey({...known,duration:600.3}),shared);
  assert.equal(movieResumeKey({...known,physical:"source:movie-16"}),shared);
  assert.equal(movieResumeKey({...known,duration:600,progress:{[shared]:95,[separate]:50}}),separate);
  assert.equal(sameCut(NaN,600),false);
});

test("après Lecture manuelle la reconnexion VOD repart seule à la dernière position", t => {
  t.mock.timers.enable({apis:["setTimeout","setInterval"]});
  const v = new Video(), p = createPlayer(v, () => {});
  t.after(() => p.stop());
  p.play("https://media.invalid/film.mp4", false);
  v.onloadeddata();
  assert.ok(v.paused);
  v.play();
  v.dispatchEvent(new Event("playing"));
  v.currentTime = 86;
  v.dispatchEvent(new Event("timeupdate"));
  v.error = {code:2};
  v.onerror();
  v.error = null;
  t.mock.timers.tick(1000);
  assert.equal(v.paused, false);
  v.currentTime = 0;
  v.onloadeddata();
  assert.equal(v.currentTime, 86);
});

test("une pause avant la première image reste en vigueur au changement de lecteur", t => {
  const v = new Video(), p = createPlayer(v, () => {});
  t.after(() => p.stop());
  p.play("https://media.invalid/a.mp4", true, ["https://media.invalid/b.mp4"]);
  v.readyState = 0;
  v.pause();
  v.dispatchEvent(new Event("pause"));
  v.error = {code:3};
  v.onerror();
  assert.equal(v.src, "https://media.invalid/b.mp4");
  assert.ok(v.paused);
});

test("la relance d’un direct ne cherche jamais une ancienne position de la chaîne", t => {
  const v = new Video(), p = createPlayer(v, () => {});
  t.after(() => p.stop());
  v.dataset.kind = "live";
  p.play("https://media.invalid/channel.mp4", true, [], 52);
  v.onloadeddata();
  assert.equal(v.currentTime, 0);
  v.currentTime = 93;
  v.dispatchEvent(new Event("timeupdate"));
  assert.equal(p.lastPosition, 0);
});

test("une VOD bloquée sans erreur reprend après le délai, sauf si elle repart ou est en pause", t => {
  t.mock.timers.enable({apis:["setTimeout","setInterval"]});
  const v = new Video(), p = createPlayer(v, () => {}, () => 5);
  t.after(() => p.stop());
  p.play("https://media.invalid/film.mp4");
  v.onloadeddata();
  v.currentTime = 113;
  const fire = type => v.dispatchEvent(new Event(type));
  fire("timeupdate");
  v.readyState = 2;
  fire("waiting");
  t.mock.timers.tick(4500);
  fire("playing");
  t.mock.timers.tick(5000);
  assert.equal(p.report().reconnections, 0);
  fire("waiting");
  v.pause(); fire("pause");
  t.mock.timers.tick(7000);
  assert.equal(p.report().reconnections, 0);
  v.play(); fire("play");
  fire("waiting");
  t.mock.timers.tick(4000);
  fire("waiting");
  t.mock.timers.tick(1000);
  assert.equal(p.report().reconnections, 1);
  assert.equal(p.report().state, "reconnecting");
  assert.equal(p.lastPosition, 113);
});

test("une chaîne bloquée se reconnecte, un aperçu déconnecté laisse la place au logo", t => {
  t.mock.timers.enable({apis:["setTimeout","setInterval"]});
  for (const interactive of [true, false]) {
    const v = new Video(), p = createPlayer(v, () => {}, () => 5);
    v.dataset.kind = "live";
    p.play("https://media.invalid/live.mp4", true, [], 0, interactive);
    v.onloadeddata();
    v.readyState = 2;
    v.dispatchEvent(new Event("waiting"));
    t.mock.timers.tick(5250);
    if (interactive) {
      assert.equal(p.report().reconnections, 1);
      assert.equal(v.src, "https://media.invalid/live.mp4");
    } else {
      assert.equal(v.dataset.failed, "true");
      assert.equal(v.src, undefined);
    }
    p.stop();
  }
});

test("Lecture manuelle ne reste pas indéfiniment sur une source qui ne répond pas", t => {
  t.mock.timers.enable({apis:["setTimeout","setInterval"]});
  const v = new Video(), p = createPlayer(v, () => {}, () => 5);
  t.after(() => p.stop());
  v.readyState = 0;
  p.play("https://media.invalid/film.mp4", false);
  t.mock.timers.tick(10000);
  assert.equal(v.dataset.failed, undefined);
  v.play(); v.dispatchEvent(new Event("play"));
  t.mock.timers.tick(5000);
  assert.equal(v.dataset.failed, "true");
});

test("les langues Android à trois lettres et les variantes régionales suivent le profil", () => {
  for (const [language, preference] of [["fra","fr"], ["fre","fr"], ["ENG","en-GB"], ["deu","de"], ["ger","de"], ["spa","es"], ["ita","it"], ["por","pt-BR"]]) {
    const tracks = [{id:1,language:"und"},{id:2,language,forced:true}];
    assert.equal(chooseTrack(tracks, {kind:"audio",preference}), 2);
    assert.equal(chooseTrack(tracks, {kind:"subtitles",preference,mode:"forced"}), 2);
  }
  const tracks = [{id:2,language:"fr",label:"VF"}, {id:3,language:"fr",label:"VF 5.1",selected:true}];
  assert.equal(chooseTrack(tracks,{kind:"audio",preference:"fr"}), 3);
  assert.equal(chooseTrack(tracks,{kind:"audio",manual:{label:"VF",language:"fra"}}), 2);
});

test("le replay réutilise le fuseau entre les émissions et n’en calcule aucun pour les secondes UTC", t => {
  const format = Intl.DateTimeFormat;
  let created=0;
  t.mock.method(Intl, "DateTimeFormat", function(...args) { created++; return new format(...args); });
  const now=Date.parse("2026-02-01T04:00Z");
  const channel={kind:"live",id:"A",url:"https://media.invalid/channel.ts",archive:{mode:"append",template:"?t={utc}",days:4}};
  const p={start:now-7200000,end:now-3600000};
  assert.ok(archiveItem(channel,p,now));
  assert.equal(created,0);
  channel.archive={...channel.archive,template:"?t={Y}-{m}-{d}_{H}{M}",zone:"Asia/Kathmandu"};
  for (let n=0;n<100;n++) {
    const replay=archiveItem(channel,{...p,start:p.start-n*60000},now);
    assert.ok(replay);
    if(!n) assert.equal(new URL(replay.url).searchParams.get("t"),"2026-02-01_0745");
  }
  assert.equal(created,1);
});

test("les vignettes de déplacement évitent la reprise en cours et les allers-retours déjà capturés", async t => {
  const {framePreviews}=await import("../../web/playback-experience.mjs");
  const frames = framePreviews(), v = new Video();
  let draws=0;
  globalThis.document={createElement:()=>({getContext:()=>({drawImage(){draws++;}})})};
  t.after(()=>delete globalThis.document);
  v.dataset.positioning="true";
  frames.capture(v);
  assert.equal(draws,0);
  delete v.dataset.positioning;
  for (let n=0;n<40;n++) {
    v.currentTime=85; frames.capture(v);
    v.currentTime=100; frames.capture(v);
  }
  assert.equal(draws,2);
  assert.equal(frames.nearest(87).seconds,85);
  frames.clear();
  assert.equal(frames.nearest(85),undefined);
  frames.capture(v);
  assert.equal(draws,3);
  for(let n=0;n<32;n++) { v.currentTime=115+10*n; frames.capture(v); }
  assert.equal(frames.nearest(100),undefined);
});

test("une première image isolée ne laisse pas le film bloqué après waiting", t=>{
  t.mock.timers.enable({apis:["setTimeout","setInterval"]});
  const v=new Video(),p=createPlayer(v,()=>{},()=>5);
  t.after(()=>p.stop());
  v.readyState=0;
  p.play("https://media.invalid/example.mp4");
  v.dispatchEvent(new Event("waiting"));
  v.readyState=2;
  v.onloadeddata();
  assert.equal(p.report().interruptions,0);
  t.mock.timers.tick(5000);
  assert.equal(p.report().state,"reconnecting");
  assert.equal(p.report().interruptions,1);
});

test("une progression partielle pendant waiting laisse un nouveau délai puis relance le film", t=>{
  t.mock.timers.enable({apis:["setTimeout","setInterval"]});
  const v=new Video(),p=createPlayer(v,()=>{},()=>5);
  t.after(()=>p.stop());
  p.play("https://media.invalid/example.mp4");
  v.onloadeddata();
  v.readyState=2;
  v.dispatchEvent(new Event("waiting"));
  v.currentTime=83;
  t.mock.timers.tick(5000);
  assert.equal(p.report().reconnections,0);
  t.mock.timers.tick(5000);
  assert.equal(p.report().reconnections,1);
  assert.equal(p.lastPosition,83);
});

test("une recherche web bloquée reste surveillée et un déplacement terminé libère le délai", t=>{
  t.mock.timers.enable({apis:["setTimeout","setInterval"]});
  const v=new Video(),p=createPlayer(v,()=>{},()=>5);
  t.after(()=>p.stop());
  p.play("https://media.invalid/example.mp4");
  v.onloadeddata();
  function seek(target) {
    v.seeking=true; v.currentTime=target; v.readyState=1;
    v.dispatchEvent(new Event("seeking"));
    v.dispatchEvent(new Event("waiting"));
  }
  seek(90); t.mock.timers.tick(4500);
  v.readyState=4; v.seeking=false; v.dispatchEvent(new Event("seeked"));
  t.mock.timers.tick(10000);
  assert.equal(p.report().reconnections,0);
  assert.equal(p.report().interruptions,0);
  seek(130); t.mock.timers.tick(4500);
  seek(140); t.mock.timers.tick(4500);
  assert.equal(p.report().reconnections,0);
  t.mock.timers.tick(500);
  assert.equal(p.report().reconnections,1);
  assert.equal(p.lastPosition,90);
});

test("les deux occurrences d’une heure locale répétée ne désignent pas le même replay M3U", ()=>{
  const now=Date.parse("2026-10-25T05:00Z");
  const channel={kind:"live",id:"A",url:"https://media.invalid/channel.ts",archive:{
    mode:"append",template:"?t={Y}-{m}-{d}_{H}{M}",zone:"Europe/Paris",days:4
  }};
  const replay=(utc,template=channel.archive.template)=>{
    const start=Date.parse("2026-10-25T"+utc+"Z");
    return archiveItem({...channel,archive:{...channel.archive,template}},{start,end:start+60000},now);
  };
  assert.ok(replay("02:30"));
  for (const utc of ["00:30","01:30"]) {
    assert.equal(replay(utc),null);
    assert.ok(replay(utc,"?t={utc}"));
    assert.ok(replay(utc,"?t={H}{M}&start=${start}"));
  }
});

test("la reprise VOD ne répète que les erreurs HTTP temporaires reconnues",()=>{
  const base={transient:true,wanted:true,ended:false,remaining:80};
  for (const status of [0,undefined,408,429,500,502,503,504])
    assert.equal(recoveryDelay(0,{...base,status}),1000);
  for (const status of [400,401,403,404,405,410,421,451,501,505,511])
    assert.equal(recoveryDelay(0,{...base,status}),null);
});

test("la reconnexion web vise le dernier déplacement sans valider le marque-page à l’avance",t=>{
  t.mock.timers.enable({apis:["setTimeout","setInterval"]});
  const v=new Video(),p=createPlayer(v,()=>{},()=>5);
  t.after(()=>p.stop());
  p.play("https://media.invalid/example.mp4");
  v.onloadeddata();
  v.currentTime=83; v.dispatchEvent(new Event("timeupdate"));
  function seek(target) {
    v.seeking=true; v.currentTime=target; v.readyState=1;
    v.dispatchEvent(new Event("seeking"));
  }
  seek(130); seek(140);
  t.mock.timers.tick(5000);
  assert.equal(p.lastPosition,83);
  t.mock.timers.tick(1000);
  v.currentTime=0; v.seeking=false; v.readyState=4;
  v.onloadeddata();
  assert.equal(v.currentTime,140);
  seek(250);
  v.error={code:2}; v.onerror(); v.error=null;
  t.mock.timers.tick(2500);
  v.currentTime=0; v.seeking=false; v.readyState=4;
  v.onloadeddata();
  assert.equal(v.currentTime,250);
  v.onseeked();
  assert.equal(p.lastPosition,250);
});

test("une recherche avant la première image suit la vidéo de secours même sans reprise initiale",t=>{
  const v=new Video(),p=createPlayer(v,()=>{});
  t.after(()=>p.stop());
  p.play("https://media.invalid/a.mp4",true,["https://media.invalid/b.mp4"]);
  v.readyState=1; v.seeking=true; v.currentTime=215;
  v.dispatchEvent(new Event("seeking"));
  v.error={code:3}; v.onerror(); v.error=null;
  v.readyState=4; v.seeking=false; v.currentTime=0;
  v.onloadeddata();
  assert.equal(v.currentTime,215);
});
