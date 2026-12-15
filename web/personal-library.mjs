// Local, profile-scoped organisation. No stream addresses or credentials are exported.
// The portable schema is deliberately explicit: importing JSON never merges arbitrary objects.
export const PERSONAL_LIBRARY_VERSION = 1;
export const PERSONAL_LIBRARY_KEY = "dockiptv.personal-library.v1";
const PIN_KEY = PERSONAL_LIBRARY_KEY + ".parent-lock";
const LOCAL_KEY = PERSONAL_LIBRARY_KEY + ".local";
export const MAX_BACKUP_BYTES = 2 * 1024 * 1024;
const BAD_KEYS = new Set(["__proto__", "constructor", "prototype"]);
const HOME_SECTIONS = ["continue", "followed", "favorites", "recent", "live", "collections", "smart"];
const clone = value => JSON.parse(JSON.stringify(value));
const fail = message => { throw new Error(message); };
const own = (value, key) => Object.prototype.hasOwnProperty.call(value, key);
const uid = () => globalThis.crypto?.randomUUID?.() || "local-" + Date.now().toString(36) + "-" + Math.random().toString(36).slice(2);

function object(value, keys, label) {
  if (!value || typeof value !== "object" || Array.isArray(value) || ![Object.prototype, null].includes(Object.getPrototypeOf(value))) fail(label + " : objet attendu.");
  for (const key of Object.keys(value)) if (BAD_KEYS.has(key) || !keys.includes(key)) fail(label + " : champ non autorisé (" + key + ").");
  return value;
}
function list(value, limit, label) { if (!Array.isArray(value) || value.length > limit) fail(label + " : liste invalide ou trop grande."); return value; }
function text(value, limit, label, empty = false) {
  if (typeof value !== "string" || value.length > limit || (!empty && !value.trim()) || /[\u0000-\u0008\u000b\u000c\u000e-\u001f]/.test(value)) fail(label + " : texte invalide.");
  if (/\b(?:https?|rtsp|rtmp|ftp):\/\/|\b(?:password|passwd|access_token|api_key)\s*[=:]/i.test(value)) fail(label + " : adresse ou secret interdit.");
  return value;
}
function id(value, label = "Identifiant") {
  if (typeof value !== "string" || !/^[A-Za-z0-9._:-]{1,256}$/.test(value) || BAD_KEYS.has(value)) fail(label + " : identifiant opaque attendu.");
  return value;
}
function ids(value, label = "Contenus", limit = 100000) {
  const out = list(value, limit, label).map(v => id(v, label));
  if (new Set(out).size !== out.length) fail(label + " : identifiants en double.");
  return out;
}
function number(value, min, max, label, integer = false) {
  if (typeof value !== "number" || !Number.isFinite(value) || value < min || value > max || (integer && !Number.isInteger(value))) fail(label + " : nombre invalide.");
  return value;
}
function bool(value, label) { if (typeof value !== "boolean") fail(label + " : booléen attendu."); return value; }
function choice(value, options, label) { if (!options.includes(value)) fail(label + " : valeur invalide."); return value; }
function date(value, label) {
  text(value, 40, label);
  const day = value.slice(0, 10);
  if (!/^\d{4}-\d{2}-\d{2}T(?:[01]\d|2[0-3]):\d{2}(?::\d{2}(?:\.\d+)?)?(?:Z|[+-]\d{2}:\d{2})$/.test(value) ||
      !Number.isFinite(Date.parse(value)) || !new Date(day + "T00:00:00Z").toISOString().startsWith(day))
    fail(label + " : date invalide.");
  return value;
}
function optional(value, validator) { return value == null ? undefined : validator(value); }
function distinct(values, key, label) { if (new Set(values.map(v => v[key])).size !== values.length) fail(label + " : identifiants en double."); return values; }

/** Custom artwork is deliberately limited to an unauthenticated public HTTP(S) image.
    Query strings, userinfo, local addresses and provider playback routes never cross a backup. */
export function publicArtworkURL(value) {
  if (typeof value !== "string" || value.length > 2048) fail("Adresse d’affiche invalide.");
  let url; try { url = new URL(value); } catch { fail("Adresse d’affiche invalide."); }
  const host = url.hostname.toLowerCase();
  if (!["http:", "https:"].includes(url.protocol) || url.username || url.password || url.search || url.hash || url.port ||
      !host.includes(".") || host === "localhost" || /(?:\.local|\.localhost|\.internal|\.lan)$/.test(host) ||
      /^[\d.]+$/.test(host) || host.includes(":") || /\/(?:live|movie|series|player_api|xmltv|playlist|token|password)(?:[/.]|$)/i.test(url.pathname) ||
      !/\.(?:png|jpe?g|webp|avif|gif)$/i.test(url.pathname)) fail("Choisissez une image publique sans identifiant ni paramètre.");
  return url.href;
}

