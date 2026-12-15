// The Movie Database, asked only with the free key the user enters in Réglages › Apparence › Fiches:
// « pour la clé tmdb, on doit pouvoir la saisir dans options au pire » (David, 10/12). The key stays
// on the device, is never shown again in clear, never written to a journal, and nothing is asked
// without it. The rules of TMDBTrailers.swift: a video is kept when it plays inside the application
// (a key of YouTube, never an extracted stream), when it is a trailer or a teaser, and when it speaks
// the language of the interface or that of the title, never a third one.
import { comparable, matchByYear } from "./film-names.mjs";
import { mediaYear, rating, tmdbNumber } from "./metadata.mjs";

const api = "https://api.themoviedb.org/3/";
const pictures = "https://image.tmdb.org/t/p/";
const releaseYear = result => mediaYear(result.release_date) || mediaYear(result.first_air_date);

/** A key of the version 3 of the API: 32 hexadecimal digits. Anything else is not one. */
export function tmdbKey(value) {
  const key = typeof value === "string" ? value.trim() : "";
  return /^[0-9a-f]{32}$/i.test(key) ? key.toLowerCase() : null;
}
/** How the settings show a kept key: its last four digits only. */
export const maskedKey = key => key ? "•••• •••• " + key.slice(-4) : "";

function address(path, key, params) {
  const valid = tmdbKey(key);
  if (!valid) return null;
  const url = new URL(path, api);
  url.search = new URLSearchParams({ api_key: valid, ...params }).toString();
  return url.href;
}
/** The search of a title by its name, in its year when known. */
export function tmdbSearch(series, name, year, key, language) {
  if (!name || name.length > 200) return null;
  const params = { query: name, language, include_adult: "false" };
  if (year) params[series ? "first_air_date_year" : "year"] = String(year);
  return address(series ? "search/tv" : "search/movie", key, params);
}
/** The sheet of a title with its videos: the language of the interface, English, and none. */
export function tmdbDetails(series, id, key, language) {
  id = tmdbNumber(id);
  if (!id) return null;
  return address((series ? "tv/" : "movie/") + id, key,
    { language, append_to_response: "videos", include_video_language: [...new Set([language, "en"])].join(",") + ",null" });
}
/** Which answer of a search is the title: one of its names, and its year give or take one. Without a
    year, a name that two answers share is not enough: better no trailer than a false one. */
export function tmdbMatch(answer, names, year) {
  const wanted = new Set(names.map(comparable).filter(Boolean));
  const found = (Array.isArray(answer?.results) ? answer.results : []).filter(result =>
    (typeof result?.id === "string" || typeof result?.id === "number") && /^[1-9]\d{0,8}$/.test(result.id) &&
    [result.title, result.name, result.original_title, result.original_name].some(name => typeof name === "string" && wanted.has(comparable(name))));
  const match = matchByYear(found, year, releaseYear);
  return match ? String(match.id) : null;
}
/** The trailers of a sheet, the best first: the language of the interface, then that of the title,
    then a video that says none; a trailer before a teaser. */
export function tmdbTrailers(details, language) {
  const code = value => typeof value === "string" && /^[a-z]{2}$/i.test(value) ? value.toLowerCase() : undefined;
  const own = code(details?.original_language);
  const kept = [], seen = new Set();
  for (const video of Array.isArray(details?.videos?.results) ? details.videos.results : []) {
    if (video?.site !== "YouTube" || typeof video.key !== "string" || !/^[a-zA-Z0-9_-]{11}$/.test(video.key || "") || seen.has(video.key)) continue;
    if (video.iso_639_1 != null && typeof video.iso_639_1 !== "string") continue;
    const said = code(video.iso_639_1);
    let rank;
    if (said === language) rank = 0;
    else if (said && said === own) rank = 1;
    else if (!said) rank = 2;
    else continue;
    if (video.type === "Teaser") rank += 50;
    else if (video.type !== "Trailer") continue;
    seen.add(video.key);
    kept.push({ rank, youtube: video.key, speech: said ? { spoken: said } : {} });
  }
  return { language: own, found: kept.sort((a, b) => a.rank - b.rank).map(({ youtube, speech }) => ({ youtube, speech })) };
}
/** What TMDB says of a title, for what the provider left empty. */
export function tmdbFacts(details) {
  if (!details || typeof details !== "object") return {};
  const text = value => typeof value === "string" && value.trim() ? value.trim() : undefined;
  const picture = (path, size) => typeof path === "string" && /^\/[\w.-]+$/.test(path) ? pictures + size + path : undefined;
  const votes = typeof details.vote_count === "string" ? Number(details.vote_count) : details.vote_count;
  return Object.fromEntries(Object.entries({
    synopsis: text(details.overview),
    art: picture(details.poster_path, "w500"),
    backdrop: picture(details.backdrop_path, "w1280"),
    year: releaseYear(details),
    genre: Array.isArray(details.genres) ? details.genres.map(genre => text(genre?.name)).filter(Boolean).join(", ") || undefined : undefined,
    rating: Number.isSafeInteger(votes) && votes > 20 ? rating({ rating: details.vote_average }) : undefined,
  }).filter(([, value]) => value));
}
