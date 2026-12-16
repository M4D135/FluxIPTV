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

test("Windows applies stall detection only to active playback and honors the reconnect switch",t=>{
  t.mock.timers.enable({apis:["setTimeout","setInterval"]});
  for (const reconnectOnDemand of [true,false]) {
    const v=new Video();
    const p=createPlayer(v,()=>{},undefined,undefined,undefined,null,()=>({stallTimeout:5,retries:1,reconnectOnDemand}));
    p.play("https://media.invalid/demo.mp4",true);
    v.onloadeddata();v.dispatchEvent(new Event("playing"));
    v.dispatchEvent(new Event("waiting"));
    t.mock.timers.tick(3000);
    v.pause();v.dispatchEvent(new Event("pause"));
    t.mock.timers.tick(3000);
    assert.equal(p.report().reconnections,0);
    v.play();v.dispatchEvent(new Event("playing"));
    v.dispatchEvent(new Event("waiting"));
    t.mock.timers.tick(5000);
    assert.equal(p.report().state,reconnectOnDemand ? "reconnecting" : "failed");
    assert.equal(p.report().reconnections,Number(reconnectOnDemand));
    p.stop();t.mock.timers.tick(20000);
    assert.equal(v.src,undefined);
  }
  assert.equal(recoveryDelay(4,{attempts:5,transient:true,wanted:true,remaining:45}),20000);
  assert.equal(recoveryDelay(0,{attempts:0,transient:true,wanted:true,remaining:45}),null);
});