export function defaultPersonalPreferences() {
  return { hideSpoilers: false, homeSections: [...HOME_SECTIONS], availableMinutes: 0, textScale: 1, highContrast: false, reduceMotion: false };
}
export function emptyPortableState() { return { favoriteLists: [], dockSections: [], history: [], audioPreferences: { audioLanguage: "auto", subtitleLanguage: "auto", subtitleMode: "auto" } }; }
export function createPersonalProfile(name = "Principal", isChild = false, profileID = uid()) {
  return { id: id(profileID), name: text(name.trim(), 60, "Nom du profil"), isChild: !!isChild, allowedIDs: [], hiddenIDs: [], hiddenGroups: [],
    collections: [], followedSeries: [], overrides: [], smartShelves: [], preferences: defaultPersonalPreferences(), portableState: emptyPortableState() };
}

function validatePreferences(raw) {
  const p = object(raw, ["hideSpoilers", "homeSections", "availableMinutes", "textScale", "highContrast", "reduceMotion"], "Préférences");
  return { hideSpoilers: bool(p.hideSpoilers, "Anti-spoiler"), homeSections: ids(p.homeSections, "Rubriques", 7).map(x => choice(x, HOME_SECTIONS, "Rubrique")),
    availableMinutes: number(p.availableMinutes, 0, 1440, "Temps disponible", true), textScale: number(p.textScale, 1, 1.6, "Taille du texte"),
    highContrast: bool(p.highContrast, "Contraste"), reduceMotion: bool(p.reduceMotion, "Animations") };
}
function validatePortable(raw) {
  const p = object(raw, ["favoriteLists", "dockSections", "history", "audioPreferences"], "Organisation portable");
  const favoriteLists = distinct(list(p.favoriteLists, 500, "Favoris").map(v => {
    object(v, ["id", "name", "kind", "itemIDs", "isDefault"], "Liste de favoris");
    return { id: id(v.id), name: text(v.name, 60, "Nom"), kind: choice(v.kind, ["live", "movie", "series"], "Type"), itemIDs: ids(v.itemIDs), isDefault: bool(v.isDefault, "Liste par défaut") };
  }), "id", "Favoris");
  const dockSections = distinct(list(p.dockSections, 500, "Dossiers du Dock").map(v => {
    object(v, ["id", "name", "itemIDs", "parentID", "symbol"], "Dossier du Dock");
    return { id: id(v.id), name: text(v.name, 60, "Nom"), itemIDs: ids(v.itemIDs), ...(v.parentID != null ? { parentID: id(v.parentID) } : {}), ...(v.symbol != null ? { symbol: text(v.symbol, 80, "Icône") } : {}) };
  }), "id", "Dossiers du Dock");
  const docks = new Map(dockSections.map(v => [v.id, v]));
  for (const d of dockSections) { let parent = d.parentID; const seen = new Set([d.id]); while (parent) { if (seen.has(parent) || !docks.has(parent)) fail("Dossiers du Dock : parent absent ou cycle."); seen.add(parent); parent = docks.get(parent).parentID; } }
  const history = distinct(list(p.history, 10000, "Historique").map(v => {
    object(v, ["id", "seconds", "duration", "completed", "updated", "resumeAt", "seriesID", "season", "episode"], "Progression");
    const duration = number(v.duration, 0, 604800, "Durée"), seconds = number(v.seconds, 0, 604800, "Position");
    if (duration && seconds > duration) fail("Progression supérieure à la durée.");
    return { id: id(v.id), seconds, duration, completed: bool(v.completed, "Vu"), updated: date(v.updated, "Date"),
      ...(v.resumeAt != null ? { resumeAt: number(v.resumeAt, 0, duration || 604800, "Position conservée") } : {}),
      ...(v.seriesID != null ? { seriesID: id(v.seriesID) } : {}), ...(v.season != null ? { season: number(v.season, 0, 10000, "Saison", true) } : {}),
      ...(v.episode != null ? { episode: number(v.episode, 0, 100000, "Épisode", true) } : {}) };
  }), "id", "Historique");
  const a = object(p.audioPreferences, ["audioLanguage", "subtitleLanguage", "subtitleMode"], "Langues de lecture");
  const language = value => { if (typeof value !== "string" || !/^(?:auto|original|off|[a-z]{2,3}(?:-[A-Za-z0-9]{2,8}){0,2})$/.test(value)) fail("Langue de lecture invalide."); return value; };
  return { favoriteLists, dockSections, history, audioPreferences: { audioLanguage: language(a.audioLanguage), subtitleLanguage: language(a.subtitleLanguage), subtitleMode: choice(a.subtitleMode, ["auto", "off", "forced", "always"], "Sous-titres") } };
}
function validateRule(v) {
  object(v, ["id", "name", "kind", "query", "order", "sourceID", "languageCodes", "enabled"], "Dossier automatique");
  const q = object(v.query, ["text", "genre", "person", "minYear", "maxYear", "minMinutes", "maxMinutes", "watched"], "Règle");
  const query = { text: text(q.text ?? "", 256, "Recherche", true), genre: text(q.genre ?? "", 100, "Genre", true), person: text(q.person ?? "", 100, "Personne", true), watched: choice(q.watched ?? "any", ["any", "seen", "unseen", "progress"], "État de visionnage") };
  for (const key of ["minYear", "maxYear", "minMinutes", "maxMinutes"]) if (q[key] != null) query[key] = number(q[key], key.endsWith("Year") ? 1800 : 1, key.endsWith("Year") ? 2199 : 1440, key, true);
  if (query.minYear > query.maxYear || query.minMinutes > query.maxMinutes) fail("Les bornes d’une règle sont inversées.");
  const languageCodes = v.languageCodes == null ? undefined : ids(v.languageCodes,"Langues",60);
  if (languageCodes?.some(code => !/^(?:[a-zA-Z]{2,3}|unclassified)$/.test(code))) fail("Langue de recherche invalide.");
  return { id: id(v.id), name: text(v.name, 60, "Nom"), kind: choice(v.kind, ["live", "movie", "series"], "Type"), query, ...(languageCodes ? {languageCodes} : {}), ...(v.enabled != null ? {enabled:bool(v.enabled,"Dossier activé")} : {}), order: choice(v.order, ["provider", "name", "recent"], "Tri"), ...(v.sourceID != null ? { sourceID: id(v.sourceID) } : {}) };
}
export function validatePersonalProfile(raw) {
  const p = object(raw, ["id", "name", "isChild", "allowedIDs", "hiddenIDs", "hiddenGroups", "collections", "followedSeries", "overrides", "smartShelves", "preferences", "portableState"], "Profil");
  const groups = list(p.hiddenGroups, 5000, "Catégories masquées").map(v => { object(v, ["sourceID", "name"], "Catégorie"); return { sourceID: id(v.sourceID), name: text(v.name, 256, "Catégorie") }; });
  if (new Set(groups.map(v => v.sourceID + "\n" + v.name)).size !== groups.length) fail("Catégories masquées en double.");
  return { id: id(p.id), name: text(p.name, 60, "Profil"), isChild: bool(p.isChild, "Profil enfant"), allowedIDs: ids(p.allowedIDs), hiddenIDs: ids(p.hiddenIDs), hiddenGroups: groups,
    collections: distinct(list(p.collections, 500, "Collections").map(v => { object(v, ["id", "name", "itemIDs"], "Collection"); return { id: id(v.id), name: text(v.name, 60, "Collection"), itemIDs: ids(v.itemIDs, "Collection", 10000) }; }), "id", "Collections"),
    followedSeries: distinct(list(p.followedSeries, 2000, "Séries suivies").map(v => { object(v, ["id", "sourceID", "name", "episodeIDs", "newEpisodeIDs", "initialized", "observedAt"], "Série suivie");
      const episodes = ids(v.episodeIDs, "Épisodes", 10000), fresh = ids(v.newEpisodeIDs, "Nouveaux épisodes", 10000), episodeSet = new Set(episodes);
      if (fresh.some(x => !episodeSet.has(x))) fail("Nouveaux épisodes absents de la série.");
      return { id: id(v.id), sourceID: id(v.sourceID), name: text(v.name, 256, "Série"), episodeIDs: episodes, newEpisodeIDs: fresh, initialized: bool(v.initialized, "Série observée"), ...(v.observedAt != null ? { observedAt: date(v.observedAt, "Observation") } : {}) };
    }), "id", "Séries suivies"),
    overrides: distinct(list(p.overrides, 10000, "Corrections").map(v => { object(v, ["id", "title", "synopsis", "artworkURL", "tmdbID"], "Correction");
      const out = { id: id(v.id) }; if (v.title != null) out.title = text(v.title, 256, "Titre"); if (v.synopsis != null) out.synopsis = text(v.synopsis, 10000, "Résumé", true);
      if (v.artworkURL != null) out.artworkURL = publicArtworkURL(v.artworkURL); if (v.tmdbID != null) { if (!["string", "number"].includes(typeof v.tmdbID) || !/^[1-9]\d{0,9}$/.test(v.tmdbID)) fail("Identifiant TMDB invalide."); out.tmdbID = String(v.tmdbID); } return out;
    }), "id", "Corrections"), smartShelves: distinct(list(p.smartShelves, 100, "Dossiers automatiques").map(validateRule), "id", "Dossiers automatiques"),
    preferences: validatePreferences(p.preferences), portableState: validatePortable(p.portableState) };
}
export function validatePersonalDocument(raw) {
  const d = object(raw, ["schemaVersion", "activeProfileID", "profiles"], "Bibliothèque");
  if (d.schemaVersion !== PERSONAL_LIBRARY_VERSION) fail("Cette version de sauvegarde n’est pas prise en charge.");
  const profiles = distinct(list(d.profiles, 12, "Profils").map(validatePersonalProfile), "id", "Profils");
  if (!profiles.length || !profiles.some(p => !p.isChild)) fail("Au moins un profil adulte est nécessaire.");
  if (!profiles.some(p => p.id === d.activeProfileID)) fail("Profil actif absent.");
  return { schemaVersion: PERSONAL_LIBRARY_VERSION, activeProfileID: id(d.activeProfileID), profiles };
}
export function rewriteReferences(profile, reference, source, permission = reference) {
  return mapReferences(clone(profile), reference, source, permission);
}

