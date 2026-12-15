// The trailers of a film, looked for where they are kept: the video a provider names, those
// Wikidata files under the film, the excerpts of the iTunes Store of the country of the
// interface, the files of the Internet Archive. The same questions and the
// same order as TrailerLookup.swift: "bande annonce youtube, fallback autre site de bande
// annonce, dans la langue du logiciel si possible ou l’originale sinon" (David, 3/12), "oui
// plusieurs fallback si besoin" (4/12). Never the film itself. Only the name, the year and the
// public number of the film leave the device, the title and the country of the store.
import { bracketedYear, comparable, isMark, nameWords, readableName, split, words, yearIn } from "./film-names.mjs";
import { trailerRoute } from "./metadata.mjs";
import { namesStream } from "./stream-policy.mjs";
import { tmdbDetails, tmdbFacts, tmdbKey, tmdbMatch, tmdbSearch, tmdbTrailers } from "./tmdb.mjs";

// ---- What a trailer speaks, as far as the name of its video tells: TrailerSpeech.swift.
const spoken = code => ({ spoken: code }), subtitled = code => ({ subtitled: code }), original = {};
export function readSpeech(title) {
  const raw = String(title || "").toLowerCase(), all = words(title), set = new Set(all);
  const has = (...any) => any.some(word => set.has(word));
  const says = (...any) => any.some(text => raw.includes(text));
  const pair = (first, ...second) => all.some((word, at) => word === first && second.includes(all[at + 1]));
  if (has("vostfr", "vostf", "vost") || (pair("vo", "st") && !has("vosta")) || (has("sous") && all.some(word => word.startsWith("titre")))) return subtitled("fr");
  if (has("vf", "vff", "vfq", "vfi", "truefrench") || pair("version", "francaise", "french") || pair("en", "francais") ||
      pair("trailer", "francais", "french") || pair("french", "trailer", "dub", "dubbed", "version")) return spoken("fr");
  if (pair("bande", "annonce", "annonces")) return has("vo") ? original : spoken("fr");
  if (has("subtitulado", "subtitulada", "subtitulos", "vose")) return subtitled("es");
  if (has("doblado", "doblada", "castellano") || pair("espanol", "latino") || pair("trailer", "espanol") || pair("en", "espanol")) return spoken("es");
  if (has("legendado", "legendada")) return subtitled("pt");
  if (has("dublado", "dublada") || pair("trailer", "portugues") || pair("em", "portugues")) return spoken("pt");
  if (says("tráiler") || pair("avance", "oficial", "espanol")) return spoken("es");
  if (has("omu")) return subtitled("de");
  if (pair("german", "deutsch", "trailer") || pair("deutsch", "german", "trailer") || pair("trailer", "german", "deutsch")) return spoken("de");
  if (pair("sub", "ita")) return subtitled("it");
  if (pair("trailer", "italiano", "ita") || pair("ufficiale", "italiano")) return spoken("it");
  if (says("субтитр")) return subtitled("ru");
  if (says("трейлер", "тизер")) return spoken("ru");
  if (says("吹替", "吹き替え")) return spoken("ja");
  if (says("予告", "特報")) return subtitled("ja");
  if (says("国语", "國語", "配音")) return spoken("zh");
  if (says("预告", "預告", "中文字幕", "中字")) return subtitled("zh");
  if (says("예고")) return subtitled("ko");
  if (says("مدبلج")) return spoken("ar");
  if (says("مترجم", "إعلان", "اعلان", "تريلر", "برومو")) return subtitled("ar");
  if (says("fragman")) return says("dublaj") ? spoken("tr") : subtitled("tr");
  if (has("zwiastun")) return has("dubbing") ? spoken("pl") : subtitled("pl");
  for (const [name, code] of [["hindi", "hi"], ["tamil", "ta"], ["telugu", "te"], ["malayalam", "ml"], ["kannada", "kn"], ["bengali", "bn"], ["punjabi", "pa"]])
    if (has(name)) return spoken(code);
  if (pair("eng", "sub", "subs", "subtitles") || pair("english", "sub", "subs", "subtitles", "subtitled") || has("vosta")) return subtitled("en");
  if (pair("english", "dub", "dubbed", "version", "trailer")) return spoken("en");
  return original;
}
export function namesATrailer(title) {
  const raw = String(title || "").toLowerCase(), all = words(title);
  return all.some((word, at) => word.startsWith("trailer") || word.startsWith("teaser") || ["zwiastun", "anuncio", "avance"].includes(word) ||
    (word === "bande" && all[at + 1]?.startsWith("annonce"))) ||
    ["трейлер", "тизер", "予告", "特報", "预告", "預告", "예고", "إعلان", "اعلان", "تريلر", "fragman"].some(text => raw.includes(text));
}
/** How far it is from what a sheet asks for: 0 is the best; beyond `farthest` it is not looked up. */
export const farthest = 4;
export function rankSpeech(speech, language, film) {
  if (speech.spoken) return speech.spoken === language ? 0 : speech.spoken === film ? 2 : speech.spoken === "en" ? (film ? 4 : 2) : 6;
  if (speech.subtitled) return speech.subtitled === language ? 1 : 3;
  return film === language ? 0 : 2;
}

