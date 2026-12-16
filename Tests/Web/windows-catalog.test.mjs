import test from "node:test";
import assert from "node:assert/strict";
import {historyRows,guideWindow} from "../../web/windows-catalog.mjs";

test("Windows resolves recent series and filters real unfinished films in this library only",()=>{
  const index=new Map([["a",{id:"a",kind:"movie"}],["b",{id:"b",kind:"series"}],["c",{id:"c",kind:"movie"}]]);
  const viewed={a:{resumable:true,time:100},episode:{seriesKey:"b",time:120},c:{completed:true,time:110},old:{resumable:true}};
  const recent=["episode","c","old","a","b"];
  assert.deepEqual(historyRows("movie",index,recent,viewed).map(x=>x.id),["c","a"]);
  assert.deepEqual(historyRows("movie",index,recent,viewed,true).map(x=>x.id),["a"]);
  assert.deepEqual(historyRows("series",index,recent,viewed).map(x=>x.id),["b"]);
  assert.deepEqual(historyRows("live",index,recent,viewed),[]);
});
test("guide shows two hours, clips the boundaries, leaves gaps and avoids overlap",()=>{
  const min=60000, rows=[[-20,15],[10,30],[60,180],[240,270]].map(([start,end])=>({start:start*min,end:end*min}));
  assert.deepEqual(guideWindow(rows,0).map(({left,width})=>[left,width]),[[0,.125],[.125,.125],[.5,.5]]);
  assert.deepEqual(guideWindow(rows,300*min),[]);
});
