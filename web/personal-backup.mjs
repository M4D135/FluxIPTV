import { emptyPortableState, previewPersonalBackup, rewriteReferences } from "./personal-library.mjs";
import { positionFromHistory } from "./watched.mjs";

export function portableScope(fingerprint) {
  const hex = /^[a-f0-9]{64}$/i.test(fingerprint) ? fingerprint.slice(0,32) : "00000000000040008000000000000001";
  return [hex.slice(0,8),hex.slice(8,12),hex.slice(12,16),hex.slice(16,20),hex.slice(20)].join("-");
}

export { rewriteReferences };

const unresolved = id => /^[a-f0-9]{64}$/i.test(id) ? "unresolved:" + id : id;

export function inspectReferences(text, selectedAlias, scope, known) {
  const preview = previewPersonalBackup(text), aliases = new Set(), found = new Set(), missing = new Set();
  const uuid = /^[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}$/i;
  const norm = id => uuid.test(id) ? id.toLowerCase() : id;
  const assigned = alias => selectedAlias && norm(alias)===norm(selectedAlias) && scope;
  // An unpaired source may be opened later, even on this device.
  const reserved = new Set();
  // Keep already inactive references distinct from newly declined ones.
  const hasPending = text.includes('"unresolved:') || text.includes("\\u");
  const remember = ref => { if (ref.startsWith("unresolved:")) reserved.add(ref); return ref; };
  function inactive(ref) {
    let candidate = "unresolved:" + ref;
    while (reserved.has(candidate)) candidate = "unresolved:" + candidate;
    return candidate;
  }
  function routed(id, permission = false) {
    const pos = id.indexOf(":");
    if (pos < 0 || id.startsWith("unresolved:")) {
      missing.add(id);
      return /^[a-f0-9]{64}$/i.test(id) ? inactive(id) : id;
    }
    const alias = id.slice(0,pos), stream = id.slice(pos+1);
    aliases.add(norm(alias));
    const mapped=assigned(alias);
    if (mapped && known(stream)) { found.add(id); return scope + ":" + stream; }
    missing.add(id);
    // A future stream reusing a missing ID must not inherit a child's permission.
    if (mapped && !permission) return scope + ":" + stream;
    // Keep the original alias until an actual match is found.
    return mapped || uuid.test(alias) ? inactive(id) : id;
  }
  const assign = alias => {
    if (alias.startsWith("unresolved:")) return alias;
    aliases.add(norm(alias));
    return assigned(alias) ? scope : uuid.test(alias) ? inactive(alias) : alias;
  };
  const profiles = preview.profiles.map(p => {
    if (hasPending) {
      reserved.clear();
      rewriteReferences(p, remember, remember);
    }
    return rewriteReferences(p, id => routed(id), assign, id => routed(id, true));
  });
  const output = JSON.stringify({format: preview.format, schemaVersion: preview.schemaVersion, exportedAt: preview.exportedAt, profiles});
  return { text: output, aliases: [...aliases], found: found.size, missing: missing.size, summary: preview.summary };
}

