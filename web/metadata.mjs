const videoID = /^[a-zA-Z0-9_-]{11}$/;

export function trailerRoute(value) {
  if (typeof value !== "string" || !value.trim()) return null;
  const raw = value.trim();
  if (videoID.test(raw)) return { youtube: raw };
  let url;
  try { url = new URL(raw); } catch { return null; }
  if (!["http:", "https:"].includes(url.protocol) || url.username || url.password) return null;
  const host = url.hostname;
  const watch = ["youtube.com", "www.youtube.com", "m.youtube.com", "music.youtube.com"].includes(host);
  const short = ["youtu.be", "www.youtu.be"].includes(host);
  const embed = ["youtube-nocookie.com", "www.youtube-nocookie.com"].includes(host);
  if (watch || short || embed) {
    if (url.port) return null;
    const parts = url.pathname.split("/").filter(Boolean);
    let id;
    if (short && parts.length === 1) id = parts[0];
    if (watch && url.pathname === "/watch" && url.searchParams.getAll("v").length === 1)
      id = url.searchParams.get("v");
    if (!short && parts.length === 2 &&
        (parts[0] === "embed" || (watch && ["v", "shorts", "live"].includes(parts[0])))) id = parts[1];
    return id && videoID.test(id) ? { youtube: id } : null;
  }
  return /\.(mp4|m3u8|mov|m4v|webm)(?:;[^/]*)?$/i.test(url.pathname) ? { url: url.href } : null;
}

export function preferredTrailer(info) {
  let youtube;
  for (const value of [info.trailer_url, info.trailer, info.movie_trailer, info.youtube_trailer, info.preview_url]) {
    const route = trailerRoute(value);
    if (route?.url) return route.url;
    if (route?.youtube) youtube ??= route.youtube;
  }
  return youtube;
}

const scalar = value => typeof value === "number" || typeof value === "string" ? String(value).trim() : "";
export function tmdbNumber(value) {
  const id = scalar(value);
  return /^[1-9]\d{0,8}$/.test(id) ? id : undefined;
}
export function mediaYear(value) {
  return /^[1-9]\d{3}(?!\d)/.exec(scalar(value))?.[0];
}
function releaseDay(value) {
  const day = /^[1-9]\d{3}-\d{2}-\d{2}(?!\d)/.exec(scalar(value))?.[0];
  if (!day) return;
  const date = new Date(day + "T00:00:00Z");
  return Number.isFinite(date.getTime()) && date.toISOString().startsWith(day) ? day : undefined;
}

