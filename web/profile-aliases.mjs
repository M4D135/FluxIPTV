import { sameCut } from "./playback-experience.mjs";
// Merge former physical stream keys into each stable work key. Unknown keys survive.
// Each output can be written independently and the operation is idempotent on retry.
export function reconcileKeys(previous, aliases, physical = new Map()) {
  const timestamp = value => (Number.isFinite(Number(value)) ? Number(value) : Date.parse(value)) || 0;
  const canon = key => aliases.get(key) || key;
  const keys = list => [...new Set(list.map(canon))];
  const collections = Object.fromEntries(Object.entries(previous.collections).map(([name,list])=>[name,keys(list)]));
  const sections = previous.sections.map(s=>({...s,keys:keys(s.keys)}));
  const viewed = {...previous.viewed}, progress = {...previous.progress};
  for (const [from,to] of aliases) {
    if (from===to) continue;
    let a=viewed[from], b=viewed[to];
    const pa=progress[from], pb=progress[to], stream=physical.get(from);
    if (stream) {
      if (a && !a.physicalID) a={...a,physicalID:stream.ref};
      if (b && !b.physicalID && physical.has(to)) b={...b,physicalID:physical.get(to).ref};
      if ((pa>0 || a?.duration>0) && (pb>0 || b?.duration>0) && !sameCut(a?.duration,b?.duration) && a?.physicalID!==b?.physicalID) {
        if (a && !viewed[stream.separate]) viewed[stream.separate]=a;
        if (pa!=null && progress[stream.separate]==null) progress[stream.separate]=pa;
        if (b) viewed[to]=b;
        delete viewed[from]; delete progress[from];
        continue;
      }
    }
    if (a || b) {
      const latest = !b || (a && timestamp(a.time)>timestamp(b.time)) ? a : b;
      viewed[to] = {...latest,completed:!!(a?.completed || b?.completed)};
      if (latest?.seriesKey) viewed[to].seriesKey=canon(latest.seriesKey);
      if (latest===a && pa!=null) progress[to]=pa;
      else if (pb==null && pa!=null) progress[to]=pa;
    } else if (pb==null && pa!=null) progress[to]=pa;
    delete viewed[from]; delete progress[from];
  }
  for(const [key,entry] of Object.entries(viewed)) if(entry?.seriesKey && aliases.has(entry.seriesKey)) viewed[key]={...entry,seriesKey:canon(entry.seriesKey)};
  return {collections,sections,viewed,progress,recents:keys(previous.recents)};
}
