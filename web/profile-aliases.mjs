// Merge former physical stream keys into each stable work key. Unknown keys survive.
// Each output can be written independently and the operation is idempotent on retry.
export function reconcileKeys(previous, aliases) {
  const canon = key => aliases.get(key) || key;
  const keys = list => [...new Set(list.map(canon))];
  const collections = Object.fromEntries(Object.entries(previous.collections).map(([name,list])=>[name,keys(list)]));
  const sections = previous.sections.map(s=>({...s,keys:keys(s.keys)}));
  const viewed = {...previous.viewed}, progress = {...previous.progress};
  for (const [from,to] of aliases) {
    if (from===to) continue;
    const a=viewed[from], b=viewed[to], pa=progress[from], pb=progress[to];
    if (a || b) {
      const latest = !b || (a && Number(a.time || 0)>Number(b.time || 0)) ? a : b;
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
