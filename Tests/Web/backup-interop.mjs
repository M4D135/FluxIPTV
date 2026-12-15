import fs from 'node:fs';
import {createPersonalLibrary, emptyPortableState} from "../../web/personal-library.mjs";
import {inspectReferences, restorePortable} from "../../web/personal-backup.mjs";
import assert from 'node:assert/strict';
const [work, mode] = process.argv.slice(2);
const src = '01234567-89ab-cdef-8123-456789abcdef', target='11111111-2222-4333-8444-555555555555', id=src+':movie-17';
const data = new Map(), storage={getItem:k=>data.get(k)??null,setItem:(k,v)=>data.set(k,v),removeItem:k=>data.delete(k)};
const library=createPersonalLibrary({storage});
if(mode==='export'){
  library.createCollection('Saga',[id]);
  library.hideGroup(src,'Autre');
  const state=emptyPortableState();
  state.history=[{id,seconds:51,duration:190,completed:true,updated:'2026-12-12T08:00:00Z'}];
  state.history.push({id:src+':episode-7-19',seriesID:src+':series-7',seconds:91,duration:0,completed:false,updated:'2026-12-12T08:00:00.001Z'});
  library.setPortableState(state); fs.writeFileSync(work+'/interop-web.json', library.exportBackup());
}else{
  const result=inspectReferences(fs.readFileSync(work+'/interop-apple.json','utf8'),src,target,s=>['movie-17','episode-7-19','series-7'].includes(s));
  assert.equal(result.found,3); assert.equal(result.missing,0);
  library.importBackup(result.text);
  const added=JSON.parse(result.text).profiles[0];
  assert.deepEqual(added.allowedIDs,[target+':movie-17']);assert.deepEqual(added.collections[0].itemIDs,[target+':movie-17']);assert.equal(added.hiddenGroups[0].sourceID,target);
  assert.equal(added.portableState.history[0].seconds,45);
  const imported = await restorePortable(added.portableState, async key=>key);
  assert.equal(imported.viewed[target+':movie-17'].completed,true);
  assert.equal(imported.progress[target+':movie-17'],45);
  assert.equal(imported.viewed[target+':episode-7-19'].seriesKey,target+':series-7');
  assert.equal(imported.progress[target+':episode-7-19'],91);
  console.log('Apple → web : import confirmé, autorisations, groupe, collection et reprise vérifiés.');
}
