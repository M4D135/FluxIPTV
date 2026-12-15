import { trimHistory } from "../../web/watched.mjs";
import { adjacentChannel } from "../../web/controls.mjs";
import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { runInNewContext } from "node:vm";
import { movieResumeKey, versionRecovery } from "../../web/playback-experience.mjs";

// Exercise the application handlers without launching a player or making any requests.
const source = await readFile(new URL("../../web/app.mjs", import.meta.url), "utf8");
function handlers(state, ...names) {
  for (const name of names) {
    const body = source.match(new RegExp("^function " + name + "\\([^]*?^}", "m"));
    assert.ok(body, name);
    runInNewContext('"use strict";\n' + body[0], state);
  }
  return state;
}
const nothing = () => {};

test("switching cuts uses the destination key and ignores an obsolete choice", async () => {
  for (const mode of ["equal", "separate", "unknown", "changed", "closed"]) {
    const other = {id:"b", kind:"movie", title:"Other"};
    const panel = {box:{open:true}, body:{prepend:nothing}};
    let choose, play;
    const state = handlers({
      movieResumeKey, versionRecovery, remainingVersions:()=>[other], physicalRef:i=>i.id, separateRef:i=>"v:"+i.id,
      nowPlaying:{id:"a", kind:"movie"}, playRequest:1, playbackSerial:1, source:{}, playDialog:{open:true},
      player:{lastPosition:123}, projection:{versions:{key:()=>1}, workIDs:new Set(["b"])},
      prefs:{resume:"on"}, triedVersions:new Set(), viewed:{}, resumeKey:"v:a",
      measuredDurations:{a:800, b:mode==="unknown" ? undefined : 800}, keyFor:async()=>"work",
      storeGet:()=>mode==="separate" ? {"v:b":201} : {}, uiText:x=>x, playbackTime:String, el:nothing,
      openItem:nothing, permitted:()=>true,
      openPersonalList:(_title, _list, _open, actions)=>{ choose=actions[0][1]; return panel; },
      startPlayer:(item, key, time)=>{ play=[item.id, key, time]; },
    }, "playableKey", "offerVersion");
    state.offerVersion();
    const waiting = choose();
    if (mode === "changed") state.playRequest++;
    if (mode === "closed") panel.box.open = false;
    await waiting;
    const expected = {equal:["b","work",123], separate:["b","v:b",201], unknown:["b","v:b",0]};
    assert.deepEqual(play, expected[mode], mode);
  }
});

test("only an uninterrupted end or an explicit action can advance to the next episode", () => {
  for (const mode of ["normal", "replay", "seeking", "stale", "exit", "manual"]) {
    const elements = {}, video = {ended:true, seeking:false};
    let active, plays = 0, timers = 0;
    const state = handlers({
      video, playbackSerial:1, openPlayer(){ plays++; }, nextEpisode:()=>({id:"next"}),
      prefs:{nextEpisode:"on"}, tvRemote:false, playDialog:{open:true}, nextEpisodeTimer:0,
      setInterval(run){ active=run; return ++timers; }, clearInterval(){ active=null; },
      itemHistoryKeys:new Map(), cleanEpisode:x=>x, nowPlaying:{id:"old"}, uiText:x=>x, button:(_,run)=>run,
      $:id=>elements[id] ??= {replaceChildren(play){ this.play=play; }},
    }, "offerNextEpisode", "cancelNextEpisode");
    state.offerNextEpisode();
    state.offerNextEpisode();
    assert.equal(timers, 1);
    if (mode === "replay") video.ended = false;
    if (mode === "seeking") video.seeking = true;
    if (mode === "stale") state.playbackSerial++;
    if (mode === "exit") state.playDialog.open = false;
    if (mode === "manual") elements["#next-episode-actions"].play();
    for (let n=0; n<11; n++) active?.();
    assert.equal(plays, ["normal", "manual"].includes(mode) ? 1 : 0, mode);
    assert.equal(active, null);
  }
});

