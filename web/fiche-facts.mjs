// Lot 2 — ce que le fournisseur laisse vide dans la fiche : le résumé dans la langue de
// l'interface (Wikipédia, par Wikidata), les images et résumés d'épisodes (TVmaze), et les faits
// TMDB avec la clé de l'utilisateur (MISSION.md, 10/12). Seulement ce qui manque, jamais ce que
// le fournisseur donne ; demandé à l'ouverture d'une fiche, une fois, avec cache sur l'appareil,
// jamais pour les tuiles d'une grille. Seuls le titre, l'année et les numéros publics du titre
// sortent de l'appareil.
import { comparable, matchByYear, readableName, words } from "./film-names.mjs";
import { tmdbDetails, tmdbFacts, tmdbKey, tmdbMatch, tmdbSearch } from "./tmdb.mjs";
import { filmOf, identifyFilm } from "./trailers.mjs";

// ---- Wikipédia, dans la langue de l'interface seulement : la règle la plus simple, dite dans
// Réglages › Apparence › Fiches — l'article de la langue de l'interface, et rien quand il n'existe
// pas ; pas d'anglais sur une interface française (MISSION.md, lot 2).
/** Le résumé d'un article, dans la langue de l'interface : l'API de résumé de ce wiki. */
export function summaryAddress(language, title) {
  const code = String(language || "").toLowerCase().split("-")[0];
  const article = String(title || "").trim();
  if (!/^[a-z]{2}$/.test(code) || article.length < 2 || article.length > 200) return null;
  return `https://${code}.wikipedia.org/api/rest_v1/page/summary/` + encodeURIComponent(article.replace(/ /g, "_"));
}
/** L'article de la langue de l'interface sur l'entité Wikidata, ou rien : le site de la langue
    exacte seulement, jamais un autre. */
export function sitelinkTitle(sitelinks, language) {
  const code = String(language || "").toLowerCase().split("-")[0];
  if (!/^[a-z]{2}$/.test(code)) return null;
  const title = sitelinks?.[code + "wiki"]?.title;
  return typeof title === "string" && title.trim().length >= 2 && title.length <= 200 ? title.trim() : null;
}
/** Le résumé d'une réponse de l'API : les pages « standard » seulement, jamais une homonymie,
    jamais un bout trop court pour être une histoire. */
export function synopsisFrom(answer, minimum = 80) {
  if (answer?.type !== "standard") return null;
  const extract = String(answer?.extract || "").trim();
  return extract.length >= minimum ? extract : null;
}

// ---- TVmaze : les épisodes d'une série. L'image sert dans toutes les langues ; le résumé, en
// anglais, seulement sur une interface anglaise (MISSION.md, lot 2).
const tvmaze = "https://api.tvmaze.com";
/** La série dont le numéro IMDb est celui que Wikidata a donné. */
export function lookupAddress(imdb) {
  return /^tt\d{6,9}$/.test(String(imdb || "")) ? `${tvmaze}/lookup/shows?imdb=${encodeURIComponent(imdb)}` : null;
}
/** La recherche d'une série par son nom, quand le numéro est inconnu ou que TVmaze ne le connaît
    pas — le cas réel de Game of Thrones, dont TVmaze a noté le numéro différemment (sonde du
    10/12/2026). */
export function searchAddress(name) {
  const asked = String(name || "").trim();
  return asked.length >= 2 && asked.length <= 200 ? `${tvmaze}/search/shows?q=` + encodeURIComponent(asked) : null;
}
/** Les épisodes d'une série. */
export function episodesAddress(id) {
  return (typeof id === "number" || typeof id === "string") && /^[1-9]\d{0,7}$/.test(id)
    ? `${tvmaze}/shows/${id}/episodes` : null;
}
/** La série de ce nom parmi les réponses d'une recherche : son nom, et son année give or take
    un — la même règle que TMDB, mieux pas d'épisodes que ceux d'une autre série. */
export function showFromSearch(answer, names, year) {
  const wanted = new Set(names.map(comparable).filter(Boolean));
  const shown = (Array.isArray(answer) ? answer : []).map(hit => hit?.show)
    .filter(show => typeof show?.name === "string" && episodesAddress(show.id));
  const named = shown.filter(show => wanted.has(comparable(show.name)));
  return matchByYear(named, year, show => show.premiered);
}
const withoutTags = text => String(text || "").replace(/<[^>]+>/g, " ").replace(/\s+/g, " ").trim();
const ordinal = value => typeof value === "number" || (typeof value === "string" && /^\d+$/.test(value))
  ? Number(value) : NaN;
