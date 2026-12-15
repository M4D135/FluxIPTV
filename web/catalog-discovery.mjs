// Pure catalogue filters. A missing duration/year/credit is unknown, never a guess.
const fold = value => String(value ?? "").normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
const text = (value, limit) => typeof value === "string" && value.length <= limit ? value.trim() : "";
const kinds = new Set(["live", "movie", "series"]);
const watches = new Set(["any", "seen", "unseen", "progress"]);
const orders = new Set(["provider", "name", "recent"]);

export function durationMinutes(raw) {
  if (typeof raw !== "string" && typeof raw !== "number") return null;
  const value = String(raw).trim().toLowerCase();
  if (!value || value.length > 40) return null;
  let amount;
  if (/^\d+(?::\d+){1,2}$/.test(value)) {
    const parts = value.split(":").map(Number);
    if (parts.some(n => !Number.isSafeInteger(n) || n > 86400) || parts.at(-1) >= 60 || (parts.length === 3 && parts[1] >= 60)) return null;
    amount = parts.length === 3 ? parts[0] * 60 + parts[1] : parts[0];
  } else {
    const hours = /^(\d+)\s*h\s*(\d{1,2})?\s*(?:min(?:ute)?s?|mn)?$/.exec(value);
    const minutes = /^(\d+)\s*(?:min(?:ute)?s?|mn)?$/.exec(value);
    if (hours) {
      if (Number(hours[2] || 0) >= 60) return null;
      amount = Number(hours[1]) * 60 + Number(hours[2] || 0);
    } else if (minutes) amount = Number(minutes[1]);
  }
  return Number.isSafeInteger(amount) && amount >= 1 && amount <= 1440 ? amount : null;
}

export function normalizeCatalogQuery(raw = {}) {
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) return null;
  const result = { text: text(raw.text ?? "", 512), genre: text(raw.genre ?? "", 120),
    person: text(raw.person ?? "", 200), watched: raw.watched ?? "any" };
  for (const key of ["text", "genre", "person"]) if (raw[key] != null && (typeof raw[key] !== "string" || raw[key].length > { text: 512, genre: 120, person: 200 }[key])) return null;
  if (!watches.has(result.watched)) return null;
  for (const key of ["minYear", "maxYear", "minMinutes", "maxMinutes"]) {
    if (raw[key] == null || raw[key] === "") continue;
    if (typeof raw[key] !== "string" && typeof raw[key] !== "number") return null;
    const value = Number(raw[key]), year = key.endsWith("Year");
    if (!Number.isInteger(value) || value < (year ? 1800 : 1) || value > (year ? 2199 : 1440)) return null;
    result[key] = value;
  }
  if (result.minYear > result.maxYear || result.minMinutes > result.maxMinutes) return null;
  return result;
}

function viewedState(entry) {
  if (!entry || typeof entry !== "object") return { seen: false, progress: false };
  const seconds = Number(entry.seconds ?? entry.position ?? 0), duration = Number(entry.duration ?? 0);
  const ratio = duration > 0 ? seconds / duration : 0;
  return { seen: entry.completed === true || entry.watched === true || entry.previouslyCompleted === true || ratio >= .95,
    progress: seconds >= 30 && duration - seconds >= 30 && ratio < .95 };
}
function people(raw) {
  return Array.isArray(raw) ? raw.map(person => typeof person === "string" ? person : person?.name ?? "").join(" ") : String(raw ?? "");
}
// The grid calls matchesCatalogQuery once per title with the same criteria.
const preparedQueries = new WeakMap();
function preparedQuery(raw) {
  const saved = preparedQueries.get(raw);
  if (saved && saved.text === raw.text && saved.genre === raw.genre && saved.person === raw.person &&
      saved.watched === raw.watched && saved.minYear === raw.minYear && saved.maxYear === raw.maxYear &&
      saved.minMinutes === raw.minMinutes && saved.maxMinutes === raw.maxMinutes) return saved.query;
  const query = normalizeCatalogQuery(raw);
  if (!query) return null;
  query.text = fold(query.text);
  query.genre = fold(query.genre);
  query.person = fold(query.person);
  preparedQueries.set(raw, { text: raw.text, genre: raw.genre, person: raw.person, watched: raw.watched,
    minYear: raw.minYear, maxYear: raw.maxYear, minMinutes: raw.minMinutes, maxMinutes: raw.maxMinutes, query });
  return query;
}
function queryKeeps(item, query, entry, detail) {
  const facts = detail ? { ...item, ...detail } : item;
  const needle = query.text;
  if (needle && !fold(item.title ?? item.name).includes(needle) && !fold(item.group).includes(needle)) return false;
  if (query.genre && !fold(facts.genre).includes(query.genre)) return false;
  if (query.person && !fold(people(facts.cast) + " " + people(facts.director) + " " + (item.people || "")).includes(query.person)) return false;
  if (query.minYear != null || query.maxYear != null) {
    const year = /^(18|19|20|21)\d{2}(?:$|-)/.test(String(facts.year ?? "")) ? Number(String(facts.year).slice(0, 4)) : null;
    if (year == null || (query.minYear != null && year < query.minYear) || (query.maxYear != null && year > query.maxYear)) return false;
  }
  if (query.minMinutes != null || query.maxMinutes != null) {
    const minutes = durationMinutes(facts.duration) ?? durationMinutes(item.minutes);
    if (minutes == null || (query.minMinutes != null && minutes < query.minMinutes) || (query.maxMinutes != null && minutes > query.maxMinutes)) return false;
  }
  if (query.watched === "any") return true;
  const state = viewedState(entry);
  return (query.watched === "seen" && state.seen) ||
    (query.watched === "unseen" && !state.seen) || (query.watched === "progress" && state.progress);
}