// ---- What Wikidata knows of a film: FilmIdentity.swift.
const service = "https://www.wikidata.org/w/api.php";
const languages = { Q1860: "en", Q150: "fr", Q1321: "es", Q5146: "pt", Q7737: "ru", Q5287: "ja", Q7850: "zh", Q9192: "zh", Q9186: "zh",
  Q727694: "zh", Q13955: "ar", Q29919: "ar", Q188: "de", Q652: "it", Q9176: "ko", Q1568: "hi", Q256: "tr", Q9027: "sv", Q9035: "da", Q9043: "no",
  Q1412: "fi", Q7411: "nl", Q809: "pl", Q9168: "fa", Q9288: "he", Q9217: "th", Q5885: "ta", Q8097: "te", Q36236: "ml", Q33673: "kn", Q9610: "bn",
  Q58635: "pa", Q9129: "el", Q7913: "ro", Q9067: "hu", Q9056: "cs", Q8798: "uk", Q7918: "bg", Q9299: "sr", Q6654: "hr", Q7026: "ca", Q9240: "id",
  Q9199: "vi", Q294: "is", Q1617: "ur" };
/** What a series is at Wikidata: a television, animated, anime or web series, a miniseries. A series
    has its trailer too, one for the whole series (« pas pour chaque episode, juste pour chaque serie »,
    David, 10/12). */
const seriesKinds = new Set("Q5398426 Q1259759 Q526877 Q63952888 Q581714 Q117467246 Q15416".split(" "));
/** Sagas, games, series, albums and programmes bear the names of films. */
const otherKinds = new Set(("Q24856 Q7889 Q5398426 Q1259759 Q482994 Q15416 Q196600 Q7725634 Q8261 Q105543609 Q134556 Q4167410 Q21191270 " +
  "Q1983062 Q3464665").split(" "));
const ask = params => service + "?" + new URLSearchParams({ ...params, format: "json", origin: "*" });
const searches = {
  number: (id, series) => /^\d{1,9}$/.test(id || "")
    ? ask({ action: "query", list: "search", srsearch: "haswbstatement:" + (series ? "P4983" : "P4947") + "=" + id, srlimit: "2" }) : null,
  name: (name, language) => name && name.length <= 200
    ? ask({ action: "wbsearchentities", search: name, language, uselang: language, type: "item", limit: "15" }) : null,
  text: (name, series) => name && name.length <= 200
    ? ask({ action: "query", list: "search", srsearch: name + " haswbstatement:" + (series ? "P4983" : "P57"), srlimit: "15" }) : null,
};
const list = value => Array.isArray(value) ? value : [];
export function identifiers(answer) {
  const found = Array.isArray(answer?.search) ? answer.search.slice(0,20).map(item => item?.id)
    : list(answer?.query?.search).slice(0,20).map(item => item?.title);
  return found.filter(id => typeof id === "string" && /^Q\d{1,11}$/.test(id));
}
const value = snak => snak?.datavalue?.value;
const values = statements => list(statements).filter(one => one && one.rank !== "deprecated").map(one => value(one.mainsnak));
const itemIDs = statements => values(statements).map(one => one?.id).filter(Boolean);
const texts = statements => values(statements).filter(one => one?.text && one.language);
const releaseYears = statements => new Set(values(statements).map(one => Number(String(one?.time || "").slice(1, 5))).filter(Boolean));
const shortCode = language => { const code = String(language || "").split("-")[0].toLowerCase(); return /^[a-z]{2,3}$/.test(code) ? code : undefined; };
function identity(entity) {
  const claims = entity.claims || {}, label = code => entity.labels?.[code]?.value;
  const language = itemIDs(claims.P364).map(id => languages[id]).find(Boolean);
  const written = texts(claims.P1476);
  const own = written.find(title => language && shortCode(title.language) === language) || written[0];
  const videos = list(claims.P1651).filter(one => one && one.rank !== "deprecated").map(one => {
    const route = trailerRoute(value(one.mainsnak));
    const said = list(one.qualifiers?.P407).map(snak => languages[value(snak)?.id]).find(Boolean);
    return route?.youtube && { id: route.youtube, language: said };
  }).filter(Boolean);
  const number = property => values(claims[property]).find(one => typeof one === "string" && /^[1-9]\d{0,8}$/.test(one));
  const imdb = values(claims.P345).find(one => typeof one === "string" && /^tt\d{6,9}$/.test(one));
  return { titles: [...new Set([own?.text, label("en"), label("mul")].filter(Boolean))], language: language || shortCode(own?.language), videos: videos.slice(0, 12),
    tmdbMovie: number("P4947"), tmdbShow: number("P4983"), imdb };
}
/** Which of these items is the film. A trusted one was found by the number of the film; the others
    must bear one of its names and come out in its year. */
