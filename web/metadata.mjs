/** On Windows, the application keeps the pictures it shows: they are asked of it (pictures.cjs). */
export function keptPicture(address) {
  return globalThis.dockWindows?.pictures ? new URL("/-/picture?u=" + encodeURIComponent(address), location.href).href : address;
}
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

export function filmMetadata(info) {
  const text = (...xs) => {
    const x = xs.find(
      (v) => typeof v === "string" && v.trim() && v.toLowerCase() !== "null",
    );
    return x?.trim();
  };
  const names = (v) =>
    Array.isArray(v)
      ? v
          .map((p) => (typeof p === "string" ? p : p?.name))
          .filter(Boolean)
          .join(", ")
      : text(v);
  const cast = info.credits?.cast || info.cast || info.actors;
  const number = text(String(info.tmdb_id ?? ""), String(info.tmdb ?? ""));
  const released = text(info.releasedate, info.release_date, info.releaseDate, info.air_date);
  const fields = {
    trailer: preferredTrailer(info),
    originalTitle: text(info.o_name, info.original_name, info.original_title),
    tmdb: /^[1-9]\d{0,8}$/.test(number || "") ? number : undefined,
    synopsis: text(info.plot, info.description, info.overview),
    year: text(String(info.year || ""), /^\d{4}/.exec(released || "")?.[0]),
    released: /^\d{4}-\d{2}-\d{2}/.test(released || "") ? released.slice(0, 10) : undefined,
    duration: text(info.duration),
    genre: text(info.genre),
    country: text(info.country),
    technical: streamTechnical(info),
    director: names(info.director || info.credits?.directors),
    producer: names(info.producer || info.credits?.producers),
    cast: Array.isArray(cast)
      ? cast.flatMap((p) =>
          typeof p === "string"
            ? [p]
            : typeof p?.name === "string"
              ? [{ name: p.name, role: text(p.character, p.role), photo: [p.portrait_url, p.profile_url, p.photo_url, p.image_url, p.photo, p.image, p.picture, p.profile_path].find(url => typeof url === "string" && /^https?:\/\//i.test(url)) }]
              : [],
        )
      : text(cast),
    rating: rating(info),
    backdrop: text(
      Array.isArray(info.backdrop_path)
        ? info.backdrop_path[0]
        : info.backdrop_path,
    ),
  };
  return Object.fromEntries(Object.entries(fields).filter(([, v]) => Array.isArray(v) ? v.length : v));
}

/** The mark of a title out of ten, as the provider writes it (« 7.3 », 7.3, or out of five). */
export function providerScore(info) {
  const match = /^\s*(\d+)(?:[.,](\d{0,3}))?/.exec(info?.rating ?? "");
  if (match) {
    const whole = Number(match[1]);
    const raw = match[2] == null && whole>10 ? whole*100 : whole*1000 + Number((match[2] || "").padEnd(3,"0"));
    if (raw>0 && raw<=10000) return raw;
  }
  const five = Number(String(info?.rating_5based ?? "").replace(",","."));
  return five>0 && five<=5 ? Math.round(five*2000) : undefined;
}

export function rating(info) {
  const ten = Number(String(info?.rating ?? "").replace(",", "."));
  if (Number.isFinite(ten) && ten > 0 && ten <= 10) return String(Math.round(ten * 10) / 10);
  const five = Number(info?.rating_5based);
  return Number.isFinite(five) && five > 0 && five <= 5 ? String(Math.round(five * 20) / 10) : undefined;
}

/** What the provider says of the picture and the sound of a stream (`info.video`, `info.audio` of
    get_vod_info and of each episode): its definition, HDR, codec, sound format and channels, shown
    soberly in the sheet (« exploiter tout le flux niveau qualité image et son, dolby atmos etc »,
    David, 10/12). Nothing is guessed: a field the provider leaves out gives nothing. */
export function streamTechnical(info) {
  const video = info?.video && typeof info.video === "object" ? info.video : {};
  const audio = info?.audio && typeof info.audio === "object" ? info.audio : {};
  const width = Number(video.width) || 0, height = Number(video.height) || 0;
  const definition = height >= 1600 || width >= 3200 ? "4K" : height >= 1000 || width >= 1800 ? "1080p"
    : height >= 700 || width >= 1200 ? "720p" : height > 0 ? "SD" : undefined;
  const transfer = String(video.color_transfer || "").toLowerCase();
  const range = transfer === "smpte2084" ? (/dovi|dolby vision/i.test(JSON.stringify(video.side_data_list || "")) ? "Dolby Vision" : "HDR10")
    : transfer === "arib-std-b67" ? "HLG" : undefined;
  const codec = { hevc: "HEVC", h265: "HEVC", h264: "H.264", avc: "H.264", av1: "AV1", vp9: "VP9", mpeg2video: "MPEG-2" }[String(video.codec_name || "").toLowerCase()];
  const named = String(audio.codec_name || "").toLowerCase();
  const atmos = /atmos|joc/i.test(String(audio.profile || "") + " " + String(audio.tags?.title || ""));
  const sound = { eac3: "Dolby Digital Plus", ac3: "Dolby Digital", truehd: "Dolby TrueHD", dts: "DTS", aac: "AAC", flac: "FLAC", opus: "Opus", mp3: "MP3" }[named];
  const channels = Number(audio.channels) || 0;
  const layout = channels >= 8 ? "7.1" : channels >= 6 ? "5.1" : channels === 2 ? "2.0" : channels === 1 ? "1.0" : undefined;
  return [definition, range, codec, sound && (atmos && /^(eac3|truehd)$/.test(named) ? sound + " Atmos" : sound), layout].filter(Boolean);
}

/** The seasons a provider describes in get_series_info: name, summary, picture, date. */
export function seasonDetails(seasons, artwork = value => value) {
  const known = new Map();
  for (const season of Array.isArray(seasons) ? seasons : []) {
    const number = Number(season?.season_number ?? season?.season);
    if (!Number.isInteger(number) || number < 0 || known.has(number)) continue;
    const text = value => typeof value === "string" && value.trim() && value.trim().toLowerCase() !== "null" ? value.trim() : undefined;
    const picture = text(season.cover_big) || text(season.cover);
    known.set(number, Object.fromEntries(Object.entries({
      name: text(season.name), synopsis: text(season.overview), art: picture && artwork(picture),
      released: /^\d{4}-\d{2}-\d{2}/.test(text(season.air_date) || "") ? season.air_date.trim().slice(0, 10) : undefined,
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
const seasonLabel = new RegExp("^(?:" + seasonWords + ")\\.?\\s*");
const seasonPrefix = new RegExp("^(?:" + seasonWords + ")\\.?\\s*\\d+\\s*(?:ieme|eme|[èe]re|er|[èe]me|e|th|st|nd|rd)?\\s*[.:;|–—-]?\\s*", "i");
const seasonOrdinal = /(?:ieme|eme|ere|er|e|th|st|nd|rd)$/;
const seasonNumber = token =>
  /^\d/.test(token) ? /^\d+$/.test(token.replace(seasonOrdinal, "")) : /^[ivxlcdm]+$/.test(token);
export function ownSeasonName(name) {
  const text = typeof name === "string" ? name.trim().replace(/\s+/g, " ") : "";
  if (!text || text.length > 80) return undefined;
  const rest = text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase()
    .replace(seasonLabel, "").replace(/^#\s*/, "").replace(/^\W+|\W+$/g, "");
  if (!rest || rest.split(" ").every(seasonNumber)) return undefined;
  return text.replace(seasonPrefix, "").trim() || undefined;
}

const portraitCache = new Map();
const personKey = name => name.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase().replace(/[^\p{L}\p{N}]/gu, "");

async function publicPortrait(name, signal) {
  const key = personKey(name);
  if (!key || name.length > 100 || /[\/@?=:#]/.test(name)) return;
  if (portraitCache.has(key)) return portraitCache.get(key);
  const address = new URL("https://api.tvmaze.com/search/people");
  address.searchParams.set("q", name);
  const result = await fetch(address, {signal, credentials:"omit", referrerPolicy:"no-referrer"});
  if (!result.ok) return;
  const exact = (await result.json()).filter(hit => personKey(hit.person.name) === key);
  const photo = exact.length === 1 ? exact[0].person.image?.medium : null;
  const url = photo && new URL(photo);
  const portrait = url?.origin === "https://static.tvmaze.com" ? url.href : null;
  if (portraitCache.size >= 2048) portraitCache.clear();
  portraitCache.set(key, portrait);
  return portrait;
}

export function observeCastPortrait(slot, name, signal) {
  const observer = new IntersectionObserver(entries => {
    if (!entries.some(entry => entry.isIntersecting)) return;
    observer.disconnect();
    signal.removeEventListener("abort", stop);
    publicPortrait(name, signal).then(url => {
      if (!url || signal.aborted || !slot.isConnected) return;
      const image = new Image();
      image.alt = "";
      image.referrerPolicy = "no-referrer";
      image.onload = () => {
        if (!slot.isConnected || signal.aborted) return;
        const credit = document.createElement("small");
        credit.textContent = "TVmaze";
        slot.append(image, credit);
      };
      image.src = keptPicture(url);
    }).catch(() => {});
  });
  const stop = () => observer.disconnect();
  observer.observe(slot);
  signal.addEventListener("abort", stop, {once:true});
}