/** Les épisodes tels que la fiche les lit : une image de TVmaze seulement, le résumé d'une
    interface anglaise seulement. */
export function episodeFacts(answer, language) {
  if (!Array.isArray(answer)) return [];
  const summaries = String(language || "").toLowerCase().split("-")[0] === "en";
  const kept = [];
  for (const episode of answer) {
    const season = ordinal(episode?.season), number = ordinal(episode?.number);
    if (!Number.isSafeInteger(season) || season < 0 || !Number.isSafeInteger(number) || number < 1) continue;
    const picture = [episode.image?.medium, episode.image?.original].find(url =>
      typeof url === "string" && /^https:\/\/static\.tvmaze\.com\//.test(url));
    if (!picture) continue;
    const synopsis = summaries && typeof episode.summary === "string" ? withoutTags(episode.summary) : "";
    kept.push({ season, number, image: picture, synopsis: synopsis || undefined,
      title: typeof episode?.name === "string" && episode.name.trim() ? episode.name.trim() : undefined });
  }
  return kept;
}
/** L'épisode de la série qui correspond à un épisode du fournisseur : sa saison et son numéro,
    puis son nom. */
const episodeIndexes = new WeakMap();
export function episodeOf(facts, episode) {
  if (!Array.isArray(facts) || !facts.length) return null;
  let index = episodeIndexes.get(facts);
  if (!index) {
    const byNumber = new Map(), byTitle = new Map();
    for (const fact of facts) {
      if (!fact) continue;
      const key = fact.season + ":" + fact.number;
      byNumber.set(key, byNumber.has(key) ? null : fact);
      const title = comparable(fact.title);
      if (title) byTitle.set(title, byTitle.has(title) ? null : fact);
    }
    index = { byNumber, byTitle };
    episodeIndexes.set(facts, index);
  }
  const season = ordinal(episode?.season ?? 1), number = ordinal(episode?.episode ?? episode?.number);
  const numbered = index.byNumber.get(season + ":" + number);
  if (numbered) return numbered;
  const named = index.byTitle.get(comparable(episode?.title));
  if (numbered === null && (named?.season !== season || named?.number !== number)) return null;
  return named || null;
}

// ---- TMDB, avec la clé de l'utilisateur seulement, comme les bandes-annonces : le numéro que le
// fournisseur ou Wikidata a donné, sinon le nom et l'année (MISSION.md, lot 2).
export function ficheFacts(fetched = fetchJSON, onFailure = () => {}) {
  const body = async address => {
    const answer = address && await fetched(address);
    return answer?.status === 200 ? answer.data : undefined;
  };
  async function synopsis(language, known) {
    const title = known && sitelinkTitle(known.sitelinks, language);
    const address = title && summaryAddress(language, title);
    return address ? synopsisFrom(await body(address)) : null;
  }
  async function fromTVmaze(film, titles, name, language, known) {
    let show = null;
    const lookup = known && lookupAddress(known.imdb);
    if (lookup) {
      const answer = await body(lookup);
      if (episodesAddress(answer?.id) && typeof answer.name === "string" && comparable(answer.name) === comparable(name)) show = answer;
    }
    if (!show) {
      const answer = await body(searchAddress(titles[0] || name));
      show = answer === undefined ? null : showFromSearch(answer, titles, film.year);
    }
    const address = show && episodesAddress(show.id);
    return address ? episodeFacts(await body(address), language) : [];
  }
  async function tmdb(film, titles, language, key, known) {
    if (!tmdbKey(key)) return {};
    let id = film.tmdb || (film.series ? known?.tmdbShow : known?.tmdbMovie);
    if (!id) id = tmdbMatch(await body(tmdbSearch(film.series, titles[0], film.year, key, language)), titles, film.year);
    const details = id && await body(tmdbDetails(film.series, id, key, language));
    return details ? tmdbFacts(details) : {};
  }
  /** Tout ce que la fiche peut combler de l'extérieur, en une ouverture : une seule question à
      Wikidata sert le résumé, les épisodes et le numéro TMDB. */
  async function fill(film, titles, name, language, key) {
    const known = await identifyFilm(fetched, film, name, language).catch(() => { onFailure(); return null; });
    const [story, facts, episodeList] = await Promise.all([
      synopsis(language, known),
      tmdb(film, titles, language, key, known?.film),
      film.series ? fromTVmaze(film, titles, name, language, known?.film) : [],
    ]);
    return { ...facts, synopsis: story || facts.synopsis, episodes: episodeList };
  }
  return { fill };
}

// ---- Le cache sur l'appareil : trente jours quand quelque chose a été trouvé, trois quand rien,
// trois cents titres gardés, comme les bandes-annonces (MISSION.md, lot 2).
const day = 86400000;
function kept() {
  try { return JSON.parse(localStorage.getItem("flux.web.fiche-facts")) || {}; } catch { return {}; }
}
function keep(key, entry) {
  const all = Object.entries(kept()).filter(([id, value]) => id !== key && Number.isFinite(value?.asked) && value.result)
    .sort((a, b) => b[1].asked - a[1].asked).slice(0, 299);
  all.unshift([key, entry]);
  // Large episode lists may reach the storage quota before the title count.
  for (;;) {
    try { localStorage.setItem("flux.web.fiche-facts", JSON.stringify(Object.fromEntries(all))); return; }
    catch (error) {
      if (error?.name !== "QuotaExceededError" || all.length <= 1) return;
      all.length = Math.ceil(all.length / 2);
    }
  }
}
const something = result => Boolean(result?.synopsis || result?.art || result?.backdrop || result?.episodes?.length);
const running = new Map();
/** Ce que la fiche d'un titre peut combler de l'extérieur : le résumé de la langue de
    l'interface, les épisodes d'une série, les faits TMDB avec la clé. Jamais pour une tuile. */
export async function followFacts(item, language, key, signal) {
  if (signal?.aborted) return null;
  const film = filmOf(item), name = readableName(film.name);
  if (!name) return null;
  const titles = [...new Set([name, film.originalTitle].filter(Boolean))];
  // Matching can ignore articles. A cache entry must keep the actual search names.
  const names = new Set([words(name).join(" "), words(readableName(film.originalTitle)).join(" ")]);
  names.delete("");
  if (!names.size) return null;
  const asked = [[...names].join("/"), film.year || "", film.tmdb || "", language, film.series ? "série" : "", tmdbKey(key) ? "tmdb" : ""].join("|");
  if (running.has(asked)) return readFacts(running.get(asked), signal);
  const known = kept()[asked], age = Date.now() - known?.asked;
  if (known?.result && age >= 0 && age < (something(known.result) ? 30 : 3) * day) return known.result;
  const job = {asked, controller: new AbortController(), readers: 0};
  let failed = false;
  const lookup = ficheFacts(async address => {
    const reply = await fetchJSON(address, job.controller.signal);
    if (!reply || (reply.status !== 200 && reply.status !== 404)) failed = true;
    if (reply?.status === 200) {
      // Some services return an error document under a successful HTTP status.
      const data = reply.data;
      // Readers can skip malformed hits, but an unreadable list is not
      // evidence that the film is absent for the next three days.
      if (Array.isArray(data?.search) &&
          data.search.some(hit => !hit || typeof hit !== "object" || Array.isArray(hit))) failed = true;
      if (!data || typeof data !== "object" || data.error || data.success === false ||
          (!Array.isArray(data) && !Object.keys(data).length)) {
        failed = true;
        return null;
      }
    }
    return reply;
  }, () => { failed = true; });
  job.result = lookup.fill(film, titles, name, language, key).then(facts => {
    if (!failed && !job.controller.signal.aborted) keep(asked, { asked: Date.now(), result: facts });
    return facts;
  }).catch(() => null).finally(() => {
    if (running.get(asked) === job) running.delete(asked);
  });
  running.set(asked, job);
  return readFacts(job, signal);
}

// Each sheet can leave independently. Drop the last request before aborting it so
// opening the same title immediately cannot join a cancelled lookup.
function readFacts(job, signal) {
  job.readers++;
  return new Promise(resolve => {
    let settled = false;
    function finish(value) {
      if (settled) return;
      settled = true;
      signal?.removeEventListener("abort", cancel);
      job.readers--;
      resolve(value);
    }
    function cancel() {
      finish(null);
      if (!job.readers && running.get(job.asked) === job) {
        running.delete(job.asked);
        job.controller.abort();
      }
    }
    if (signal?.aborted) { cancel(); return; }
    signal?.addEventListener("abort", cancel, {once: true});
    job.result.then(finish);
  });
}

async function fetchJSON(address, signal) {
  if (signal?.aborted) return null;
  const job = new AbortController(), abort = () => job.abort(), timer = setTimeout(abort, 8000);
  signal?.addEventListener("abort", abort, {once: true});
  try {
    const response = await fetch(address, { credentials: "omit", referrerPolicy: "no-referrer", signal: job.signal });
    return { status: response.status, data: response.ok ? await response.json() : null };
  } catch { return null; }
  finally {
    clearTimeout(timer);
    signal?.removeEventListener("abort", abort);
  }
}