export function choose(answer, ids, names, year, trusted = false, series = false) {
  const wanted = new Set(names.map(comparable).filter(Boolean));
  let best, rivals = 0;
  for (const [position, id] of ids.entries()) {
    const entity = answer?.entities?.[id], claims = entity?.claims;
    if (!claims) continue;
    if (trusted) { best = { entity, rank: 0, id }; break; }
    if (series ? !itemIDs(claims.P31).some(kind => seriesKinds.has(kind))
      : !claims.P57 || itemIDs(claims.P31).some(kind => otherKinds.has(kind))) continue;
    const labels = Object.values(entity.labels || {}).map(one => one?.value).concat(texts(claims.P1476).map(one => one.text));
    const aliases = Object.values(entity.aliases || {}).flat().map(one => one?.value);
    let rank;
    if (labels.some(text => wanted.has(comparable(text)))) rank = 0;
    else if (aliases.some(text => wanted.has(comparable(text)))) rank = 1000;
    else continue;
    const years = releaseYears(series ? [...list(claims.P580), ...list(claims.P577)] : claims.P577);
    if (year) {
      if (years.has(year)) rank += 0;
      else if (!years.size) rank += 4000;
      else if ([...years].some(one => Math.abs(one - year) <= 1)) rank += 2000;
      else continue;
    }
    rivals++;
    rank += position;
    if (!best || rank < best.rank) best = { entity, rank, id };
  }
  if (!best || (!trusted && !year && rivals > 1)) return null;
  // The number of the entity and its sitelinks travel with it: the sheet of lot 2 reads the
  // article of the interface language from the very same question (MISSION.md, 10/12).
  return { film: identity(best.entity), sure: trusted || best.rank < 1000, id: best.id, sitelinks: best.entity.sitelinks };
}
/** The question to Wikidata to know which film or series a title is: by the number its provider
    gave, then by its name, then by its name and its kind — never a film for a series. The trailers
    and the sheet of lot 2 ask it the same way, so the answer is asked once per title. */
export async function identifyFilm(fetched, film, name, language) {
  const body = async address => {
    const answer = address && await fetched(address);
    return answer?.status === 200 ? answer.data : undefined;
  };
  async function pick(search, trusted) {
    const found = await body(search);
    if (found === undefined) return { whole: false };
    const ids = identifiers(found);
    if (!ids.length) return { whole: true };
    const items = await body(ask({ action: "wbgetentities", ids: ids.slice(0, 20).join("|"), props: "labels|aliases|claims|sitelinks",
      languages: [...new Set([language, "en", "mul"])].join("|") }));
    if (items === undefined) return { whole: false };
    return { value: choose(items, ids, [name, film.originalTitle].filter(Boolean), film.year, trusted, film.series), whole: true };
  }
  if (film.tmdb) {
    const exact = await pick(searches.number(film.tmdb, film.series), true);
    if (exact.value) return { ...exact.value, whole: true };
  }
  const named = await pick(searches.name(name, language));
  if (named.value?.sure) return { ...named.value, whole: true };
  const worded = await pick(searches.text(name, film.series));
  if (worded.value && (worded.value.sure || !named.value)) return { ...worded.value, whole: true };
  const chosen = named.value;
  return { film: chosen?.film, sitelinks: chosen?.sitelinks, whole: named.whole && worded.whole };
}

// ---- The Internet Archive: ArchiveTrailers in TrailerSearch.swift.
const tail = new Set(("trailer trailers teaser official theatrical international intl final imax original bande annonce officielle anuncio " +
  "avance oficial ufficiale offizieller prores open matte red band movie film version us uk domestic francaise francais sous titree titre titres " +
  "st deutsch german italiano espanol").split(" "));
const archiveCodes = { eng: "en", english: "en", en: "en", fre: "fr", fra: "fr", french: "fr", francais: "fr", fr: "fr", spa: "es", spanish: "es",
  espanol: "es", es: "es", por: "pt", portuguese: "pt", pt: "pt", rus: "ru", russian: "ru", ru: "ru", jpn: "ja", japanese: "ja", ja: "ja", chi: "zh",
  zho: "zh", chinese: "zh", zh: "zh", ara: "ar", arabic: "ar", ar: "ar", ger: "de", deu: "de", german: "de", de: "de", ita: "it", italian: "it", it: "it" };