export function capturePortable({ favorites, sections, viewed, progress, keyRef, kindFor, audioPreferences }) {
  const state = emptyPortableState();
  const fallback = key => keyRef(key) || unresolved(key);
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
  // The icon of a folder, and the folder it stands in, are not shown here: they go back as they came.
  const known = new Set(sections.map(s => s.id));
  state.dockSections = sections.map(s => ({id:s.id, name:s.name, itemIDs:[...new Set(s.keys.map(fallback))],
    symbol:s.folder ? s.symbol || "folder" : "star", ...(known.has(s.parentID) ? {parentID:s.parentID} : {})}));
  const history = new Map();
  for (const key of new Set([...Object.keys(viewed), ...Object.keys(progress)])) {
    const v = viewed[key] || {};
    const seconds = Math.max(0, Math.min(604800, Number(progress[key] ?? positionFromHistory(v)) || 0));
    const length = Number(v.duration) || (v.fraction > 0 && seconds ? seconds / v.fraction : 0);
    const duration = length > 0 ? Math.max(seconds, Math.min(604800, length)) : 0;
    const iso = typeof v.time === "string" && /^\d{4}-\d\d-\d\dT/.test(v.time);
    const updated = new Date((iso ? Date.parse(v.time) : Number(v.time)) || 0);
    const year = updated.getUTCFullYear();
    const entry = {id:fallback(key), seconds:v.completed && !v.resumable ? duration : seconds, duration,
      completed:!!v.completed, updated:(year >= 0 && year <= 9999 ? updated : new Date(0)).toISOString()};
    if (Number.isFinite(v.kept?.time) && v.kept.time >= 0 && v.kept.time <= (duration || 604800)) entry.resumeAt = v.kept.time;
    if (v.seriesKey) entry.seriesID = fallback(v.seriesKey);
    const code = /^S(\d+) · E(\d+)$/.exec(v.code || "");
    if (code && Number(code[1]) <= 10000 && Number(code[2]) <= 100000) { entry.season = Number(code[1]); entry.episode = Number(code[2]); }
    // Physical and shared keys can coexist until migration finishes.
    const previous = history.get(entry.id);
    const latest = previous && previous.updated >= entry.updated ? previous : entry;
    if (previous?.completed || entry.completed) latest.completed = true;
    history.set(entry.id, latest);
  }
  state.history = [...history.values()];
  if (audioPreferences) state.audioPreferences = audioPreferences;
  return state;
}

export async function restorePortable(state, keyFor) {
  // Resolve each reference once. A large import must not queue every digest at once.
  const resolved = new Map();
  for (const list of [...state.favoriteLists, ...state.dockSections])
    for (const id of list.itemIDs) resolved.set(id, null);
  for (const entry of state.history) {
    resolved.set(entry.id, null);
    if (entry.seriesID) resolved.set(entry.seriesID, null);
  }
  const ids = [...resolved.keys()];
  for (let at = 0; at < ids.length; at += 128) {
    await Promise.all(ids.slice(at, at + 128).map(async id => { resolved.set(id, await keyFor(id)); }));
  }
  const keys = ids => [...new Set(ids.map(id => resolved.get(id)))];
  const collections = Object.create(null), sections = [], viewed = Object.create(null), progress = Object.create(null);
  for (const f of state.favoriteLists) {
    const name = f.isDefault ? "Favoris" : f.name;
    const list = collections[name] ||= new Set();
    for (const id of f.itemIDs) list.add(resolved.get(id));
  }
  for (const name of Object.keys(collections)) collections[name] = [...collections[name]];
  for (const folder of state.dockSections) sections.push({ id:folder.id, name:folder.name, folder:folder.id !== "shortcuts" && folder.symbol !== "star", keys:keys(folder.itemIDs),
    ...(folder.symbol && folder.symbol !== "star" ? {symbol:folder.symbol} : {}), ...(folder.parentID ? {parentID:folder.parentID} : {}) });
  if (!sections.some(s => s.id === "shortcuts")) sections.unshift({id:"shortcuts", name:"Raccourcis", folder:false, keys:[]});
  for (const h of state.history) {
    const key = resolved.get(h.id), time = Date.parse(h.updated), previous = viewed[key];
    // Multiple physical variants may resolve to the same work on this device.
    if (previous && previous.time >= time) {
      if (h.completed) previous.completed = true;
      continue;
    }
    delete progress[key];
    const resumable = h.seconds >= 30 && (!h.duration || (h.seconds / h.duration < 0.95 && h.duration - h.seconds >= 30));
    viewed[key] = { completed:h.completed || !!previous?.completed, resumable,
      ...(h.resumeAt != null ? {kept:{time:h.resumeAt, fraction:h.duration ? h.resumeAt/h.duration : undefined}} : {}), duration:h.duration, fraction:h.duration ? h.seconds/h.duration : 0, time,
      ...(h.seriesID ? {seriesKey:resolved.get(h.seriesID)} : {}), ...(h.season != null && h.episode != null ? {code:"S"+h.season+" · E"+h.episode} : {}) };
    if (h.seconds > 0 && (!h.completed || resumable)) progress[key] = h.seconds;
  }
  return { collections, sections, viewed, progress, tracks:state.audioPreferences };
}
