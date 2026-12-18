import { emptyPortableState, previewPersonalBackup } from "./personal-library.mjs";
import { folderIcon } from "./windows-shelves.mjs";

export function portableScope(fingerprint) {
  const hex = /^[a-f0-9]{64}$/i.test(fingerprint) ? fingerprint.slice(0,32) : "00000000000040008000000000000001";
  return [hex.slice(0,8),hex.slice(8,12),hex.slice(12,16),hex.slice(16,20),hex.slice(20)].join("-");
}

export function rewriteReferences(profile, reference, source) {
  const p = JSON.parse(JSON.stringify(profile));
  for (const field of ["allowedIDs", "hiddenIDs"]) p[field] = p[field].map(reference);
  for (const g of p.hiddenGroups) g.sourceID = source(g.sourceID);
  for (const c of [...p.collections, ...p.portableState.favoriteLists, ...p.portableState.dockSections]) c.itemIDs = c.itemIDs.map(reference);
  for (const f of p.followedSeries) {
    f.id = reference(f.id); f.sourceID = source(f.sourceID);
    f.episodeIDs = f.episodeIDs.map(reference); f.newEpisodeIDs = f.newEpisodeIDs.map(reference);
  }
  for (const o of p.overrides) o.id = reference(o.id);
  for (const r of p.smartShelves) if (r.sourceID) r.sourceID = source(r.sourceID);
  for (const h of p.portableState.history) {
    h.id = reference(h.id); if (h.seriesID) h.seriesID = reference(h.seriesID);
  }
  return p;
}

export function inspectReferences(text, selectedAlias, scope, known) {
  const preview = previewPersonalBackup(text), aliases = new Set(), found = new Set(), missing = new Set();
  const norm = id => /^[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}$/i.test(id) ? id.toLowerCase() : id;
  const assigned = alias => selectedAlias && norm(alias)===norm(selectedAlias) && scope;
  // A declined association must stay inert even for an import on the original device.
  const unassigned = alias => scope && norm(alias)===norm(scope) ? "00000000-0000-0000-0000-000000000000" : alias;
  function routed(id) {
    const pos = id.indexOf(":");
    if (pos < 0 || id.startsWith("unresolved:")) { missing.add(id); return id; }
    const alias = id.slice(0,pos), stream = id.slice(pos+1);
    aliases.add(norm(alias));
    const mapped=assigned(alias);
    if (mapped && known(stream)) { found.add(id); return scope + ":" + stream; }
    missing.add(id); return (mapped ? scope : unassigned(alias)) + ":" + stream;
  }
  const assign = alias => { aliases.add(norm(alias)); return assigned(alias) ? scope : unassigned(alias); };
  const profiles = preview.profiles.map(p => rewriteReferences(p, routed, assign));
  const output = JSON.stringify({format: preview.format, schemaVersion: preview.schemaVersion, exportedAt: preview.exportedAt, profiles});
  return { text: output, aliases: [...aliases], found: found.size, missing: missing.size, summary: preview.summary };
}

export function capturePortable({ favorites, sections, viewed, progress, keyRef, kindFor, audioPreferences }) {
  const state = emptyPortableState();
  const fallback = key => keyRef(key) || (/^[a-f0-9]{64}$/.test(key) ? "unresolved:" + key : key);
  for (const [index, [name, keys]] of Object.entries(favorites).entries()) {
    const groups = new Map();
    for (const key of keys) {
      const kind = kindFor(key) || "movie";
      if (!groups.has(kind)) groups.set(kind, new Set());
      groups.get(kind).add(fallback(key));
    }
    if (!groups.size) groups.set("movie", new Set());
    for (const [kind, ids] of groups) state.favoriteLists.push({ id: "favorites-" + index + "-" + kind, name, kind, isDefault:name === "Favoris", itemIDs:[...ids] });
  }
  // The icon of a folder goes by the name that the Mac knows, and with the folder it stands in, even
  // where neither is shown.
  const known = new Set(sections.map(s => s.id));
  state.dockSections = sections.map(s => ({id:s.id, name:s.name, itemIDs:[...new Set(s.keys.map(fallback))],
    symbol:s.folder ? folderIcon(s.symbol)?.[0] || s.symbol || "folder" : "star", ...(known.has(s.parentID) ? {parentID:s.parentID} : {})}));
  for (const key of new Set([...Object.keys(viewed), ...Object.keys(progress)])) {
    const v = viewed[key] || {}, seconds = Math.max(0, Math.min(604800, Number(progress[key]) || 0));
    const duration = Math.max(seconds, Math.min(604800, Number(v.duration) || (v.fraction > 0 && seconds ? seconds/v.fraction : 0)));
    const entry = {id:fallback(key), seconds:v.completed && !v.resumable ? duration : seconds, duration,
      completed:!!v.completed, updated:new Date(Number(v.time) || 0).toISOString()};
    if (Number.isFinite(v.kept?.time) && v.kept.time >= 0 && v.kept.time <= (duration || 604800)) entry.resumeAt = v.kept.time;
    if (v.seriesKey) entry.seriesID = fallback(v.seriesKey);
    const code = /^S(\d+) · E(\d+)$/.exec(v.code || "");
    if (code) { entry.season = Number(code[1]); entry.episode = Number(code[2]); }
    state.history.push(entry);
  }
  if (audioPreferences) state.audioPreferences = audioPreferences;
  return state;
}

export async function restorePortable(state, keyFor) {
  const keys = async ids => [...new Set(await Promise.all(ids.map(keyFor)))];
  const collections = Object.create(null), sections = [], viewed = Object.create(null), progress = Object.create(null);
  for (const f of state.favoriteLists) {
    const name = f.isDefault ? "Favoris" : f.name;
    collections[name] = [...new Set([...(collections[name] || []), ...await keys(f.itemIDs)])];
  }
  for (const folder of state.dockSections) sections.push({ id:folder.id, name:folder.name, folder:folder.id !== "shortcuts" && folder.symbol !== "star", keys:await keys(folder.itemIDs),
    ...(folder.symbol && folder.symbol !== "star" ? {symbol:folder.symbol} : {}), ...(folder.parentID ? {parentID:folder.parentID} : {}) });
  if (!sections.some(s => s.id === "shortcuts")) sections.unshift({id:"shortcuts", name:"Raccourcis", folder:false, keys:[]});
  for (const h of state.history) {
    const key = await keyFor(h.id);
    const resumable = h.seconds >= 30 && (!h.duration || (h.seconds / h.duration < 0.95 && h.duration - h.seconds >= 30));
    viewed[key] = { completed:h.completed, resumable,
      ...(h.resumeAt != null ? {kept:{time:h.resumeAt, fraction:h.duration ? h.resumeAt/h.duration : undefined}} : {}), duration:h.duration, fraction:h.duration ? h.seconds/h.duration : 0, time:Date.parse(h.updated),
      ...(h.seriesID ? {seriesKey:await keyFor(h.seriesID)} : {}), ...(h.season != null && h.episode != null ? {code:"S"+h.season+" · E"+h.episode} : {}) };
    if (h.seconds > 0 && (!h.completed || resumable)) progress[key] = h.seconds;
  }
  return { collections, sections, viewed, progress, tracks:state.audioPreferences };
}