export function filmMetadata(info) {
  if (!info || typeof info !== "object") return {};
  const text = (...xs) => {
    const x = xs.find(
      (v) => typeof v === "string" && v.trim() && v.trim().toLowerCase() !== "null",
    );
    return x?.trim();
  };
  const names = (v) =>
    Array.isArray(v)
      ? v
          .map((p) => text(typeof p === "string" ? p : p?.name))
          .filter(Boolean)
          .join(", ")
      : text(v);
  const actors = values => {
    if (!Array.isArray(values)) return text(values);
    const cast = [];
    for (const p of values) {
      const name = text(typeof p === "string" ? p : p?.name);
      if (!name) continue;
      cast.push(typeof p === "string" ? name : { name, role: text(p.character, p.role),
        photo: [p.portrait_url, p.profile_url, p.photo_url, p.image_url, p.photo, p.image, p.picture, p.profile_path]
          .find(url => typeof url === "string" && /^https?:\/\//i.test(url)) });
    }
    return cast.length ? cast : undefined;
  };
  const released = releaseDay(info.releasedate) || releaseDay(info.release_date) || releaseDay(info.releaseDate) || releaseDay(info.air_date);
  const fields = {
    trailer: preferredTrailer(info),
    originalTitle: text(info.o_name, info.original_name, info.original_title),
    tmdb: tmdbNumber(info.tmdb_id) || tmdbNumber(info.tmdb),
    synopsis: text(info.plot, info.description, info.overview),
    year: mediaYear(info.year) || mediaYear(released) || mediaYear(info.releasedate) ||
      mediaYear(info.release_date) || mediaYear(info.releaseDate) || mediaYear(info.air_date),
    released,
    duration: text(info.duration),
    genre: text(info.genre),
    country: text(info.country),
    technical: streamTechnical(info),
    director: names(info.director) || names(info.credits?.directors),
    producer: names(info.producer) || names(info.credits?.producers),
    cast: actors(info.credits?.cast) || actors(info.cast) || actors(info.actors),
    rating: rating(info),
    backdrop: text(
      Array.isArray(info.backdrop_path)
        ? info.backdrop_path.find(value => text(value))
        : info.backdrop_path,
    ),
  };
  return Object.fromEntries(Object.entries(fields).filter(([, v]) => Array.isArray(v) ? v.length : v));
}

/** The mark of a title out of ten, as the provider writes it (« 7.3 », 7.3, or out of five). */
export function rating(info) {
  const ten = Number(scalar(info?.rating).replace(",", "."));
  if (Number.isFinite(ten) && ten > 0 && ten <= 10) return String(Math.round(ten * 10) / 10);
  const five = Number(scalar(info?.rating_5based).replace(",", "."));
  return Number.isFinite(five) && five > 0 && five <= 5 ? String(Math.round(five * 20) / 10) : undefined;
}

/** What the provider says of the picture and the sound of a stream (`info.video`, `info.audio` of
    get_vod_info and of each episode): its definition, HDR, codec, sound format and channels, shown
    soberly in the sheet (« exploiter tout le flux niveau qualité image et son, dolby atmos etc »,
    David, 10/12). Nothing is guessed: a field the provider leaves out gives nothing. */
export function streamTechnical(info) {
  const count = value => {
    const n = Number(scalar(value));
    return Number.isSafeInteger(n) && n > 0 ? n : 0;
  };
  // Side data is normally a list of flat records. Avoid serializing arbitrary trees.
  const vision = /dovi|dolby vision/i;
  function hasVision(value, depth = 0) {
    if (typeof value === "string") return vision.test(value);
    if (!value || typeof value !== "object" || depth >= 4) return false;
    for (const key of Object.keys(value)) if (vision.test(key) || hasVision(value[key], depth + 1)) return true;
    return false;
  }
  const video = info?.video && typeof info.video === "object" ? info.video : {};
  const audio = info?.audio && typeof info.audio === "object" ? info.audio : {};
  const width = count(video.width), height = count(video.height);
  const definition = height >= 1600 || width >= 3200 ? "4K" : height >= 1000 || width >= 1800 ? "1080p"
    : height >= 700 || width >= 1200 ? "720p" : height > 0 ? "SD" : undefined;
  const transfer = scalar(video.color_transfer).toLowerCase();
  const range = transfer === "smpte2084" ? (hasVision(video.side_data_list) ? "Dolby Vision" : "HDR10")
    : transfer === "arib-std-b67" ? "HLG" : undefined;
  const codec = { __proto__: null, hevc: "HEVC", h265: "HEVC", h264: "H.264", avc: "H.264", av1: "AV1", vp9: "VP9", mpeg2video: "MPEG-2" }[scalar(video.codec_name).toLowerCase()];
  const named = scalar(audio.codec_name).toLowerCase();
  const atmos = /atmos|joc/i.test(scalar(audio.profile) + " " + scalar(audio.tags?.title));
  const sound = { __proto__: null, eac3: "Dolby Digital Plus", ac3: "Dolby Digital", truehd: "Dolby TrueHD", dts: "DTS", aac: "AAC", flac: "FLAC", opus: "Opus", mp3: "MP3" }[named];
  const channels = count(audio.channels);
  const layout = channels >= 8 ? "7.1" : channels >= 6 ? "5.1" : channels === 2 ? "2.0" : channels === 1 ? "1.0" : undefined;
  return [definition, range, codec, sound && (atmos && /^(eac3|truehd)$/.test(named) ? sound + " Atmos" : sound), layout].filter(Boolean);
}

/** The seasons a provider describes in get_series_info: name, summary, picture, date. */
export function seasonDetails(seasons, artwork = value => value) {
  const known = new Map();
  const ordinal = value => /^\d+$/.test(scalar(value)) && Number.isSafeInteger(+value) ? +value : undefined;
  for (const season of Array.isArray(seasons) ? seasons : []) {
    const number = ordinal(season?.season_number) ?? ordinal(season?.season);
    if (!Number.isInteger(number) || number < 0 || known.has(number)) continue;
    const text = value => typeof value === "string" && value.trim() && value.trim().toLowerCase() !== "null" ? value.trim() : undefined;
    const picture = text(season.cover_big) || text(season.cover);
    known.set(number, Object.fromEntries(Object.entries({
      name: text(season.name), synopsis: text(season.overview), art: picture && artwork(picture),
      released: releaseDay(season.air_date),
    }).filter(([, value]) => value)));
  }
  return known;
}

// Lot 4 point 5 (MISSION.md, 10/12, page side): the series sheet shows a season by its own name
// near its number (« Saison 2 — Livre Deux ») with its summary; a name that only repeats the
// number (« Saison 1 », « Season 01 », « S1 ») is never shown — the same rule as
// IPTVSeason.ownName on the Apple side. A name prefixed by its own label (« Saison 2 : Le
// début ») keeps what the label does not say.
const seasonWords = "saison|season|seizoen|staffel|stagione|temporada|temporada|sezon|series|serie|s";
const seasonLabel = new RegExp("^(?:" + seasonWords + ")(?=$|[\\s.#0-9])\\.?\\s*");
const seasonPrefix = new RegExp("^(?:" + seasonWords + ")\\.?\\s*\\d+\\s*(?:ieme|eme|[èe]re|er|[èe]me|e|th|st|nd|rd)?(?=$|[\\s.:;|–—-])\\s*[.:;|–—-]?\\s*", "i");
const seasonOrdinal = /(?:ieme|eme|ere|er|e|th|st|nd|rd)$/;
const seasonNumber = token =>
  /^\d/.test(token) ? /^\d+$/.test(token.replace(seasonOrdinal, "")) : /^[ivxlcdm]+$/.test(token);
export function ownSeasonName(name) {
  const text = typeof name === "string" ? name.trim().replace(/\s+/g, " ") : "";
  if (!text || text.length > 80) return undefined;
  const rest = text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase()
    .replace(seasonLabel, "").replace(/^#\s*/, "").replace(/^[^\p{L}\p{N}]+|[^\p{L}\p{N}]+$/gu, "");
  if (!rest || rest.split(" ").every(seasonNumber)) return undefined;
  return text.replace(seasonPrefix, "").trim() || undefined;
}

const portraitCache = new Map(), pendingPortraits = new WeakMap();
const personKey = name => name.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase().replace(/[^\p{L}\p{N}]/gu, "");

async function publicPortrait(name, signal) {
  if (typeof name !== "string" || name.length > 100 || /[\/@?=:#]/.test(name)) return;
  const key = personKey(name);
  if (!key || signal.aborted) return;
  if (portraitCache.has(key)) return portraitCache.get(key);
  // A sheet redraw shares its requests, but closing one sheet cannot cancel another.
  if (!pendingPortraits.has(signal)) pendingPortraits.set(signal, new Map());
  const pending = pendingPortraits.get(signal);
  if (!pending.has(key)) pending.set(key, fetchPortrait(name, key, signal).finally(() => pending.delete(key)));
  return pending.get(key);
}

async function fetchPortrait(name, key, signal) {
  const address = new URL("https://api.tvmaze.com/search/people");
  address.searchParams.set("q", name);
  const result = await fetch(address, {signal, credentials:"omit", referrerPolicy:"no-referrer"});
  if (!result.ok || signal.aborted) return;
  const hits = await result.json();
  if (signal.aborted || !Array.isArray(hits)) return;
  const exact = hits.filter(hit => typeof hit?.person?.name === "string" && personKey(hit.person.name) === key);
  const photo = exact.length === 1 ? exact[0].person.image?.medium : null;
  const url = photo && new URL(photo);
  const portrait = url?.origin === "https://static.tvmaze.com" ? url.href : null;
  if (portraitCache.size >= 2048) portraitCache.delete(portraitCache.keys().next().value);
  portraitCache.set(key, portrait);
  return portrait;
}

export function observeCastPortrait(slot, name, signal) {
  if (signal.aborted || typeof IntersectionObserver === "undefined") return;
  const observer = new IntersectionObserver(entries => {
    if (!entries.some(entry => entry.isIntersecting)) return;
    observer.disconnect();
    signal.removeEventListener("abort", stop);
    if (signal.aborted || !slot.isConnected) return;
    publicPortrait(name, signal).then(url => {
      if (!url || signal.aborted || !slot.isConnected) return;
      const image = new Image();
      image.alt = "";
      image.referrerPolicy = "no-referrer";
      const cancel = () => image.removeAttribute("src");
      const done = () => signal.removeEventListener("abort", cancel);
      signal.addEventListener("abort", cancel, { once: true });
      image.onerror = done;
      image.onload = () => {
        done();
        if (!slot.isConnected || signal.aborted) return;
        const credit = document.createElement("small");
        credit.textContent = "TVmaze";
        slot.append(image, credit);
      };
      image.src = url;
    }).catch(() => {});
  });
  const stop = () => observer.disconnect();
  observer.observe(slot);
  signal.addEventListener("abort", stop, {once:true});
}