export function matchesCatalogQuery(item, raw = {}, history, details) {
  const query = preparedQuery(raw);
  return !!query && !!item && queryKeeps(item, query, history, details);
}

/** Prepare once per title, not a locale collation on each comparison. */
export function naturalKey(value) {
  const tokens = fold(value).match(/\d+|\D+/g) || [];
  return tokens.map(token => {
    const first = token.charCodeAt(0);
    if (first < 48 || first > 57) return token.replace(/\u0000/g, "\u0000\u0001");
    const digits = token.replace(/^0+(?=\d)/, "");
    return "0" + digits.length.toString(16).padStart(8,"0") + digits;
  }).join("\u0000\u0000");
}
export function compareNaturalKeys(a, b) { return a < b ? -1 : a > b ? 1 : 0; }
export function naturalCompare(left, right) { return compareNaturalKeys(naturalKey(left), naturalKey(right)); }

// Older WebViews can shuffle equal rows outside the small-array sort.
const stableNativeSort = Array.from({ length: 32 }, (_, i) => i).sort(() => 0).every((n, i) => n === i);
export function sortCatalogPart(rows, compare) {
  if (stableNativeSort) return rows.sort(compare);
  const indices = rows.map((_, i) => i);
  indices.sort((a, b) => compare(rows[a], rows[b]) || a - b);
  return indices.map(i => rows[i]);
}

export function filterCatalog(items, raw = {}, { history = {}, details = {}, order = "provider", kind, sourceID, signal } = {}) {
  const query = preparedQuery(raw);
  if (!query || !orders.has(order)) return [];
  const value = (map, id) => map instanceof Map ? map.get(id) : map?.[id];
  const found = [];
  let index = 0;
  for (const item of items ?? []) {
    if ((index++ & 255) === 0 && signal?.aborted) throw signal.reason ?? new DOMException("Aborted", "AbortError");
    if ((!kind || item.kind === kind) && (!sourceID || !item.sourceID || item.sourceID === sourceID) &&
        queryKeeps(item, query, value(history, item.id), value(details, item.id))) found.push(item);
  }
  if (order === "name") {
    const prepared = found.map((item, index) => ({ item, index, key: naturalKey(item.title ?? item.name) }));
    prepared.sort((a, b) => compareNaturalKeys(a.key, b.key) || a.index - b.index);
    return prepared.map(row => row.item);
  }
  if (order === "recent") return sortCatalogPart(found, (a, b) => (Number.isFinite(b.added) ? b.added : 0) - (Number.isFinite(a.added) ? a.added : 0));
  return found;
}

export function normalizeSmartShelf(raw) {
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) return null;
  const id = text(raw.id, 100), name = text(raw.name, 80), kind = raw.kind,
    query = normalizeCatalogQuery(raw.query), order = raw.order ?? "provider";
  if (!id || !name || !kinds.has(kind) || !query || !orders.has(order) || /[\u0000-\u001f]/.test(id + name)) return null;
  if (raw.sourceID != null && (typeof raw.sourceID !== "string" || !raw.sourceID || raw.sourceID.length > 100 || /[\u0000-\u001f]/.test(raw.sourceID))) return null;
  return { id, name, kind, query, order, ...(raw.sourceID ? { sourceID: raw.sourceID } : {}) };
}
export function smartShelfItems(items, raw, options = {}) {
  const rule = normalizeSmartShelf(raw);
  if (!rule || (rule.sourceID && rule.sourceID !== options.sourceID)) return [];
  return filterCatalog(items, rule.query, { ...options, kind: rule.kind, order: rule.order });
}