const one = value => Array.isArray(value) ? one(value[0]) : typeof value === "number" ? String(value) : typeof value === "string" ? value : undefined;
export function archiveSearch(titles, everywhere = false) {
  const asked = [...new Set(titles.map(title => nameWords(title).join(" ")).filter(name => name.replace(/ /g, "").length >= 2))];
  if (!asked.length) return null;
  const names = asked.map(name => "title:(" + name + ")").join(" OR ");
  const named = asked.length > 1 ? "(" + names + ")" : names;
  const query = new URLSearchParams({ q: everywhere
    ? "mediatype:(movies) AND " + named + ' AND title:(trailer OR teaser OR "bande annonce")' : "collection:(movie_trailers) AND " + named });
  for (const field of ["identifier", "title", "year", "language"]) query.append("fl[]", field);
  query.append("rows", "50"); query.append("sort[]", "downloads desc"); query.append("output", "json");
  return "https://archive.org/advancedsearch.php?" + query;
}
export function archiveCandidates(answer) {
  return list(answer?.response?.docs).slice(0,50).filter(doc => typeof doc?.identifier === "string")
    .map(doc => ({ identifier: doc.identifier, title: one(doc.title), year: Number(one(doc.year)) || null,
    language: archiveCodes[words(one(doc.language)).join(" ")] }))
    .filter(candidate => /^[\p{L}\p{N}._-]+$/u.test(candidate.identifier || "") && candidate.title);
}
const isYear = word => /^(19|20)\d\d$/.test(word);
export const archiveSpeech = candidate => {
  const said = readSpeech(candidate.title);
  return said === original && candidate.language ? spoken(candidate.language) : said;
};
/** The trailers of this film among the answers, the best first: "Dune" is not "Dune: Part Two". */
export function rankArchive(candidates, titles, year, language, film, anyVideo = false) {
  const names = titles.map(nameWords).filter(name => name.length), kept = [];
  for (const [position, candidate] of candidates.entries()) {
    const parts = split(candidate.title), all = nameArticle(words(parts.outside));
    let rest;
    for (const wanted of names) {
      if (all.length < wanted.length || wanted.some((word, at) => all[at] !== word)) continue;
      const after = all.slice(wanted.length);
      if (/^\d{1,2}$/.test(after[0])) continue;
      if (after.every(word => tail.has(word) || isMark(word) || /^\d{1,2}$/.test(word) || (year && isYear(word)))) { rest = after; break; }
    }
    if (!rest) continue;
    if (year) {
      const written = parts.parts.map(yearIn).find(Boolean) ?? Number(rest.find(isYear) || 0);
      if (written && Math.abs(written - year) > 1) continue;
      if (!written && candidate.year && (candidate.year < year - 3 || candidate.year > year + 1)) continue;
      if (!written && !candidate.year) continue;
    } else if (anyVideo) continue;
    if (anyVideo && !namesATrailer(candidate.title)) continue;
    const distance = rankSpeech(archiveSpeech(candidate), language, film);
    if (distance > farthest) continue;
    kept.push({ candidate, rank: distance * 10000 + (rest.includes("teaser") ? 1000 : 0) + position });
  }
  return kept.sort((a, b) => a.rank - b.rank).map(entry => entry.candidate);
}
const leading = new Set("the a an le la les l un une el los las il lo i gli der die das o os as".split(" "));
const nameArticle = all => all.length > 1 && leading.has(all[0]) ? all.slice(1) : all;
/** The file every device plays: H.264 in an MP4, not a master of several gigabytes. */
export function archiveStream(answer, identifier) {
  const formats = ["h.264 ia", "h.264", "h.264 hd", "mpeg4", "512kb mpeg4"];
  let best;
  for (const file of list(answer?.result ?? answer?.files)) {
    if (typeof file?.name !== "string") continue;
    const order = formats.indexOf(String(file.format || "").toLowerCase()), name = String(file.name || ""), lower = name.toLowerCase();
    if (order < 0 || !/\.(mp4|m4v)$/.test(lower) || /x265|h\.?265|hevc|av1|vp9|10-?bit/.test(lower)) continue;
    const size = Number(one(file.size)) || 0, height = Number(one(file.height)) || 0;
    if (size <= 200000 || size >= 400000000 || height > 1080) continue;
    const rank = order * 10000 - height;
    if (!best || rank < best.rank) best = { name, rank };
  }
  return best ? "https://archive.org/download/" + encodeURIComponent(identifier) + "/" + best.name.split("/").map(encodeURIComponent).join("/") : null;
}

// ---- The iTunes Store: TrailerStoreSearch.swift. « et parfois aucune bande annonce »
// (David, 4/12). The bare question answers every kind of content; the films are kept among
// them, only the title and the country leave the device, and the strict matching decides.
const storeCountries = { fr: "FR", de: "DE", es: "ES", ca: "ES", it: "IT", pt: "PT", "pt-br": "BR", nl: "NL", sv: "SE", da: "DK",
  nb: "NO", no: "NO", fi: "FI", pl: "PL", cs: "CZ", sk: "SK", hu: "HU", ro: "RO", hr: "HR", el: "GR", tr: "TR", uk: "UA", he: "IL",
  ar: "AE", hi: "IN", ja: "JP", ko: "KR", "zh-hant": "TW", th: "TH", vi: "VN", id: "ID", ms: "MY" };
export function storeCountry(language) {
  const tag = String(language || "").toLowerCase().replace(/_/g, "-");
  return storeCountries[tag] || storeCountries[tag.split("-")[0]] || "US";
}
export function storeSearchURL(term, country, limit = 10) {
  if (!term || term.length < 2) return null;
  return "https://itunes.apple.com/search?" + new URLSearchParams({ country, limit: String(limit), term });
}
export function storeItems(answer) {
  return list(answer?.results)
    .filter(one => one?.kind === "feature-movie" && typeof one.trackName === "string" && one.trackName && trailerRoute(one.previewUrl)?.url)
    .map(one => ({ title: one.trackName, year: yearIn(one.releaseDate) || null, previewURL: one.previewUrl }));
}
/** The questions to ask, best first: the cleaned catalogue title, the original, the head. */
export function storeQueries(film) {
  const result = [];
  const keep = term => { const cleaned = readableName(term); if (cleaned && cleaned.length >= 2 && !result.includes(cleaned)) result.push(cleaned); };
  keep(film.name);
  if (film.originalTitle) keep(film.originalTitle);
  if (result.length) {
    const head = result[0].split(/[:\-]/)[0].trim();
    if (head.length >= 2 && !result.includes(head) && result.length < 3) result.push(head);
  }
  return result;
}
/** The excerpt of this film, or none: the whole title, and the year within one. */
export function storeExcerpt(items, titles, year) {
  const wanted = new Set(titles.map(title => comparable(title)).filter(Boolean));
  if (!wanted.size) return null;
  const matched = items.filter(one => wanted.has(comparable(one.title)) && (!year || (one.year && Math.abs(one.year - year) <= 1)));
  if (!year && matched.length > 1) return null;
  return matched[0] || null;
}

