// Work identities for presentation only. The raw catalogue and playable IDs stay intact.
// No network request, stream URL, account or credential participates in an identity.
//
// The whole list passes here at every launch, and a television box counted nothing for ten
// seconds over 165 000 titles (« sur android au lancement? pendant 10s on a ça, ensuite ça va »,
// David, 18/12). What follows gives the same identities, to the character, as the plain reading
// kept in Tests/Web/catalog-identity-equivalence.test.mjs; it only spares the work a title does
// not need.
const foreign = /[^\x00-\x7f]/, accents = /\p{M}/gu, blanks = /\s+/g, gap = /\s+/, letters = /[\p{L}\p{N}]+/gu;
// Nothing in ASCII decomposes nor is a mark: only the other texts pay for the normalisation.
const fold = value => { const text = String(value ?? ""); return (foreign.test(text) ? text.normalize("NFD").replace(accents, "") : text).toLowerCase().trim().replace(blanks, " "); };
// A word between two blanks holds none: plain, its lower case is all of its folding.
const foldWord = word => foreign.test(word) ? fold(word) : word.toLowerCase();
const words = value => fold(value).match(letters) ?? [];
const marks = new Set("4k uhd fhd hd sd hdr hdr10 dv 2160p 1080p 720p 480p hevc h264 h265 x264 x265 avc bluray bdrip webrip webdl vf vff vfq vo vost vostfr multi french english truefrench aac ac3 dts atmos".split(" "));
const languages = new Set("fr en es it de pt nl pl tr ar uk ru ja ko zh vf vff vfq vo vost vostfr multi".split(" "));
const editions = ["extended", "remastered", "imax", "uncut", "director", "longue", "theatrical"], edition = /extended|remastered|imax|uncut|director|longue|theatrical/;
const yearStart = /^(18|19|20|21)\d{2}(?:$|-)/, number = /^[1-9]\d{0,8}$/, episode = /^episode-/, bracket = /[[(]/;
const languagePrefix = /^(?:\[|\|)?([a-z]{2,6})(?:\]|\||\s*[-:–—])\s*/i, bracketed = /\(([^()]*)\)|\[([^\[\]]*)\]/g;
const signs = /^[|_–—-]+|[|_–—-]+$/g, onlySigns = /^[|_–—-]*$/, fourDigits = /^\d{4}$/;
const sign = code => code === 45 || code === 95 || code === 124 || code === 8211 || code === 8212;
const yearOf = value => { if (value == null) return null; const text = String(value); return yearStart.test(text) ? Number(text.slice(0, 4)) : null; };
const quote = JSON.stringify;

// What identity() found beside the text it returns: how the key of the work opens, its year,
// its director. One title is read at a time, and 165 000 small objects are not made for them.
let opening = "", year = null, director = null;
function unbracket(original, a, b) {
  const part = (a ?? b).trim(), knownYear = yearOf(part);
  if (knownYear != null && part.length === 4) { year ??= knownYear; return " "; }
  // « (2021 VF) »: a year among the labels of the file.
  const inside = words(part), years = inside.filter(word => fourDigits.test(word) && word >= "1880" && word <= "2100");
  if (years.length > 1 || !inside.every(word => marks.has(word) || languages.has(word) || years.includes(word))) return original;
  if (years.length) year ??= Number(years[0]);
  return " ";
}
function technical(parts, place, neighbour, title) {
  const part = parts[place], bare = sign(part.charCodeAt(0)) || sign(part.charCodeAt(part.length - 1)) ? part.replace(signs, "") : part;
  // The sign that parted a label from the name goes with it.
  if (!bare) return true;
  if (!marks.has(bare)) return false;
  // « Johnny English » is a name; « Dune ENGLISH » and « Dune | English » say the language of a file.
  if (bare !== "english" && bare !== "french") return true;
  if (part !== bare || onlySigns.test(parts[neighbour])) return true;
  const written = title.trim().split(gap)[place];
  return title !== title.toUpperCase() && written === written.toUpperCase();
}
// The key of a work is JSON.stringify([base, year, director]), and its base is itself
// JSON.stringify([scope, "tmdb", number, edition]) (or "name", or "guide"), the scope being
// JSON.stringify([source, kind]): the same hundred characters open the key of every film of a
// list. They are written once for a source, and each title only adds what is its own.
const open = text => '["' + quote(text).slice(1, -1);
const openings = (source, kind) => { const scope = "[" + quote(quote([source, kind])); return { guide: open(scope + ',"guide",'), tmdb: open(scope + ',"tmdb","'), name: open(scope + ',"name",') }; };
let lastSource, lastLive = null, lastFilm = null;
function openingsOf(source, live) {
  if (typeof source !== "string") return openings(source, live ? "live" : "movie");
  if (source !== lastSource) { lastSource = source; lastLive = lastFilm = null; }
  return live ? lastLive ??= openings(source, "live") : lastFilm ??= openings(source, "movie");
}

/**
 * What a title adds to the opening of its key, or null when it has no identity. opening + this
 * text, unescaped, is the base two versions of one work share.
 */
function identity(item, sourceID) {
  if (!item) return null;
  const kind = item.kind, live = kind === "live";
  if ((!live && kind !== "movie") || item.isSeriesCollection || item.season != null || item.episode != null || episode.test(item.id)) return null;
  let guide = "", tmdb = "", validTMDB = false;
  year = director = null;
  if (live) {
    // A channel without a guide has no identity, whatever its name: nothing of it is read.
    guide = typeof item.guide === "string" ? item.guide.trim() : typeof item.epgChannelID === "string" ? item.epgChannelID.trim() : "";
    if (!guide) return null;
  } else {
    const given = item.tmdb ?? item.tmdbID;
    if (given != null) { tmdb = String(given).trim(); validTMDB = number.test(tmdb); }
    year = yearOf(item.year);
  }
  let title = String(item.title ?? item.name ?? "").trim();
  if (!live && !validTMDB && year == null && !bracket.test(title)) return null;
  const prefix = languagePrefix.exec(title);
  if (prefix && languages.has(prefix[1].toLowerCase())) title = title.slice(prefix[0].length);
  if (bracket.test(title)) title = title.replace(bracketed, unbracket);
  // Nor has a film without a number or a year, whatever is left of its name.
  if (!live && !validTMDB && year == null) return null;
  const plain = !foreign.test(title), parts = plain ? title.toLowerCase().trim().split(gap) : title.trim().split(gap).map(foldWord);
  let low = 0, high = parts.length;
  while (high - low > 1 && technical(parts, high - 1, high - 2, title)) high--;
  while (high - low > 1 && technical(parts, low, low + 1, title)) low++;
  const name = (high - low === parts.length ? parts : parts.slice(low, high)).join(" ").trim();
  if (!name) return null;
  const from = openingsOf(item.sourceID ?? sourceID ?? "current", live);
  if (live) { year = null; opening = from.guide; return quote(guide) + "," + quote(name) + "," + quote(fold(item.group)) + "]"; }
  // A plain name is already folded. An edition is a whole word of the name: a name which holds
  // none of them, even inside a word, has no edition.
  const folded = plain ? name : fold(name);
  let cut = "";
  if (edition.test(folded)) {
    const list = folded.match(letters) ?? [], tokens = new Set(list);
    // « La Longue Marche » is no edition: only « version longue » is.
    const long = list.some((word, place) => word === "longue" && list[place - 1] === "version");
    cut = editions.filter(word => word === "longue" ? long : tokens.has(word)).join(",");
  }
  if (item.director != null) director = fold(item.director) || null;
  if (validTMDB) { opening = from.tmdb; return tmdb + '","' + cut + '"]'; }
  opening = from.name;
  return quote(name) + ',"' + cut + '"]';
}

/** Index only groups/aliases. All arrays still refer to the raw catalogue's items. */
function* prepareVersions(items, { sourceID = "current", previous } = {}) {
  let work = 0;
  // A bucket holds the titles of one base, three places for each: the item, its year, its
  // director. The buckets stay in the order their first title came.
  const byID = new Map(), tables = new Map(), buckets = [];
  for (const item of items) {
    if (++work % 512 === 0) yield;
    if (!item || typeof item.id !== "string" || !item.id || byID.has(item.id)) continue;
    byID.set(item.id, item);
    const own = identity(item, sourceID);
    if (own === null) continue;
    let table = tables.get(opening);
    if (!table) tables.set(opening, table = new Map());
    const bucket = table.get(own);
    if (!bucket) { const made = { opening, own, rows: [item, year, director], year, years: false, director, directors: false }; table.set(own, made); buckets.push(made); continue; }
    bucket.rows.push(item, year, director);
    if (year != null) { if (bucket.year == null) bucket.year = year; else if (bucket.year !== year) bucket.years = true; }
    if (director) { if (!bucket.director) bucket.director = director; else if (bucket.director !== director) bucket.directors = true; }
  }
  const groups = new Map(), aliases = new Map(), workByID = new Map();
  const follows = previous?.sourceID === sourceID, representativeByKey = follows ? new Map() : null;
  for (const bucket of buckets) {
    const rows = bucket.rows, start = bucket.opening + quote(bucket.own).slice(1) + ",", mixed = bucket.years || bucket.directors;
    // The versions of a work nearly always agree on its year and its director: one key for all.
    const key = mixed ? "" : start + quote(bucket.year ?? "?") + "," + quote(bucket.director ?? "?") + "]";
    if (rows.length === 3) {
      // A title alone in its work is its own representative, and no group.
      if (++work % 512 === 0) yield;
      if (++work % 512 === 0) yield;
      workByID.set(rows[0].id, key);
      if (follows) representativeByKey.set(key, rows[0].id);
      continue;
    }
    const partitions = new Map();
    for (let at = 0; at < rows.length; at += 3) {
      if (++work % 512 === 0) yield;
      const item = rows[at];
      const part = mixed ? start + quote(bucket.years ? rows[at + 1] ?? "id:" + item.id : bucket.year ?? "?") + "," + quote(bucket.directors ? rows[at + 2] ?? "id:" + item.id : bucket.director ?? "?") + "]" : key;
      const list = partitions.get(part);
      if (list) list.push(item); else partitions.set(part, [item]);
    }
    for (const [part, list] of partitions) {
      const representative = list.reduce((first, item) => item.id < first.id ? item : first);
      if (follows) representativeByKey.set(part, representative.id);
      if (list.length > 1) groups.set(representative.id, list);
      for (const item of list) {
        if (++work % 512 === 0) yield;
        workByID.set(item.id, part);
        if (item.id !== representative.id) aliases.set(item.id, representative.id);
      }
    }
  }
  if (follows) for (const [id, key] of previous.workByID) {
    if (byID.has(id)) continue;
    const current = representativeByKey.get(key);
    if (current) { aliases.set(id, current); workByID.set(id, key); }
  }
  const index = {
    sourceID, byID, groups, aliases, workByID,
    representativeID(id) { return aliases.get(id) ?? id; },
    representative(id) { return byID.get(aliases.get(id) ?? id); },
    variants(id) { return groups.get(aliases.get(id) ?? id) ?? (index.representative(id) ? [index.representative(id)] : []); },
    equivalentIDs(id) { return new Set([id, index.representativeID(id), ...index.variants(id).map(item => item.id)]); },
    key(id) { return workByID.get(id); },
  };
  return index;
}

export function buildCatalogVersions(items = [], options = {}) {
  const run = prepareVersions(items, options);
  for (;;) { const step = run.next(); if (step.done) return step.value; }
}

export async function buildCatalogVersionsAsync(items, options, pause, signal) {
  const run = prepareVersions(items, options);
  for (;;) {
    if (signal?.aborted) throw new DOMException("Aborted", "AbortError");
    const step = run.next();
    if (step.done) return step.value;
    await pause();
  }
}

/** Apply filters to real variants first, then collapse their works once. */
export function groupedItems(items, index) {
  if (!index || !index.groups.size) return items;
  const seen = new Set(), result = [];
  for (const item of items) {
    const id = index.representativeID(item.id);
    if (seen.has(id)) continue;
    seen.add(id);
    result.push(index.representative(id) ?? item);
  }
  return result;
}

export function normalizeVersionPreferences(value) {
  if (!value || typeof value !== "object" || Array.isArray(value) || value.version !== 1 ||
      !value.choices || typeof value.choices !== "object" || Array.isArray(value.choices)) return { version: 1, choices: {} };
  const entries = Object.entries(value.choices);
  if (entries.length > 10000 || entries.some(([key, id]) => !key || key.length > 2000 || typeof id !== "string" || !id || id.length > 500)) return { version: 1, choices: {} };
  return { version: 1, choices: Object.fromEntries(entries) };
}
export function setVersionPreference(preferences, item, id, index) {
  const next = normalizeVersionPreferences(preferences), key = index?.key(item?.id);
  if (!key || (id != null && !index.variants(item.id).some(option => option.id === id))) return next;
  if (id == null) delete next.choices[key];
  else if (Object.keys(next.choices).length < 10000 || Object.hasOwn(next.choices, key)) next.choices[key] = id;
  return next;
}
export function chooseVersion(item, index, preferences, preferredLanguages = []) {
  const options = index?.variants(item?.id) ?? [];
  if (!options.length) return item;
  const key = index.key(item.id), chosen = preferences?.version === 1 && Object.hasOwn(preferences.choices ?? {}, key) ? preferences.choices[key] : null;
  const explicit = options.find(option => option.id === chosen);
  if (explicit) return explicit;
  const wanted = new Set(preferredLanguages);
  const language = value => /^(?:\[|\|)?([a-z]{2})(?:\]|\||\s*[-:–—])/i.exec(String(value ?? ""))?.[1]?.toLowerCase();
  return options.find(option => wanted.has(language(option.title ?? option.name)) || wanted.has(language(option.group))) ?? index.representative(item.id) ?? options[0];
}

/** Remap IDs in an organisation snapshot without discarding unknown entries. */
export function reconcileVariantIDs(ids, index) { return [...new Set((ids ?? []).map(id => index?.representativeID(id) ?? id))]; }

/** Latest position wins; a completed work stays completed through a variant change. */
export function reconcileVariantHistory(history, index) {
  const result = Object.create(null), groups = new Map();
  for (const [id, entry] of Object.entries(history ?? {})) {
    const key = index?.representativeID(id) ?? id;
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key).push(entry);
  }
  for (const [id, entries] of groups) {
    const updated = entry => {
      const field=entry?.updated ?? entry?.at ?? 0;
      const stamp=typeof field==="string" && field.includes("T") ? Date.parse(field) : Number(field);
      return Number.isFinite(stamp) ? stamp : 0;
    };
    const latest = entries.reduce((a,b)=>updated(b)>updated(a) ? b : a);
    if (!latest || typeof latest !== "object") { result[id] = latest; continue; }
    const completed = entries.some(entry => entry?.completed === true || entry?.watched === true || entry?.previouslyCompleted === true || (Number(entry?.duration) > 0 && Number(entry?.seconds ?? entry?.position) / Number(entry.duration) >= .95));
    result[id] = { ...latest, ...(Object.hasOwn(latest, "id") ? { id } : {}), ...(completed ? { previouslyCompleted: true } : {}) };
  }
  return result;
}
