// The work identities of web/catalog-versions.mjs, against the plain reading they were first written
// as. The fast one spares a television box half of the time a list of 165 000 titles took at every
// launch (18/12): it may never group two titles the plain one kept apart, nor the other way round.
import assert from "node:assert/strict";
import test from "node:test";
import { buildCatalogVersions } from "../../web/catalog-versions.mjs";
import { projectCatalogue } from "../../web/profile-catalog.mjs";
import { createPersonalLibrary } from "../../web/personal-library.mjs";

const fold = value => String(value ?? "").normalize("NFD").replace(/\p{M}/gu, "").toLowerCase().trim().replace(/\s+/g, " ");
const words = value => fold(value).match(/[\p{L}\p{N}]+/gu) ?? [];
const marks = new Set("4k uhd fhd hd sd hdr hdr10 dv 2160p 1080p 720p 480p hevc h264 h265 x264 x265 avc bluray bdrip webrip webdl vf vff vfq vo vost vostfr multi french english truefrench aac ac3 dts atmos".split(" "));
const languages = new Set("fr en es it de pt nl pl tr ar uk ru ja ko zh vf vff vfq vo vost vostfr multi".split(" "));
const yearOf = value => /^(18|19|20|21)\d{2}(?:$|-)/.test(String(value ?? "")) ? Number(String(value).slice(0, 4)) : null;

