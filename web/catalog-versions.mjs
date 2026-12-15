// Work identities for presentation only. The raw catalogue and playable IDs stay intact.
// No network request, stream URL, account or credential participates in an identity.
const fold = value => String(value ?? "").normalize("NFD").replace(/\p{M}/gu, "").toLowerCase().trim().replace(/\s+/g, " ");
const words = value => fold(value).match(/[\p{L}\p{N}]+/gu) ?? [];
const marks = new Set("4k uhd fhd hd sd hdr hdr10 dv 2160p 1080p 720p 480p hevc h264 h265 x264 x265 avc bluray bdrip webrip webdl vf vff vfq vo vost vostfr multi french english truefrench aac ac3 dts atmos".split(" "));
const languages = new Set("fr en es it de pt nl pl tr ar uk ru ja ko zh vf vff vfq vo vost vostfr multi".split(" "));
const yearOf = value => /^(18|19|20|21)\d{2}(?:$|-)/.test(String(value ?? "")) ? Number(String(value).slice(0, 4)) : null;

function identity(item, sourceID) {
  if (!item || !["movie", "live"].includes(item.kind) || item.isSeriesCollection || item.season != null || item.episode != null || /^episode-/.test(item.id)) return null;
  const tmdb = String(item.tmdb ?? item.tmdbID ?? "").trim();
  const validTMDB = /^[1-9]\d{0,8}$/.test(tmdb);
  let year = yearOf(item.year), title = String(item.title ?? item.name ?? "").trim();
  if (item.kind !== "live" && !validTMDB && year == null && !/[[(]/.test(title)) return null;
  const prefix = /^(?:\[|\|)?([a-z]{2,6})(?:\]|\||\s*[-:–—])\s*/i.exec(title);
  if (prefix && languages.has(prefix[1].toLowerCase())) title = title.slice(prefix[0].length);
  title = title.replace(/\(([^()]*)\)|\[([^\[\]]*)\]/g, (original, a, b) => {
    const part = (a ?? b).trim(), knownYear = yearOf(part);
    if (knownYear != null && part.length === 4) { year ??= knownYear; return " "; }
    // « (2021 VF) »: a year among the labels of the file.
    const inside = words(part), years = inside.filter(word => /^\d{4}$/.test(word) && word >= "1880" && word <= "2100");
    if (years.length > 1 || !inside.every(word => marks.has(word) || languages.has(word) || years.includes(word))) return original;
    if (years.length) year ??= Number(years[0]);
    return " ";
  });
  const written = title.trim().split(/\s+/), parts = written.map(fold), lower = title !== title.toUpperCase();
  const separator = value => /^[|_–—-]*$/.test(value);
  const technical = (place, neighbour) => {
    const bare = parts[place].replace(/^[|_–—-]+|[|_–—-]+$/g, "");
    // The sign that parted a label from the name goes with it.
    if (!bare) return true;
    if (!marks.has(bare)) return false;
    // « Johnny English » is a name; « Dune ENGLISH » and « Dune | English » say the language of a file.
    if (bare !== "english" && bare !== "french") return true;
    return parts[place] !== bare || separator(parts[neighbour]) || (lower && written[place] === written[place].toUpperCase());
  };
  let low = 0, high = parts.length;
  while (high - low > 1 && technical(high - 1, high - 2)) high--;
  while (high - low > 1 && technical(low, low + 1)) low++;
  const name = parts.slice(low, high).join(" ").trim();
  if (!name) return null;
  const source = item.sourceID ?? sourceID ?? "current";
  const scope = JSON.stringify([source, item.kind]);
  if (item.kind === "live") {
    const guide = typeof item.guide === "string" ? item.guide.trim() : typeof item.epgChannelID === "string" ? item.epgChannelID.trim() : "";
    if (!guide) return null;
    return { base: JSON.stringify([scope, "guide", guide, name, fold(item.group)]), year: null, director: null };
  }
  const list = words(name), tokens = new Set(list);
  // « La Longue Marche » is no edition: only « version longue » is.
  const long = list.some((word, place) => word === "longue" && list[place - 1] === "version");
  const edition = ["extended", "remastered", "imax", "uncut", "director", "longue", "theatrical"].filter(word => word === "longue" ? long : tokens.has(word)).join(",");
  const director = fold(item.director) || null;
  if (validTMDB) return { base: JSON.stringify([scope, "tmdb", tmdb, edition]), year, director };
  if (year == null) return null;
  return { base: JSON.stringify([scope, "name", name, edition]), year, director };
}

/** Index only groups/aliases. All arrays still refer to the raw catalogue's items. */
function* prepareVersions(items, { sourceID = "current", previous } = {}) {
  let work = 0;
  const byID = new Map(), buckets = new Map();
  for (const item of items) {
    if (++work % 512 === 0) yield;
    if (!item || typeof item.id !== "string" || !item.id || byID.has(item.id)) continue;
    byID.set(item.id, item);
    const info = identity(item, sourceID);
    if (!info) continue;
    const bucket = buckets.get(info.base);
    if (!bucket) { buckets.set(info.base, { item, info }); continue; }
    // Most films have only one version. Allocate conflict tables on the second.
    if (!bucket.rows) {
      bucket.rows = [{ item: bucket.item, info: bucket.info }];
      bucket.years = new Set();
      bucket.directors = new Set();
      if (bucket.info.year != null) bucket.years.add(bucket.info.year);
      if (bucket.info.director) bucket.directors.add(bucket.info.director);
    }
    bucket.rows.push({ item, info });
    if (info.year != null) bucket.years.add(info.year);
    if (info.director) bucket.directors.add(info.director);
  }
  const groups = new Map(), aliases = new Map(), workByID = new Map();
  const representativeByKey = previous?.sourceID === sourceID ? new Map() : null;
  for (const [base, bucket] of buckets) {
    if (!bucket.rows) {
      if (++work % 512 === 0) yield;
      const key = JSON.stringify([base, bucket.info.year ?? "?", bucket.info.director ?? "?"]);
      workByID.set(bucket.item.id, key);
      representativeByKey?.set(key, bucket.item.id);
      continue;
    }
    const partitions = new Map();
    for (const { item, info } of bucket.rows) {
      if (++work % 512 === 0) yield;
      const year = bucket.years.size > 1 ? info.year ?? "id:" + item.id : bucket.years.values().next().value ?? "?";
      const director = bucket.directors.size > 1 ? info.director ?? "id:" + item.id : bucket.directors.values().next().value ?? "?";
      const key = JSON.stringify([base, year, director]);
      if (!partitions.has(key)) partitions.set(key, []);
      partitions.get(key).push(item);
    }
    for (const [key, rows] of partitions) {
      const representative = rows.reduce((first, item) => item.id < first.id ? item : first);
      representativeByKey?.set(key, representative.id);
      if (rows.length > 1) groups.set(representative.id, rows);
      for (const item of rows) {
        if (++work % 512 === 0) yield;
        workByID.set(item.id, key);
        if (item.id !== representative.id) aliases.set(item.id, representative.id);
      }
    }
  }
  if (representativeByKey) for (const [id, key] of previous.workByID) {
    if (++work % 512 === 0) yield;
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
  const representative = index?.representative(item?.id);
  if (!representative) return item;
  const options = index.groups.get(representative.id);
  if (!options) return representative;
  const key = index.key(item.id), chosen = preferences?.version === 1 && Object.hasOwn(preferences.choices ?? {}, key) ? preferences.choices[key] : null;
  if (chosen && index.key(chosen) === key && index.byID.has(chosen)) return index.byID.get(chosen);
  if (!preferredLanguages.length) return representative;
  const wanted = new Set(preferredLanguages);
  const language = value => /^(?:\[|\|)?([a-z]{2})(?:\]|\||\s*[-:–—])/i.exec(String(value ?? ""))?.[1]?.toLowerCase();
  return options.find(option => wanted.has(language(option.title ?? option.name)) || wanted.has(language(option.group))) ?? representative;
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