function mapReferences(p, reference, source, permission = reference) {
  p.allowedIDs = p.allowedIDs.map(permission);
  p.hiddenIDs = p.hiddenIDs.map(reference);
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

export function previewPersonalBackup(input) {
  if (typeof input !== "string" || input.length > MAX_BACKUP_BYTES || new TextEncoder().encode(input).byteLength > MAX_BACKUP_BYTES) fail("La sauvegarde dépasse 2 Mio.");
  let data; try { data = JSON.parse(input); } catch { fail("Le fichier n’est pas un JSON valide."); }
  object(data, ["format", "schemaVersion", "exportedAt", "profiles"], "Sauvegarde");
  if (data.format !== "dockiptv-personal-library" || data.schemaVersion !== 1) fail("Format ou version de sauvegarde non pris en charge.");
  date(data.exportedAt, "Date d’export");
  const profiles = list(data.profiles, 12, "Profils");
  const validated = validatePersonalDocument({ schemaVersion: 1, activeProfileID: profiles[0]?.id, profiles });
  return { format: data.format, schemaVersion: 1, exportedAt: data.exportedAt, profiles: validated.profiles,
    summary: { profiles: profiles.length, children: profiles.filter(p => p.isChild).length,
      favorites: validated.profiles.reduce((n, p) => n + p.portableState.favoriteLists.reduce((s, l) => s + l.itemIDs.length, 0), 0),
      collections: profiles.reduce((n, p) => n + p.collections.length, 0), history: profiles.reduce((n, p) => n + p.portableState.history.length, 0),
      corrections: profiles.reduce((n, p) => n + p.overrides.length, 0) } };
}

function secureAPI() { if (!globalThis.crypto?.subtle || !globalThis.crypto?.getRandomValues) fail("Le verrou parental exige une connexion sécurisée (HTTPS ou application installée)."); return globalThis.crypto; }
const hex = bytes => Array.from(bytes, b => b.toString(16).padStart(2, "0")).join("");
function unhex(value) { if (typeof value !== "string" || !/^(?:[a-f0-9]{2})+$/.test(value)) fail("Verrou parental endommagé."); return Uint8Array.from(value.match(/../g), b => parseInt(b, 16)); }
async function pinHash(pin, salt, iterations) {
  if (typeof pin !== "string" || !/^\d{4,12}$/.test(pin)) fail("Le code parental doit contenir 4 à 12 chiffres.");
  const crypto = secureAPI(), key = await crypto.subtle.importKey("raw", new TextEncoder().encode(pin), "PBKDF2", false, ["deriveBits"]);
  return hex(new Uint8Array(await crypto.subtle.deriveBits({ name: "PBKDF2", salt: unhex(salt), iterations, hash: "SHA-256" }, key, 256)));
}
function sameHash(a, b) { if (a.length !== b.length) return false; let diff = 0; for (let i = 0; i < a.length; i++) diff |= a.charCodeAt(i) ^ b.charCodeAt(i); return diff === 0; }

export function createPersonalLibrary({ storage = globalThis.localStorage, legacyState, onChange, now = () => Date.now() } = {}) {
  if (!storage?.getItem || !storage?.setItem) fail("Le stockage local est indisponible.");
  const read = (key, raw = storage.getItem(key)) => {
    if (raw == null) return undefined;
    try {
      const value = JSON.parse(raw);
      if (value && typeof value === "object" && !Array.isArray(value)) return value;
    } catch {}
    fail("Les données locales sont illisibles. Elles ont été conservées.");
  };
  let documentBytes = storage.getItem(PERSONAL_LIBRARY_KEY) ?? null;
  const initial = read(PERSONAL_LIBRARY_KEY, documentBytes);
  let document = initial ? validatePersonalDocument(initial) : { schemaVersion: 1, activeProfileID: "principal", profiles: [createPersonalProfile("Principal", false, "principal")] };
  function readLocal(bytes) {
    return read(LOCAL_KEY, bytes) || { legacy: {}, snapshots: {}, changes: {} };
  }
  let credential = read(PIN_KEY), unlockedUntil = 0, undoEntry, switching = false;
  let permissionCache, overrideCache, checkingPIN=false, lockGeneration=0;
  if (!initial) {
    checkDocument();
    documentBytes = JSON.stringify(document);
    storage.setItem(PERSONAL_LIBRARY_KEY, documentBytes);
    // What an earlier version kept stays where it is; this second copy of it is for more safety. A
    // device without the room for it starts all the same.
    const local = readLocal();
    const copied = legacyState ? { ...local, legacy: { ...local.legacy, principal: clone(legacyState) } } : local;
    try { storage.setItem(LOCAL_KEY, JSON.stringify(copied)); } catch {}
  }
  function freshCredential() {
    const next=read(PIN_KEY);
    if(next?.hash!==credential?.hash) unlockedUntil=0;
    credential=next; return credential;
  }
  const active = () => document.profiles.find(p => p.id === document.activeProfileID);
  const isUnlocked = () => !credential || unlockedUntil > now();
  function requireManagement() {
    if (switching) fail("Un changement de profil est en cours.");
    freshCredential();
    if (active().isChild || !isUnlocked()) fail("Déverrouillez le profil adulte pour modifier cette organisation.");
  }
  function emit() { permissionCache = undefined; overrideCache = undefined; onChange?.(clone(document)); }
  function checkDocument() {
    if ((storage.getItem(PERSONAL_LIBRARY_KEY) ?? null) !== documentBytes) fail("Le profil a changé dans une autre fenêtre. Rouvrez l’application.");
  }
  function checkLock(hash) {
    const current = freshCredential();
    if (current?.hash !== hash || current?.blockedUntil > now()) fail("Le verrou parental a changé. Réessayez plus tard.");
  }
  function commit(candidate, undo = false) {
    const clean = validatePersonalDocument(candidate);
    checkDocument();
    const bytes=JSON.stringify(clean); storage.setItem(PERSONAL_LIBRARY_KEY,bytes); documentBytes=bytes;
    undoEntry = undo ? { profileID: document.activeProfileID, profile: clone(active()) } : undefined;
    document = clean; emit(); return clone(active());
  }
  function mutate(change, { undo = false, privileged = true } = {}) {
    if (switching) fail("Un changement de profil est en cours.");
    if (privileged) requireManagement();
    const next = clone(document), p = next.profiles.find(v => v.id === next.activeProfileID); change(p, next); return commit(next, undo);
  }
  function persistLocal(next) {
    checkDocument();
    const bytes = JSON.stringify(next);
    storage.setItem(LOCAL_KEY, bytes);
    return bytes;
  }
  function permissions() {
    if (!permissionCache) { const p = active(); permissionCache = { child: p.isChild, allowed: new Set(p.allowedIDs), hidden: new Set(p.hiddenIDs), groups: new Set(p.hiddenGroups.map(g => g.sourceID + "\n" + g.name)) }; }
    return permissionCache;
  }
  const api = {
    get document() { return clone(document); }, get activeProfile() { return clone(active()); }, get activeProfileID() { return document.activeProfileID; },
    get hasParentalPIN() { return !!freshCredential(); },
    get managementUnlocked() { freshCredential(); return !active().isChild && isUnlocked(); },
    get canUndo() { return undoEntry?.profileID === document.activeProfileID && api.managementUnlocked; },
    lock() { lockGeneration++; unlockedUntil = 0; emit(); },
    async setParentalPIN(pin, currentPIN, current = () => true) {
      checkDocument();
      if (switching) fail("Un changement de profil est en cours.");
      if (active().isChild) fail("Revenez à un profil adulte.");
      const checked = freshCredential()?.hash, generation = lockGeneration;
      if (credential && !(await api.unlock(currentPIN, current))) fail("Code parental incorrect.");
      const salt = hex(secureAPI().getRandomValues(new Uint8Array(16))), iterations = 210000;
      const value = { salt, iterations, hash: await pinHash(pin, salt, iterations), failures: 0, blockedUntil: 0 };
      checkDocument();
      if (!current()) return;
      if (switching || generation !== lockGeneration) fail("Un changement de profil est en cours.");
      checkLock(checked);
      storage.setItem(PIN_KEY, JSON.stringify(value)); credential = value; unlockedUntil = now() + 5 * 60000; emit();
    },
    async unlock(pin, current = () => true) {
      if(checkingPIN) fail("Un essai est en cours.");
      checkingPIN=true;
      try {
      freshCredential();
      if (!credential) return !active().isChild;
      if (credential.blockedUntil > now()) fail("Trop d’essais. Réessayez dans " + Math.ceil((credential.blockedUntil - now()) / 1000) + " secondes.");
      if (credential.iterations !== 210000 || !/^[a-f0-9]{32}$/.test(credential.salt) || !/^[a-f0-9]{64}$/.test(credential.hash)) fail("Verrou parental endommagé.");
      const checked = credential.hash, generation = lockGeneration;
      let hash = ""; if (typeof pin === "string" && /^\d{4,12}$/.test(pin)) hash = await pinHash(pin, credential.salt, credential.iterations);
      checkLock(checked);
      const okay = sameHash(hash, credential.hash), failures = okay ? 0 : (credential.failures || 0) + 1;
      // Abandoned attempts still count towards the retry delay.
      if (okay && (generation !== lockGeneration || !current())) return false;
      if (okay) checkDocument();
      const next = { ...credential, failures, blockedUntil: failures >= 5 ? now() + Math.min(900000, 30000 * 2 ** Math.min(failures - 5, 5)) : 0 };
      storage.setItem(PIN_KEY, JSON.stringify(next)); credential = next; if (okay) unlockedUntil = now() + 5 * 60000; return okay;
      } finally {checkingPIN=false;}
    },
    addProfile(name, isChild = false) { requireManagement(); if (isChild && !credential) fail("Créez d’abord un code parental."); const p = createPersonalProfile(name, isChild); mutate((_, d) => d.profiles.push(p)); return p.id; },
    renameProfile(profileID, name) { return mutate((_, d) => { const p = d.profiles.find(p => p.id === profileID); if (!p) fail("Profil introuvable."); p.name = name.trim(); }); },
    deleteProfile(profileID) { return mutate((_, d) => { if (d.activeProfileID === profileID) fail("Changez de profil avant de le supprimer."); if (!d.profiles.some(p => p.id === profileID)) fail("Profil introuvable."); d.profiles = d.profiles.filter(p => p.id !== profileID); }); },
    async switchProfile(profileID, { pin, capture, apply } = {}) {
      if (switching) fail("Un changement de profil est en cours.");
      const target = document.profiles.find(p => p.id === profileID); if (!target) fail("Profil introuvable."); if (profileID === document.activeProfileID) return;
      checkDocument();
      const checked = freshCredential()?.hash;
      switching=true;
      try {
        if (active().isChild && !(await api.unlock(pin))) fail("Code parental incorrect.");
        if (target.isChild && !credential) fail("Le verrou parental doit être configuré avant d’ouvrir ce profil.");
      } catch(error) {switching=false;throw error;}
      const previous = document, previousProfile = active();
      let rootChanged = false, writtenLocal, restoreSnapshot, oldBytes;
      try {
        oldBytes = storage.getItem(LOCAL_KEY);
        const local = readLocal(oldBytes);
        const captured = capture ? await capture() : undefined;
        restoreSnapshot = clone(captured === undefined ? local.legacy[previousProfile.id] || {} : captured);
        const next = { ...document, activeProfileID: profileID };
        if (apply) { rootChanged = true; await apply(clone(local.legacy[profileID] || {}), clone(target)); }
        checkDocument();
        if (previousProfile.isChild) checkLock(checked);
        if (captured !== undefined) {
          if (storage.getItem(LOCAL_KEY) !== oldBytes) fail("Le profil a changé dans une autre fenêtre. Rouvrez l’application.");
          local.legacy[previousProfile.id] = restoreSnapshot;
          writtenLocal = persistLocal(local);
        }
        commit(next);
        lockGeneration++;
        unlockedUntil = 0;
      } catch (error) {
        document = previous; permissionCache = undefined;
        try {
          if (writtenLocal && storage.getItem(LOCAL_KEY) === writtenLocal) {
            if (oldBytes == null) storage.removeItem(LOCAL_KEY);
            else storage.setItem(LOCAL_KEY, oldBytes);
          }
        } catch {}
        if (rootChanged && apply) { try { await apply(restoreSnapshot, clone(previousProfile)); } catch { fail("Le changement a échoué. Fermez puis rouvrez l’application avant de continuer."); } }
        throw error;
      } finally { switching = false; }
    },
    saveLegacyState(value) { const next = readLocal(); next.legacy[document.activeProfileID] = clone(value); persistLocal(next); },
    legacyState() { return readLocal().legacy[document.activeProfileID] || {}; },
    setPortableState(value) {
      if (switching) fail("Un changement de profil est en cours.");
      const clean = validatePortable(value);
      if (JSON.stringify(clean) === JSON.stringify(active().portableState)) {
        checkDocument();
        return clone(active());
      }
      return mutate(p => { p.portableState = clean; }, { privileged: false });
    },
    setPreferences(value) { return mutate(p => { p.preferences = { ...p.preferences, ...value }; }); },
    childGrants(sourceID) {
      const ids = new Set(), prefix = sourceID + ":";
      for (const profile of document.profiles) if (profile.isChild) {
        for (const ref of profile.allowedIDs) if (ref.startsWith(prefix)) ids.add(ref.slice(prefix.length));
      }
      return ids;
    },
    setAllowedIDs(profileID, values) {
      return mutate((_, d) => {
        const p = d.profiles.find(p => p.id === profileID);
        if (!p?.isChild) fail("Profil enfant introuvable.");
        const allowed = new Set(values);
        for (const id of allowed) allowed.delete("unresolved:" + id);
        p.allowedIDs = [...allowed];
      });
    },
    canPlay(itemID, { group = "", sourceID = "", seriesID } = {}) { const p = permissions(); return !p.hidden.has(itemID) && !(seriesID && p.hidden.has(seriesID)) && !p.groups.has(sourceID + "\n" + group) && (!p.child || p.allowed.has(itemID) || (!!seriesID && p.allowed.has(seriesID))); },
    allows(itemID, context) { return api.canPlay(itemID, context); },
    corrected(item, itemID = item?.id) { overrideCache ||= new Map(active().overrides.map(o => [o.id, o])); const o = overrideCache.get(itemID); return !o ? item : { ...item, ...(o.title ? { title: o.title, name: o.title } : {}), ...(o.synopsis != null ? { plot: o.synopsis, synopsis: o.synopsis } : {}), ...(o.artworkURL ? { art: o.artworkURL, logo: o.artworkURL, cover: o.artworkURL } : {}), ...(o.tmdbID ? { tmdb: o.tmdbID, tmdbID: o.tmdbID } : {}) }; },
    setOverride(itemID, patch) { return mutate(p => { p.overrides = p.overrides.filter(o => o.id !== itemID); if (patch && Object.keys(patch).length) p.overrides.push({ ...patch, id: itemID }); }, { undo: true }); },
    hideItems(values, hidden = true) { return mutate(p => { const set = new Set(p.hiddenIDs); for (const value of ids([...new Set(values)])) hidden ? set.add(value) : set.delete(value); p.hiddenIDs = [...set]; }, { undo: true }); },
    hideGroup(sourceID, name, hidden = true) { return mutate(p => { p.hiddenGroups = p.hiddenGroups.filter(g => g.sourceID !== sourceID || g.name !== name); if (hidden) p.hiddenGroups.push({ sourceID, name }); }, { undo: true }); },
    createCollection(name, itemIDs = []) { const collectionID = uid(); mutate(p => p.collections.push({ id: collectionID, name: name.trim(), itemIDs: [...new Set(itemIDs)] }), { undo: true }); return collectionID; },
    updateCollection(collectionID, { name, itemIDs }) { return mutate(p => { const c = p.collections.find(c => c.id === collectionID); if (!c) fail("Collection introuvable."); if (name != null) c.name = name.trim(); if (itemIDs) c.itemIDs = [...new Set(itemIDs)]; }, { undo: true }); },
    deleteCollection(collectionID) { return mutate(p => { p.collections = p.collections.filter(c => c.id !== collectionID); }, { undo: true }); },
    setSmartShelves(rules) { return mutate(p => { p.smartShelves = rules; }, { undo: true }); },
    followSeries(itemID, sourceID, name, episodeIDs) { return mutate(p => { if (p.followedSeries.some(s => s.id === itemID)) return; p.followedSeries.push({ id: itemID, sourceID, name, episodeIDs: episodeIDs ? [...new Set(episodeIDs)] : [], newEpisodeIDs: [], initialized: Array.isArray(episodeIDs), ...(episodeIDs ? { observedAt: new Date(now()).toISOString() } : {}) }); }); },
    unfollowSeries(itemID) { return mutate(p => { p.followedSeries = p.followedSeries.filter(s => s.id !== itemID); }, { undo: true }); },
    observeEpisodes(itemID, episodeIDs, { successful = true } = {}) {
      if (!successful) return [];
      const series = active().followedSeries.find(s => s.id === itemID);
      if (!series) return [];
      const available = new Set(episodeIDs);
      // A timestamp-only change would reload every other window, triggering another observation.
      if (series.initialized && available.size === series.episodeIDs.length &&
          series.episodeIDs.every(id => available.has(id))) return [];
      const values = ids([...available], "Épisodes", 10000), previous = new Set(series.episodeIDs);
      const added = series.initialized ? values.filter(id => !previous.has(id)) : [];
      mutate(p => {
        const s = p.followedSeries.find(s => s.id === itemID);
        s.newEpisodeIDs = [...s.newEpisodeIDs.filter(id => available.has(id)), ...added];
        s.episodeIDs = values;
        s.initialized = true;
        s.observedAt = new Date(now()).toISOString();
      }, { privileged: false });
      return added;
    },
    acknowledgeEpisodes(itemID, episodeIDs) { return mutate(p => { const s = p.followedSeries.find(s => s.id === itemID); if (s) s.newEpisodeIDs = episodeIDs ? s.newEpisodeIDs.filter(v => !episodeIDs.includes(v)) : []; }, { privileged: false }); },
    observeCatalogue(sourceID, values, { successful = true } = {}) {
      if (!successful) return undefined; id(sourceID); const current = ids([...new Set(values)], "Catalogue", 500000), key = document.activeProfileID + ":" + sourceID;
      const local = readLocal();
      const before = local.snapshots[key], old = new Set(before || []), next = new Set(current);
      const result = { sourceID, initialized: !!before, addedIDs: before ? current.filter(v => !old.has(v)) : [], removedIDs: before ? before.filter(v => !next.has(v)) : [], observedAt: new Date(now()).toISOString() };
      local.snapshots[key] = current; local.changes[key] = result; persistLocal(local); return clone(result);
    },
    catalogueChanges(sourceID) { return clone(readLocal().changes[document.activeProfileID + ":" + sourceID] || { sourceID, initialized: false, addedIDs: [], removedIDs: [] }); },
    undo() { requireManagement(); if (!api.canUndo) return false; const previous = undoEntry, next = clone(document); const index = next.profiles.findIndex(p => p.id === previous.profileID); next.profiles[index] = previous.profile; commit(next); undoEntry = undefined; return true; },
    exportBackup() { requireManagement();
      // A picture chosen by hand may carry an account in its path: the public ones of TMDB alone
      // leave the device, as on Apple.
      const publicPicture = /^https:\/\/image\.tmdb\.org\/t\/p\/(?:original|w\d+)\/[\w-]+\.(?:jpg|jpeg|png|webp)$/;
      // As on Apple, keep the original alias for a later explicit pairing.
      const portable = value => value.replace(/^unresolved:(?=[a-f0-9]{8}-(?:[a-f0-9]{4}-){3}[a-f0-9]{12}(?::|$))/i, "");
      const hasPending = documentBytes.includes('"unresolved:');
      const profiles = document.profiles.map(profile => {
        const p = clone(profile);
        if (hasPending) {
          // A local edit may now own the same ID as an unpaired backup item.
          const used = new Set();
          const remember = id => { used.add(id); return id; };
          mapReferences(p, remember, remember);
          const distinctRef = id => {
            const ref = portable(id);
            return used.has(ref) ? id : ref;
          };
          mapReferences(p, distinctRef, distinctRef);
        }
        p.overrides = p.overrides.map(({ artworkURL, ...o }) => publicPicture.test(artworkURL || "") ? { ...o, artworkURL } : o)
          .filter(o => Object.keys(o).length > 1);
        return p;
      });
      const payload = { format: "dockiptv-personal-library", schemaVersion: 1, exportedAt: new Date(now()).toISOString(), profiles };
      const output = JSON.stringify(payload);
      previewPersonalBackup(output);
      return output;
    },
    previewBackup: previewPersonalBackup,
    importBackup(input) {
      requireManagement(); const preview = previewPersonalBackup(input); if (preview.summary.children && !credential) fail("Créez un code parental avant d’importer des profils enfant.");
      const next = clone(document), names = new Set(next.profiles.map(p => p.name));
      for (const profile of preview.profiles) { const imported = clone(profile); imported.id = uid(); let name = imported.name, index = 2; while (names.has(name)) name = imported.name.slice(0, 48) + " (" + index++ + ")"; imported.name = name; names.add(name); next.profiles.push(imported); }
      commit(next); return preview.summary;
    },
  };
  return api;
}