function plainIdentity(item, sourceID) {
  if (!["movie", "live"].includes(item.kind) || item.isSeriesCollection || item.season != null || item.episode != null || /^episode-/.test(item.id)) return null;
  const tmdb = String(item.tmdb ?? item.tmdbID ?? "").trim(), validTMDB = /^[1-9]\d{0,8}$/.test(tmdb);
  let year = yearOf(item.year), title = String(item.title ?? item.name ?? "").trim();
  if (item.kind !== "live" && !validTMDB && year == null && !/[[(]/.test(title)) return null;
  const prefix = /^(?:\[|\|)?([a-z]{2,6})(?:\]|\||\s*[-:–—])\s*/i.exec(title);
  if (prefix && languages.has(prefix[1].toLowerCase())) title = title.slice(prefix[0].length);
  title = title.replace(/\(([^()]*)\)|\[([^\[\]]*)\]/g, (original, a, b) => {
    const part = (a ?? b).trim(), knownYear = yearOf(part);
    if (knownYear != null && part.length === 4) { year ??= knownYear; return " "; }
    const inside = words(part), years = inside.filter(word => /^\d{4}$/.test(word) && word >= "1880" && word <= "2100");
    if (years.length > 1 || !inside.every(word => marks.has(word) || languages.has(word) || years.includes(word))) return original;
    if (years.length) year ??= Number(years[0]);
    return " ";
  });
  const written = title.trim().split(/\s+/), parts = written.map(fold), lower = title !== title.toUpperCase();
  const technical = (place, neighbour) => {
    const bare = parts[place].replace(/^[|_–—-]+|[|_–—-]+$/g, "");
    if (!bare) return true;
    if (!marks.has(bare)) return false;
    if (bare !== "english" && bare !== "french") return true;
    return parts[place] !== bare || /^[|_–—-]*$/.test(parts[neighbour]) || (lower && written[place] === written[place].toUpperCase());
  };
  let low = 0, high = parts.length;
  while (high - low > 1 && technical(high - 1, high - 2)) high--;
  while (high - low > 1 && technical(low, low + 1)) low++;
  const name = parts.slice(low, high).join(" ").trim();
  if (!name) return null;
  const scope = JSON.stringify([item.sourceID ?? sourceID, item.kind]);
  if (item.kind === "live") {
    const guide = typeof item.guide === "string" ? item.guide.trim() : typeof item.epgChannelID === "string" ? item.epgChannelID.trim() : "";
    return guide ? { base: JSON.stringify([scope, "guide", guide, name, fold(item.group)]), year: null, director: null } : null;
  }
  const list = words(name), tokens = new Set(list), long = list.some((word, place) => word === "longue" && list[place - 1] === "version");
  const edition = ["extended", "remastered", "imax", "uncut", "director", "longue", "theatrical"].filter(word => word === "longue" ? long : tokens.has(word)).join(",");
  const director = fold(item.director) || null;
  if (validTMDB) return { base: JSON.stringify([scope, "tmdb", tmdb, edition]), year, director };
  return year == null ? null : { base: JSON.stringify([scope, "name", name, edition]), year, director };
}
/** The key of every title, as the plain reading gives it. */
function plainKeys(items, sourceID) {
  const buckets = new Map(), keys = new Map();
  for (const item of items) {
    const info = plainIdentity(item, sourceID);
    if (info) buckets.set(info.base, [...(buckets.get(info.base) || []), { item, info }]);
  }
  for (const [base, rows] of buckets) {
    const years = new Set(rows.map(row => row.info.year).filter(year => year != null)), directors = new Set(rows.map(row => row.info.director).filter(Boolean));
    for (const { item, info } of rows) keys.set(item.id, JSON.stringify([base,
      years.size > 1 ? info.year ?? "id:" + item.id : [...years][0] ?? "?",
      directors.size > 1 ? info.director ?? "id:" + item.id : [...directors][0] ?? "?"]));
  }
  return keys;
}

function corpus(seed, size) {
  let state = seed;
  const random = () => (state = Math.imul(state ^ state >>> 15, 2246822507) + 0x9e3779b9 | 0, (state >>> 0) / 4294967296);
  const pick = list => list[Math.floor(random() * list.length)];
  const names = ["Dune", "Johnny English", "La Longue Marche", "Amélie Poulain", "ÉTÉ 85", "E\u0301te\u0301 85", "L’Été", "1917", "2001", "Seven", "Straße", "İstanbul", "ΟΔΥΣΣΕΥΣ", "千と千尋", "🎬", "\u0301", "", "   ", "The French Dispatch", "FRENCH", "Extended Stay", "Director", "Ocean\u00a0Eleven", "A  B\tC", "\"Quote\" \\ back", "-", "X | Y", "HD", "Alien³"];
  const before = ["", "", "", "FR - ", "|EN| ", "[FR] ", "FR| ", "VOSTFR: ", "ABC - ", "4K ", "DE – "];
  const after = ["", "", "", " 4K", " VOSTFR", " MULTI HEVC", " | English", " ENGLISH", " english", " - FHD", " Version Longue", " Extended", " (Director's cut)", " _HD_", " IMAX remastered"];
  const years = ["", "", " (1984)", " (2021)", " [2021]", " (2021 VF)", " (2021 2022)", " (4K)", " (Partie 2)", " (", " [FR] (2021)", " ()"];
  return Array.from({ length: size }, (_, n) => {
    const kind = pick(["movie", "movie", "movie", "live", "live", "series"]), item = { id: kind + "-" + (n % 97 ? n : n - 1), kind, title: pick(before) + pick(names) + pick(years) + pick(after), group: pick(["FR Cinéma", "FR CINEMA", "", "ES Cine", undefined]) };
    if (random() < .3) item.year = pick(["2021", "1984", "2021-05-03", 2021, "20211", "", null]);
    if (random() < .3) item[pick(["tmdb", "tmdbID"])] = pick(["12", " 12 ", 12, "0", "012", "1234567890", "abc", ""]);
    if (random() < .2) item.director = pick(["Denis Villeneuve", "DENIS VILLENEUVE", "David Lynch", "", " "]);
    if (kind === "live" && random() < .7) item[pick(["guide", "epgChannelID"])] = pick(["tf1.fr", " tf1.fr ", "m6.fr", "", 12, "\"x\""]);
    if (random() < .03) item.sourceID = pick(["autre", "", null]);
    if (random() < .02) item.season = pick([1, null]);
    if (random() < .02) item.isSeriesCollection = true;
    if (random() < .01) item.id = "episode-" + n;
    return item;
  });
}

test("the fast identities are those of the plain reading", () => {
  let grouped = 0;
  for (const seed of [1, 2, 3]) {
    const raw = corpus(seed, 12000), seen = new Set(), items = raw.filter(item => !seen.has(item.id) && seen.add(item.id));
    const index = buildCatalogVersions(raw, { sourceID: "source" }), keys = plainKeys(items, "source"), works = new Map();
    for (const item of items) {
      assert.equal(index.key(item.id), keys.get(item.id), JSON.stringify(item));
      const key = keys.get(item.id);
      if (key) works.set(key, [...(works.get(key) || []), item]);
    }
    for (const rows of works.values()) {
      const first = rows.map(item => item.id).reduce((a, b) => b < a ? b : a);
      for (const item of rows) assert.equal(index.representativeID(item.id), first);
      assert.deepEqual(index.variants(first), rows);
      if (rows.length > 1) grouped++;
    }
    assert.equal(index.groups.size, [...works.values()].filter(rows => rows.length > 1).length);
  }
  assert.ok(grouped > 500, "the corpus holds works in several versions");
});

test("a profile that hides nothing is given the same catalogue without being asked title by title", async () => {
  const kept = new Map(), library = createPersonalLibrary({ storage: { getItem: key => kept.get(key), setItem: (key, value) => kept.set(key, value) } });
  const items = corpus(5, 4000), pause = async () => {}, signal = new AbortController().signal;
  const asking = new Proxy(library, { get: (target, key) => key === "restricts" ? () => true : target[key] });
  assert.equal(library.restricts(), false);
  const whole = await projectCatalogue(items, "s", library, [], pause, signal), asked = await projectCatalogue(items, "s", asking, [], pause, signal);
  assert.deepEqual(whole.rows, asked.rows);
  assert.deepEqual(whole.ledger, asked.ledger);
  assert.deepEqual([...whole.workIDs], [...asked.workIDs]);
  // The figures of the home screen are told from the list itself until its catalogue is there.
  for (const kind of ["live", "movie", "series"]) assert.equal(whole.byKind[kind].length, items.filter(item => item.kind === kind).length);
  library.hideItems(["s:" + whole.rows[3].id]);
  assert.equal(library.restricts(), true);
  const less = await projectCatalogue(items, "s", library, [], pause, signal);
  assert.ok(!less.rows.some(item => item.id === whole.rows[3].id));
});
