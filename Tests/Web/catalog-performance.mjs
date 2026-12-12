// Run with node --expose-gc. Baseline is the 0.9.65 web grid comparator (app.mjs).
import assert from "node:assert/strict";
import {performance} from "node:perf_hooks";
import {projectCatalogue} from "../../web/profile-catalog.mjs";
const pause=()=>new Promise(resolve=>setImmediate(resolve));
const lib={activeProfile:{hiddenIDs:[]},allows:()=>true,corrected:i=>i};
const median=list=>[...list].sort((a,b)=>a-b)[Math.floor(list.length/2)];
import {execFileSync} from "node:child_process";
import {fileURLToPath} from "node:url";

async function sample(n) {
  const rows=Array.from({length:n},(_,i)=>({id:"movie-"+i,kind:"movie",title:"Épisode "+((i*2654435761)%n),group:"Comédie"}));
  globalThis.benchmarkRows=rows;
  global.gc?.();const before=process.memoryUsage().heapUsed;
  let now=performance.now(), old=[...rows].sort((a,b)=>a.title.localeCompare(b.title,"fr"));
  const baselineSortMS=performance.now()-now;
  assert.equal(old.length,n);
  globalThis.benchmarkHold=old; global.gc?.();const baselineRetainedHeapDeltaMiB=(process.memoryUsage().heapUsed-before)/1048576;
  old=null;delete globalThis.benchmarkHold;global.gc?.();
  now=performance.now();const catalog=await projectCatalogue(rows,"test",lib,[],pause,new AbortController().signal), projectionMS=performance.now()-now;
  let slice=performance.now(),maxSortSliceMS=0;
  async function yieldInput(){maxSortSliceMS=Math.max(maxSortSliceMS,performance.now()-slice);await pause();slice=performance.now();}
  now=performance.now();const first=await catalog.sortedKind("movie","az",yieldInput,()=>true),naturalColdMS=performance.now()-now;
  slice=performance.now();now=performance.now();await catalog.sortedKind("movie","az",yieldInput,()=>true);const naturalHotMS=performance.now()-now;
  assert.equal(first[0].title,"Épisode 0");assert.equal(first.at(-1).title,"Épisode "+(n-1));
  globalThis.benchmarkHold=[catalog,first];global.gc?.(); const retainedHeapDeltaMiB=(process.memoryUsage().heapUsed-before)/1048576;
  return {baselineSortMS,projectionMS,naturalColdMS,naturalHotMS,maxSortSliceMS,baselineRetainedHeapDeltaMiB,retainedHeapDeltaMiB};
}
if(process.argv[2]) console.log(JSON.stringify(await sample(Number(process.argv[2]))));
else for(const n of [60000,165000]) {
  const samples=Array.from({length:3},()=>JSON.parse(execFileSync(process.execPath,["--expose-gc",fileURLToPath(import.meta.url),String(n)],{encoding:"utf8"})));
  const summary=Object.fromEntries(Object.keys(samples[0]).map(k=>[k,k==="maxSortSliceMS" ? Math.max(...samples.map(s=>s[k])) : median(samples.map(s=>s[k]))]));
  console.log(JSON.stringify({n,passes:samples.length,...summary}));
}