// ---- KinoCheck: the official trailers filed under the public number of a film.
// The API answers without a key, at most 1000 requests a day from one device,
// and its terms (cited 23/09/2024, read 10/12) say it is made to improve
// applications; only the public number (IMDb or The Movie Database) and the
// language leave the device. It keeps German and English only: the language of
// the interface first, then the original version, never a third language. An
// answer that does not echo the number asked is another film: nothing.
const kinoService = "https://api.kinocheck.com/";
export function kinocheckLanguage(language, own) {
  const base = String(language || "").split("-")[0].toLowerCase();
  if (base === "en" || base === "de") return base;
  return own === "en" || own === "de" ? own : null;
}
export function kinocheckAsked(known, film) {
  const imdb = known?.imdb;
  if (typeof imdb === "string" && /^tt\d{6,9}$/.test(imdb)) return { imdb };
  const number = film.tmdb || known?.[film.series ? "tmdbShow" : "tmdbMovie"];
  if (number && /^\d{1,9}$/.test(String(number))) return { tmdb: String(number) };
  return null;
}
export function kinocheckURL(asked, series, talk) {
  if (!asked || !talk) return null;
  const params = asked.imdb ? { imdb_id: asked.imdb, language: talk } : { tmdb_id: asked.tmdb, language: talk };
  return kinoService + (series ? "shows" : "movies") + "?" + new URLSearchParams(params);
}
const kinoKinds = new Set(["Trailer", "Teaser Trailer"]);
export function kinocheckTrailers(answer, asked, year) {
  if (!answer || typeof answer !== "object") return [];
  const same = (asked.imdb && String(answer.imdb_id || "").toLowerCase() === asked.imdb.toLowerCase()) ||
    (asked.tmdb && String(answer.tmdb_id ?? "") === asked.tmdb);
  if (!same) return [];
  const written = Number(answer.release_year);
  if (year && written > 0 && Math.abs(written - year) > 1) return [];
  const kept = [], seen = new Set(), videos = list(answer.videos);
  for (let n = -1; n < videos.length; n++) {
    const video = n < 0 ? answer.trailer : videos[n], id = video?.youtube_video_id;
    if (typeof id !== "string" || !/^[a-zA-Z0-9_-]{11}$/.test(id) || seen.has(id)) continue;
    const kinds = Array.isArray(video.categories) ? video.categories.map(String) : [];
    if (!kinds.some(kind => kinoKinds.has(kind))) continue;
    seen.add(id);
    kept.push({ id, language: video.language || null });
    if (kept.length === 4) break;
  }
  return kept;
}
/** The videos of Wikidata and of KinoCheck without a video asked twice at YouTube. */
function withoutDoubles(filedVideos, kinoVideos) {
  const seen = new Set();
  return [...filedVideos, ...kinoVideos].filter(one => !seen.has(one.id) && seen.add(one.id));
}

// ---- Dailymotion: the French trailers, only what a verified account posts, and
// only what the name and the year control (« trouve vraiment des sources fiables
// pour... bandes annonces », David, 10/12). The public search API answers
// without a key; on a French interface the name of the film and the words
// « bande annonce » leave the device, never the account nor anything of the
// provider. A video of another film, of a suite, of another year is nothing:
// the probe of 10/12 (35 titles, 24 right, 11 nothing, never another film)
// keeps the strict filter below, and the player of the sheet shows at most two.
const dailyService = "https://api.dailymotion.com/videos";
const dailyFields = "id,title,description,duration,owner.screenname,owner.verified,allow_embed,uploaded_time";
const dailySays = ["bande annonce", "trailer", "teaser", "annonce", "extrait"];
const dailySuite = /^(?:\d{1,3}|deux|trois|quatre|cinq|ii|iii|iv|v|deuxieme|troisieme|seconde|second)$/;
const dailySortie = /(?:sortie|sorti|au cinéma|au cinema|parution|en salles|date de sortie)[^.]{0,40}?((?:19|20)\d\d)/i;
export function dailymotionSearchURL(name) {
  const cleaned = readableName(name);
  if (!cleaned || cleaned.length < 2) return null;
  return dailyService + "?" + new URLSearchParams({ search: cleaned + " bande annonce", fields: dailyFields, language: "fr", limit: "10" });
}
function dailyYear(titleWords, description, uploaded, year) {
  if (!year) return false;
  const years = titleWords.filter(isYear);
  if (years.length) return years.some(word => Math.abs(Number(word) - year) <= 1);
  const told = dailySortie.exec(description);
  if (told) return Math.abs(Number(told[1]) - year) <= 1;
  const stamped = Number(uploaded);
  if (Number.isFinite(stamped) && stamped > 0) {
    const when = new Date(stamped * 1000).getUTCFullYear();
    if (when >= 1900 && when <= 2100 && Math.abs(when - year) <= 1) return true;
  }
  return false;
}
export function dailymotionTrailers(answer, names, year) {
  const wanted = [...new Set(names.map(comparable).filter(Boolean))].map(name => name.split(" ")).sort((a,b)=>b.length-a.length);
  if (!wanted.length || !year) return [];
  const kept = [];
  for (const video of Array.isArray(answer?.list) ? answer.list : []) {
    const id = String(video?.id || "");
    if (!/^[a-zA-Z0-9]{6,12}$/.test(id)) continue;
    if (video["owner.verified"] !== true || video.allow_embed !== true) continue;
    const duration = Number(video.duration) || 0;
    if (duration < 30 || duration > 300) continue;
    const title = comparable(video.title), titleWords = title.split(" ");
    if (!dailySays.some(word => title.includes(word))) continue;
    let at;
    const named = wanted.find(words => {
      at = titleWords.findIndex((_,start) => words.every((word,n) => titleWords[start+n] === word));
      return at >= 0;
    });
    if (!named) continue;
    const rest = titleWords.slice(at+named.length);
    if (dailySuite.test(rest[0]) || (/^(part|partie|chapitre|chapter)$/.test(rest[0]) && dailySuite.test(rest[1]))) continue;
    if (!dailyYear(titleWords.slice(0,at).concat(rest), String(video.description || ""), video.uploaded_time, year)) continue;
    kept.push({ dailymotion: id, speech: readSpeech(String(video.title || "")) });
  }
  return kept.slice(0, 2);
}