test("rapid channel presses advance from the pending channel without reading film history", async () => {
  const channels = Array.from({length:25000}, (_,n)=>({kind:"live",id:String(n)}));
  const pending = [], plays = [];
  let reads = 0;
  const state = {
    adjacentChannel, playRequest:0, pendingChannel:null, playDialog:{open:true}, source:{}, viewGeneration:0,
    currentRows:channels, projection:{byKind:{live:channels}}, nowPlaying:channels.at(-2),
    permitted:()=>true, keyFor:item=>new Promise(resolve=>pending.push({item,resolve})),
    startPlayer(item,key,time){ plays.push([item.id,key,time]); state.nowPlaying=item; },
    storeGet(){ reads++; return {}; }, playableKey:(_,shared)=>shared,
  };
  const change = source.match(/^    changeChannel\(step\) \{[^]*?^    \},/m)[0];
  const open = source.match(/^async function openPlayer\([^]*?^}/m)[0];
  runInNewContext('"use strict";\n'+open+'\nthis.move = ({'+change+'}).changeChannel;',state);
  state.move(1); state.move(1); state.move(1); state.move(-1);
  assert.deepEqual(pending.map(x=>x.item.id), ["24999","0","1","0"]);
  for (const {resolve,item} of pending.splice(0).reverse()) resolve("key-"+item.id);
  await new Promise(resolve=>setImmediate(resolve));
  assert.deepEqual(plays,[["0","key-0",0]]);
  state.currentRows=[channels[0],channels[2],channels[3]];
  state.move(1);
  state.viewGeneration++;
  state.move(-1);
  assert.deepEqual(pending.map(x=>x.item.id), ["2","3"]);
  for (const {resolve,item} of pending) resolve("key-"+item.id);
  await new Promise(resolve=>setImmediate(resolve));
  assert.deepEqual(plays,[["0","key-0",0],["3","key-3",0]]);
  assert.equal(reads,0);
});

test("invalid native positions preserve a mark, repeat events skip storage and failed saves retry", () => {
  const video={currentTime:60,duration:600,dataset:{}};
  const old={fraction:0.1,duration:600,resumable:true};
  let saved={film:60};
  let reads=0, writes=0, full=false;
  const state=handlers({
    nowPlaying:null,resumeKey:"film",viewed:{film:old},lastSavedPosition:null,
    $:()=>video,document:{querySelectorAll:()=>[]},shelfCache:new Map(),
    storeGet:()=>{reads++;return {...saved};},
    storePut:(key,value)=>{
      writes++;
      if (key === "progress") saved=value;
      return !(full && key === "viewed");
    },
    trimHistory,keptOrTold:ok=>ok,
  },"recordPosition","saveWatchMaps");
  for(const [seconds,duration] of [[60,0],[60,-1],[NaN,600],[Infinity,600],[60,NaN]]) {
    video.currentTime=seconds; video.duration=duration;
    state.recordPosition();
  }
  assert.equal(state.viewed.film,old);
  assert.equal(reads,0);
  video.currentTime=91; video.duration=600;
  state.recordPosition(); state.recordPosition();
  assert.equal(saved.film,91);
  assert.deepEqual([reads,writes],[1,2]);
  const previous=state.viewed.film;
  full=true; video.currentTime=105; state.recordPosition();
  assert.equal(saved.film,91);
  assert.equal(state.viewed.film,previous);
  assert.equal(writes,5); // progress, failed mark and rollback after the first two writes
  full=false; state.recordPosition(); state.recordPosition();
  assert.equal(saved.film,105);
  assert.deepEqual([reads,writes],[3,7]);
  video.ended=true;
  state.recordPosition(); state.recordPosition();
  assert.equal(saved.film,undefined);
  assert.equal(state.viewed.film.completed,true);
  assert.deepEqual([reads,writes],[4,9]);
});