// ---- The whole search for one film.
const day = 86400000;
function kept() {
  try {
    const data = JSON.parse(localStorage.getItem("flux.web.trailers"));
    return data && typeof data === "object" && !Array.isArray(data) ? data : {};
  } catch { return {}; }
}
function fresh(entry) {
  const found = entry?.result?.found, now = Date.now();
  if (!Array.isArray(found) || found.length > 20 || !Number.isFinite(entry.asked) ||
      entry.asked > now || now-entry.asked >= (found.length ? 30 : 3)*day) return false;
  return found.every(one => {
    if (!one?.speech || typeof one.speech !== "object") return false;
    if (one.dailymotion) return typeof one.dailymotion === "string" && /^[a-zA-Z0-9]{6,12}$/.test(one.dailymotion);
    if (one.youtube) return typeof one.youtube === "string" && /^[a-zA-Z0-9_-]{11}$/.test(one.youtube);
    return !!trailerRoute(one.url)?.url;
  });
}
function keep(key, entry) {
  const all = Object.entries({ ...kept(), [key]: entry }).filter(([,value]) => Number.isFinite(value?.asked))
    .sort((a, b) => b[1].asked - a[1].asked).slice(0, 300);
  try { localStorage.setItem("flux.web.trailers", JSON.stringify(Object.fromEntries(all))); } catch {}
}
/** `fetched(address)` answers {status, data}, or nothing when the network does not. */
export function trailerSearch(fetched) {
  const body = async address => {
    const answer = address && await fetched(address);
    return answer?.status === 200 ? answer.data : undefined;
  };
  async function video(id) {
    const answer = await fetched("https://www.youtube.com/oembed?url=" + encodeURIComponent("https://www.youtube.com/watch?v=" + id) + "&format=json");
    if (!answer) return null;
    if ([400, 401, 403, 404].includes(answer.status)) return { gone: true };
    if (answer.status !== 200) return null;
    const title = answer.data?.title, sold = comparable(answer.data?.author_name || "") === "youtube movies";
    return { gone: sold, title, speech: readSpeech(title), trailer: !sold && namesATrailer(title) };
  }
  const identify = (film, name, language) => identifyFilm(fetched, film, name, language);
  async function filed(videos, language, film, check) {
    const asked = videos.filter(one => !one.language || rankSpeech(spoken(one.language), language, film) <= farthest).slice(0, 4);
    const answers = await Promise.all(asked.map(async one => {
      const told = await check(one.id);
      if (!told?.trailer) return null;
      return { youtube: one.id, speech: told.speech === original && one.language ? spoken(one.language) : told.speech };
    }));
    return answers.filter(Boolean);
  }
  async function archived(titles, year, language, film) {
    const answer = await body(archiveSearch(titles));
    if (answer === undefined) return { found: [], whole: false };
    let whole = true, chosen = rankArchive(archiveCandidates(answer), titles, year, language, film);
    if (!chosen.length && year) {
      const wider = await body(archiveSearch(titles, true));
      if (wider === undefined) whole = false;
      else chosen = rankArchive(archiveCandidates(wider), titles, year, language, film, true);
    }
    const found = [];
    for (const candidate of chosen.slice(0, 4)) {
      const list = await body("https://archive.org/metadata/" + encodeURIComponent(candidate.identifier) + "/files");
      if (list === undefined) { whole = false; continue; }
      const url = archiveStream(list, candidate.identifier);
      if (url && found.push({ url, speech: archiveSpeech(candidate) }) === 2) break;
    }
    return { found, whole };
  }
  async function excerptAt(term, country, titles, year) {
    const address = storeSearchURL(term, country);
    if (!address) return null;
    const answer = await body(address);
    if (answer === undefined) return null;
    return storeExcerpt(storeItems(answer), titles, year);
  }
  /** The store of the country of the interface, then the US store for the version of the
      film, both at once; the title without its subtitle is the last attempt. The store of
      the interface keeps the trailer of its country and its excerpt speaks that language;
      the US store answers the version of the film, and only when the local one keeps none. */
  async function stored(film, language) {
    const queries = storeQueries(film);
    if (!queries.length) return [];
    const country = storeCountry(language);
    const base = String(language || "").split("-")[0].toLowerCase();
    const local = country !== "US" || base === "en";
    // A shortened query may find a film, but cannot identify it.
    const titles = [film.name, film.originalTitle].map(readableName).filter(Boolean);
    const first = queries[0], ownTitle = queries[1] || first;
    const answers = await Promise.all([excerptAt(first, country, titles, film.year),
      ownTitle === first && country === "US" ? null : excerptAt(ownTitle, "US", titles, film.year)]);
    if (answers[0]) return [{ url: answers[0].previewURL, speech: local ? spoken(base) : original }];
    if (answers[1]) return [{ url: answers[1].previewURL, speech: original }];
    if (queries.length > 2) {
      const retry = await Promise.all([excerptAt(queries[2], country, titles, film.year),
        country === "US" ? null : excerptAt(queries[2], "US", titles, film.year)]);
      if (retry[0]) return [{ url: retry[0].previewURL, speech: local ? spoken(base) : original }];
      if (retry[1]) return [{ url: retry[1].previewURL, speech: original }];
    }
    return [];
  }
  /** TMDB, with the key of the user only: the number the provider or Wikidata gave, else the name
      and the year; each video it names is checked at YouTube as the others are. */
  async function fromTMDB(film, titles, language, key, known, check = video) {
    if (!tmdbKey(key)) return { found: [] };
    let id = film.tmdb || (film.series ? known?.tmdbShow : known?.tmdbMovie);
    if (!id) id = tmdbMatch(await body(tmdbSearch(film.series, titles[0], film.year, key, language)), titles, film.year);
    const details = id && await body(tmdbDetails(film.series, id, key, language));
    if (!details) return { found: [] };
    const result = tmdbTrailers(details, language);
    const checked = await Promise.all(result.found.slice(0, 4).map(async one => (await check(one.youtube))?.gone ? null : one));
    return { language: result.language, found: checked.filter(Boolean), facts: tmdbFacts(details) };
  }
  /** KinoCheck, after the identification: its answer is kept only when it echoes the number
      asked, and its videos pass through the same check at YouTube as the ones of Wikidata. */
  async function fromKinoCheck(known, film, language, own) {
    const talk = kinocheckLanguage(language, own);
    const asked = talk && kinocheckAsked(known, film);
    const address = asked && kinocheckURL(asked, film.series, talk);
    if (!address) return [];
    const answer = await body(address);
    return answer === undefined ? [] : kinocheckTrailers(answer, asked, film.year);
  }
  /** Dailymotion, on a French interface only: the French trailers are there, and the name of the
      film is all that leaves the device. */
  async function fromDailymotion(titles, film, language) {
    if (String(language || "").split("-")[0].toLowerCase() !== "fr") return { found: [] };
    const address = dailymotionSearchURL(titles[0]);
    if (!address) return { found: [] };
    const answer = await body(address);
    return { found: answer === undefined ? [] : dailymotionTrailers(answer, titles, film.year) };
  }
  /** Nothing when the network did not answer: such a film is asked for again. A series asks only
      Wikidata, KinoCheck, Dailymotion and TMDB: the store and the Internet Archive keep the
      trailers of films. */
  async function search(film, language, key) {
    const name = readableName(film.name);
    if (!name) return null;
    const known = await identify(film, name, language), own = known.film?.language;
    const titles = [...new Set([name, film.originalTitle, ...(known.film?.titles || [])].filter(Boolean))];
    const kino = await fromKinoCheck(known.film, film, language, own);
    const checks = new Map();
    const check = id => {
      if (!checks.has(id)) checks.set(id,video(id));
      return checks.get(id);
    };
    const [videos, store, archive, tmdb, daily] = await Promise.all([filed(withoutDoubles(known.film?.videos || [], kino), language, own, check),
      film.series ? [] : stored(film, language),
      film.series ? { found: [], whole: true } : archived(titles, film.year, language, own),
      fromTMDB(film, titles, language, key, known.film, check),
      fromDailymotion(titles, film, language)]);
    const found = [...tmdb.found, ...videos, ...store, ...archive.found, ...daily.found];
    return found.length || (known.whole && archive.whole) ? { language: own || tmdb.language, found } : null;
  }
  return { search, video, fromTMDB };
}
/** Everything that can be played, the best first. Never the film itself, never a page opened
    outside. A provider stream carries no language: it never comes before a trailer that speaks
    the interface (« un flux fournisseur sans langue connue … ne doit pas écraser une VF
    incrustable disponible », David 6/12), and stays first when nothing better is known. An
    embed of Dailymotion comes last of the embeds: a file and a video of YouTube are read by
    every device, an embed of a third site only by the page. */
export function orderTrailers(provider, video, result, language) {
  const ranked = [];
  let speaksTheInterface = false;
  for (const [position, one] of (result?.found || []).entries()) {
    if (video?.gone && one.youtube && one.youtube === provider?.youtube) continue;
    const distance = rankSpeech(one.speech, language, result.language);
    if (distance > farthest) continue;
    if (distance <= 1) speaksTheInterface = true;
    const route = one.dailymotion ? { dailymotion: one.dailymotion } : one.youtube ? { youtube: one.youtube } : { url: one.url };
    ranked.push([route, distance * 1000 + (one.dailymotion ? 700 : one.youtube ? 100 : 500) + Math.min(position, 99)]);
  }
  if (provider?.url) ranked.push([{ url: provider.url }, speaksTheInterface ? 1700 : -1]);
  else if (provider?.youtube && !video?.gone)
    ranked.push([{ youtube: provider.youtube }, rankSpeech(video?.speech || original, language, result?.language) * 1000]);
  const seen = new Set();
  return ranked.sort((a, b) => a[1] - b[1]).map(([route]) => route)
    .filter(route => { const key = route.dailymotion || route.youtube || route.url; return !seen.has(key) && seen.add(key); });
}
export function filmOf(item) {
  const year = Number(String(item.year || "").slice(0, 4));
  // Neither title may carry a stream address into a public search.
  const title = value => namesStream(value) ? "" : value;
  return { name: title(item.title), originalTitle: title(item.originalTitle), year: year >= 1900 && year < 2100 ? year : bracketedYear(item.title), tmdb: item.tmdb,
    series: item.kind === "series" };
}
const running = new Map();
function sharedSearch(asked, film, language, key, find, signal) {
  let request = running.get(asked);
  if (!request || request.job.signal.aborted) {
    const job = new AbortController();
    let incomplete = false;
    const lookup = trailerSearch(async address => {
      if (job.signal.aborted) return null;
      const answer = await find(address, job.signal);
      const data = answer?.data;
      if (!answer || [408,425,429].includes(answer.status) || answer.status >= 500 || data?.error ||
          (answer.status === 200 && (!data || typeof data !== "object" || Array.isArray(data)))) incomplete = true;
      return answer;
    });
    request = { job, users:0 };
    running.set(asked, request);
    request.promise = lookup.search(film, language, key).then(answer => {
      if (answer && !job.signal.aborted && (answer.found.length || !incomplete))
        keep(asked, { asked:Date.now(), result:answer });
      return answer;
    }).catch(() => null).finally(() => {
      if (running.get(asked) === request) running.delete(asked);
    });
  }
  request.users++;
  return new Promise(resolve => {
    const leave = () => {
      if (--request.users === 0) request.job.abort();
      resolve(null);
    };
    signal.addEventListener("abort", leave, {once:true});
    request.promise.then(answer => {
      signal.removeEventListener("abort", leave);
      resolve(answer);
    });
  });
}
// A provider may repeat the full film in a trailer field. A fragment only changes its position.
function trailerKey(route) {
  if (route?.youtube) return route.youtube;
  if (route?.url) {
    try { return new URL(route.url).href.split("#",1)[0]; } catch {}
  }
}
export function trailerFilter(item) {
  const streams = new Set([item.url, ...list(item.alternatives)].map(url => trailerKey(trailerRoute(url))).filter(Boolean));
  return route => !streams.has(trailerKey(route));
}
/** Follows what becomes known of the trailers of a film: `update(routes)` with each better answer. */
export async function followTrailers(item, language, signal, update, find = fetchJSON, key = null) {
  if (signal.aborted) return;
  const isTrailer = trailerFilter(item);
  const candidate = trailerRoute(item.trailer);
  const provider = isTrailer(candidate) ? candidate : null;
  update(orderTrailers(provider, null, null, language));
  // A stream of the provider is never replaced.
  if (provider?.url || signal.aborted) return;
  const film = filmOf(item);
  const parts = [comparable(readableName(film.name)), film.year || "", film.tmdb || "", language, film.series ? "série" : "", tmdbKey(key) ? "tmdb" : ""];
  const original = comparable(readableName(film.originalTitle));
  if (original && original !== parts[0]) parts.push(original);
  const asked = parts.join("|");
  let video, result;
  const say = () => { if (!signal.aborted) update(orderTrailers(provider, video, result, language).filter(isTrailer)); };
  const checked = provider?.youtube && find ? trailerSearch(address => find(address, signal)).video(provider.youtube)
    .then(told => { video = told; say(); }, () => {}) : null;
  const known = kept()[asked];
  if (fresh(known)) result = known.result;
  else if (find) result = await sharedSearch(asked, film, language, key, find, signal);
  say();
  await checked;
}
async function fetchJSON(address, signal) {
  if (signal.aborted) return null;
  const job = new AbortController(), abort = () => job.abort(), timer = setTimeout(abort, 8000);
  signal.addEventListener("abort", abort, {once:true});
  try {
    const response = await fetch(address, { credentials: "omit", referrerPolicy: "no-referrer", signal: job.signal });
    return { status: response.status, data: response.ok ? await response.json() : null };
  } catch { return null; } finally {
    signal.removeEventListener("abort", abort);
    clearTimeout(timer);
  }
}
