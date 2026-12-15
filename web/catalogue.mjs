import { t as uiText } from "./interface-language.mjs";
import { durationMinutes } from "./catalog-discovery.mjs";
import { filmMetadata, mediaYear, preferredTrailer, rating, seasonDetails, tmdbNumber } from "./metadata.mjs";

// Xtream normally sends epoch seconds. Some panels already send milliseconds.
function timestamp(value) {
  if (typeof value !== "string" && typeof value !== "number") return NaN;
  const stamp = Number(value);
  if (!(stamp > 0 && stamp < 1e13)) return NaN;
  return stamp < 1e11 ? stamp * 1000 : stamp;
}

/** What is kept of a subscription: no name and no password, only its end, its screens, a trial. */
export function accountOf(value) {
  const expires = Number(value?.expires), connections = Number(value?.connections);
  return Object.fromEntries(Object.entries({
    expires: Number.isFinite(expires) && expires > 946684800000 && expires < 1e13 ? expires : undefined,
    connections: Number.isInteger(connections) && connections > 0 && connections < 1000 ? connections : undefined,
    trial: value?.trial === true || undefined,
  }).filter(([, kept]) => kept !== undefined));
}

/** Every provider request originates in the visitor's browser. */
function address(value, base) {
  if (typeof value !== "string" || !value.trim()) return null;
  try {
    const url = new URL(value.trim(), base);
    return ["http:", "https:"].includes(url.protocol) ? url : null;
  } catch {
    return null;
  }
}

// The Android application grants one provider origin. An image the provider points at on another
// http origin (a channel's logo, a film's poster) cannot be reached from its https page, so it is
// asked of the application's image relay; an https image needs no relay and stays as it is, and
// off Android nothing is routed. Trailers keep their own rule: they are videos, never images.
const IMAGE_RELAY = "/__flux-image/";
export function artworkURL(value, base, transportOrigin) {
  const url = address(value, base);
  if (!url) return "";
  if (!transportOrigin) return url.href;
  const routed = new URL(transportOrigin);
  if (url.origin !== new URL(String(base)).origin) {
    if (url.protocol !== "http:") return url.href;
    routed.pathname = IMAGE_RELAY + encodeURIComponent(url.href);
    return routed.href;
  }
  routed.pathname = url.pathname;
  routed.search = url.search;
  routed.hash = url.hash;
  return routed.href;
}

// Catalogue IDs survive a refresh without storing playable URLs in browser preferences.
function m3uID(value) {
  let a = 0x811c9dc5,
    b = 5381;
  for (let i = 0; i < value.length; i++) {
    const n = value.charCodeAt(i);
    a = Math.imul(a ^ n, 0x01000193);
    b = Math.imul(b, 33) ^ n;
  }
  return "m3u-" + (a >>> 0).toString(36) + "-" + (b >>> 0).toString(36);
}

function entryInfo(line) {
  // Only a quote at the start of an attribute value can protect a comma.
  const attrs = Object.create(null);
  const fields = /,|(?:^|\s)([\w-]+)\s*=\s*(?:"((?:[^"\\]|\\.)*)"|'((?:[^'\\]|\\.)*)'|([^\s,]+))/g;
  let match, comma = -1;
  while ((match = fields.exec(line))) {
    if (match[0] === ",") { comma = match.index; break; }
    const value = match[2] ?? match[3];
    attrs[match[1].toLowerCase()] = value === undefined ? match[4] : value.replace(/\\(["'\\])/g, "$1");
  }
  return {
    attrs,
    title: (comma < 0 ? "" : line.slice(comma + 1)).trim() || attrs["tvg-name"],
  };
}
function mediaKind(attrs, url) {
  const path = url.pathname;
  const explicit = (
    attrs["media-type"] ||
    attrs["tvg-type"] ||
    attrs.type ||
    attrs.kind ||
    attrs["tvg-kind"] ||
    url.searchParams.get("type") ||
    url.searchParams.get("kind") ||
    ""
  ).toLowerCase();
  if (["live", "tv", "channel", "radio"].includes(explicit)) return "live";
  if (["series", "serie", "tvshow", "episode"].includes(explicit))
    return "series";
  if (["movie", "vod", "film", "video"].includes(explicit)) return "movie";
  if (/\/series\//i.test(path)) return "series";
  if (/\/live\//i.test(path)) return "live";
  return /\/movie\/|\.(mp4|mkv|avi|m4v|webm|mov)$/i.test(path)
    ? "movie"
    : "live";
}
/** What the header of a list says of the replay of its channels, where the entry says nothing of
 *  it (the same rule as `completeReplay` of M3UParser.swift). */
function completeReplay(attrs, header) {
  if (attrs.catchup == null && attrs["catchup-source"] == null && attrs.timeshift == null)
    for (const name of ["catchup", "catchup-source", "timeshift"]) { if (header[name] != null) attrs[name] = header[name]; }
  else if (attrs["catchup-source"] == null && attrs.catchup != null && attrs.catchup.toLowerCase() === header.catchup?.toLowerCase()
    && header["catchup-source"] != null) attrs["catchup-source"] = header["catchup-source"];
  if (attrs["catchup-days"] == null && (attrs.timeshift == null || attrs.timeshift === header.timeshift) && header["catchup-days"] != null)
    attrs["catchup-days"] = header["catchup-days"];
  if (attrs["catchup-correction"] == null && header["catchup-correction"] != null) attrs["catchup-correction"] = header["catchup-correction"];
}
function* playlistRows(text, base, transportOrigin, counts) {
  if (typeof text !== "string") throw new Error(uiText("Format M3U invalide."));
  if (/^\s*</.test(text))
    throw new Error(uiText("Cette adresse renvoie une page web."));
  const rows = [],
    seen = new Set();
  let current = null,
    group = "",
    header = {};
  const lines = /[^\r\n]+/g;
  let match, index = 0;
  while ((match = lines.exec(text))) {
    if (++index % 1024 === 0) yield;
    const line = match[0].trim();
    if (/^#EXT-X-(TARGETDURATION|STREAM-INF|MEDIA-SEQUENCE):/i.test(line))
      throw Object.assign(new Error(uiText("Ce fichier est un flux HLS.")), { hls: true });
    if (!line) continue;
    if (/^#EXTINF:/i.test(line)) {
      current = entryInfo(line);
      // The category may stand on a line of its own, above the entry or under it.
      current.group = group;
      group = "";
      continue;
    }
    // What the first line says of the replay of all the channels.
    if (!rows.length && !current && /^#EXTM3U\s/i.test(line)) {
      header = entryInfo(line + ",").attrs;
      continue;
    }
    if (/^#EXTGRP:/i.test(line)) {
      group = line.slice(8).trim();
      continue;
    }
    if (line.startsWith("#")) continue;
    if (
      !current &&
      !/^https?:\/\//i.test(line) &&
      !(base && line.startsWith("/"))
    )
      continue;
    const url = address(line, base),
      attrs = current?.attrs || {},
      title = current?.title,
      category = attrs["group-title"]?.trim() || group || current?.group;
    current = null;
    group = "";
    if (!url || seen.has(url.href)) continue;
    seen.add(url.href);
    const row = {
      id: m3uID(url.href),
      kind: mediaKind(attrs, url),
      title:
        title || url.pathname.split("/").filter(Boolean).at(-1) || "Chaîne",
      group: category || "",
      art: artworkURL(attrs["tvg-logo"], base, transportOrigin),
      url: url.href,
    };
    // The number of a channel and the days it can be watched again, when the list gives them
    // (« ne laisse rien passer », David, 10/12).
    const number = Number(attrs["tvg-chno"] ?? attrs["channel-number"]);
    if (row.kind === "live" && Number.isInteger(number) && number > 0 && number < 100000) row.number = number;
    completeReplay(attrs, header);
    const days = Number(attrs["catchup-days"] ?? attrs["timeshift"]);
    if (row.kind === "live" && (attrs.catchup || attrs["catchup-source"] || attrs.timeshift) && days > 0) row.catchup = Math.min(days, 90);
    if (row.catchup) {
      // The days alone, timeshift="3", are the old way to write « shift ».
      const mode=(attrs.catchup || (!attrs["catchup-source"] && attrs.timeshift ? "shift" : "default")).toLowerCase(), hours=Number(attrs["catchup-correction"] ?? 0);
      const template=attrs["catchup-source"] || (mode==="shift" ? "?utc={utc}&lutc={lutc}" : "");
      if (Number.isFinite(hours) && Math.abs(hours)<=24 && (mode==="xc" || (["default","append","shift"].includes(mode) && template))) {
        row.archive={mode,days:Math.floor(row.catchup),zone:attrs["catchup-timezone"] || attrs["tvg-timezone"],correctionSeconds:Math.round(hours*3600),...(template ? {template} : {})};
      }
    }
    // The guide identifier of a channel (« TF1.fr »), when the list gives it: the logo of a
    // channel without a picture can then be computed from it (channel-logo.mjs, 10/12).
    const guide = typeof attrs["tvg-id"] === "string" ? attrs["tvg-id"].trim().slice(0, 80) : "";
    if (row.kind === "live" && guide) row.guide = guide;
    rows.push(row);
    if (counts) counts[row.kind]++;
  }
  return { items: rows, incomplete: !!current };
}

export function parseM3U(text, base) {
  const run = playlistRows(text, base);
  for (;;) {
    const step = run.next();
    if (step.done) return step.value.items;
  }
}

// Yield to input without accumulating the nested timer delay of older WebViews.
async function pauseList(signal) {
  if (globalThis.scheduler?.yield) await globalThis.scheduler.yield();
  else if (typeof window !== "undefined" && globalThis.MessageChannel) {
    await new Promise(resolve => {
      const { port1, port2 } = new MessageChannel();
      port1.onmessage = () => { port1.close(); port2.close(); resolve(); };
      port2.postMessage(null);
    });
  } else await new Promise(resolve => setTimeout(resolve, 0));
  checkAbort(signal);
}

export async function readM3U(text, base, transportOrigin, signal) {
  const counts = { live: 0, movie: 0, series: 0 };
  const run = playlistRows(text, base, transportOrigin, counts);
  checkAbort(signal);
  for (;;) {
    const step = run.next();
    if (step.done) return { ...step.value, counts };
    await pauseList(signal);
  }
}

const catalogTypes = [
  {
    kind: "live",
    categories: "get_live_categories",
    streams: "get_live_streams",
    path: "live",
    ext: "m3u8",
  },
  {
    kind: "movie",
    categories: "get_vod_categories",
    streams: "get_vod_streams",
    path: "movie",
    ext: "mp4",
  },
  {
    kind: "series",
    categories: "get_series_categories",
    streams: "get_series",
  },
];
function providerRows(data) {
  if (Array.isArray(data)) return data;
  if (
    !data ||
    typeof data !== "object" ||
    data.error ||
    data.message ||
    (data.code && Number(data.code) !== 0)
  )
    throw new Error(uiText("Catalogue Xtream invalide."));
  for (const key of ["data", "categories", "streams", "series", "episodes"]) {
    if (Array.isArray(data[key])) return data[key];
  }
  const values = Object.values(data);
  if (values.length && values.every((v) => v && typeof v === "object" && !Array.isArray(v)))
    return values;
  throw new Error(uiText("Catalogue Xtream invalide."));
}

function providerID(value) {
  if (typeof value === "number" && Number.isSafeInteger(value) && value >= 0)
    return String(value);
  if (typeof value === "string") value = value.trim();
  return typeof value === "string" && /^[a-z\d_-]+$/i.test(value)
    ? value
    : null;
}
function extension(value, fallback) {
  return typeof value === "string" && /^[a-z0-9]{1,7}$/i.test(value)
    ? value
    : fallback;
}
function listText(value, limit) {
  if (typeof value !== "string") return "";
  const text = value.trim();
  return /^null$/i.test(text) ? "" : text.slice(0, limit);
}
function checkAbort(signal) {
  if (signal?.aborted) throw signal.reason || new DOMException("Aborted", "AbortError");
}

function retryDelay(signal) {
  checkAbort(signal);
  return new Promise((resolve, reject) => {
    const cancel = () => { clearTimeout(timer); reject(signal.reason || new DOMException("Aborted", "AbortError")); };
    const timer = setTimeout(() => { signal.removeEventListener("abort", cancel); resolve(); }, 500);
    signal.addEventListener("abort", cancel, { once: true });
  });
}

// `kept` is the list as it was read the last time ({ items, account }): nothing is then asked
// of the provider until a film or a series is opened. `report` is told how far a list has come,
// with the events of list-loading.mjs.
export async function loadXtream(
  { server, username, password, tvFormat = "m3u8", transportOrigin, androidMedia = false },
  signal, report, kept, shown,
) {
  checkAbort(signal);
  const base = address(server);
  if (!base || !username || !password || base.username || base.password)
    throw new Error(uiText("Adresse ou identifiants Xtream invalides."));
  base.search = "";
  base.hash = "";
  base.pathname =
    base.pathname
      .replace(/\/(player_api|get)\.php\/?$/i, "")
      .replace(/\/+$/, "") + "/";
  // The Android HTTP transport grants one provider origin. Preserve encoded paths and query strings.
  function transport(url) {
    if (!transportOrigin || !url || url.origin !== base.origin) return url;
    const routed = new URL(transportOrigin);
    routed.pathname = url.pathname;
    routed.search = url.search;
    routed.hash = url.hash;
    return routed;
  }
  function artwork(value) {
    return artworkURL(value, base, transportOrigin);
  }
  function routeTrailer(value) {
    if (!transportOrigin || !value?.startsWith("http://")) return value;
    const routed = transport(address(value, base));
    return routed ? routed.href : "";
  }
  const auth = new URLSearchParams({ username, password });
  async function request(action, params = {}, activeSignal = signal) {
    checkAbort(activeSignal);
    const url = new URL("player_api.php", base);
    url.search = new URLSearchParams(auth).toString();
    if (action) url.searchParams.set("action", action);
    for (const [key, value] of Object.entries(params))
      url.searchParams.set(key, value);
    let response;
    try {
      response = await fetch(transport(url), {
        redirect: "error",
        signal: activeSignal,
        credentials: "omit",
        cache: "no-store",
        referrerPolicy: "no-referrer",
      });
    } catch {
      if (activeSignal?.aborted) throw activeSignal.reason || new DOMException("Aborted", "AbortError");
      // From an HTTPS page the browser refuses an HTTP provider: say so, and name the
      // applications of the devices rather than an address to check (David, 5/12). The
      // Android application reaches its HTTP provider by its own transport: not this case.
      if (base.protocol === "http:" && location.protocol === "https:" && !transportOrigin)
        throw new Error(
          "Le navigateur du site interdit le http : pour un fournisseur uniquement HTTP, passez par une application de l’appareil (Android TV, Apple TV, Mac, Windows, Linux), ou ouvrez Dock IPTV via WireGuard.",
        );
      const protocol = base.protocol === "https:" ? "HTTPS" : "HTTP";
      throw new Error(
        `Impossible de joindre le fournisseur en ${protocol}. Vérifiez l’adresse et l’autorisation d’accès depuis Dock IPTV.`,
      );
    }
    checkAbort(activeSignal);
    if (!response.ok || response.status === 206) {
      response.body?.cancel?.().catch(() => {});
      // `refused` marks an account its provider turns away: no other way in is tried with it.
      if (!action && [401, 403, 511].includes(response.status))
        throw Object.assign(new Error(
          `Le fournisseur a refusé l’accès (HTTP ${response.status}). Vérifiez vos identifiants et l’état de votre abonnement.`,
        ), { refused: true });
      throw new Error(
        `Le fournisseur a renvoyé une erreur HTTP ${response.status}.`,
      );
    }
    try {
      const data = await response.json();
      checkAbort(activeSignal);
      return data;
    } catch {
      if (activeSignal?.aborted) throw activeSignal.reason || new DOMException("Aborted", "AbortError");
      throw new Error(uiText("Le serveur a renvoyé une réponse Xtream illisible."));
    }
  }
  const seriesIDs = new Map();
  const seriesAnswers = new Map(), pendingDetails = new Map();
  const episodeBudget = 10000;
  let cachedEpisodes = 0;
  function dropSeries(id) {
    cachedEpisodes -= seriesAnswers.get(id).count;
    seriesAnswers.delete(id);
  }
  function rememberSeries(id, data, groups) {
    let count = 0;
    for (const key in groups) {
      if (!Object.hasOwn(groups, key)) continue;
      const records = groups[key];
      if (Array.isArray(records)) count += records.length;
      else if (records && typeof records === "object" &&
          records.id == null && records.episode_id == null && records.stream_id == null) {
        for (const name in records) if (Object.hasOwn(records, name) && ++count >= episodeBudget) break;
      } else count++;
      if (count >= episodeBudget) break;
    }
    if (!count) return;
    // Keep a single oversized series for the sheet immediately following its episodes.
    while (seriesAnswers.size && (seriesAnswers.size >= 30 || cachedEpisodes + count > episodeBudget))
      dropSeries(seriesAnswers.keys().next().value);
    seriesAnswers.set(id, { data, count });
    cachedEpisodes += count;
  }
  const movies = new Map(), channels = new Map();
  const endpoints = [base], prefixes = new Map();
  // The subscription as the provider tells it at sign-in, kept with the list: until when, and
  // how many screens at once (Réglages › Sources).
  let subscription = {}, providerClock;
  function setTimeZone(zone) {
    if (typeof zone !== "string" || !zone || zone.length > 100) return;
    try {
      providerClock = new Intl.DateTimeFormat("en-GB", { timeZone: zone, year: "numeric", month: "2-digit",
        day: "2-digit", hour: "2-digit", minute: "2-digit", second: "2-digit", hourCycle: "h23" });
      subscription.timezone = zone;
    } catch {}
  }
  async function indexTitles(items) {
    for (let at = 0; at < items.length; at++) {
      if (at && at % 4096 === 0) await pauseList(signal);
      const item = items[at];
      if (item.kind === "series") seriesIDs.set(item.id, item.id.slice("series-".length));
      else if (item.kind === "movie") movies.set(item.id, item);
      else if (item.kind === "live" && item.streamId) channels.set(item.id, item.streamId);
    }
  }
  if (kept) {
    subscription = accountOf(kept.account);
    setTimeZone(kept.account?.timezone);
    // The other door of the provider, as it said it the day the list was read.
    for (const href of kept.account?.endpoints || []) {
      const endpoint = address(href);
      if (endpoint && !endpoint.username && !endpoint.password && endpoint.protocol === base.protocol &&
          endpoint.hostname === base.hostname && endpoint.pathname === base.pathname && !endpoint.search && !endpoint.hash &&
          !endpoints.some(known => known.origin === endpoint.origin)) endpoints.push(endpoint);
    }
    await indexTitles(kept.items);
    return catalogue(kept.items);
  }
  const info = await request();
  if (
    !info?.user_info ||
    ![true, 1, "1"].includes(info.user_info.auth) ||
    /^(disabled|banned|expired|inactive)$/i.test(info.user_info.status || "")
  )
    throw Object.assign(new Error(uiText("Le fournisseur a refusé cette connexion.")), { refused: true });
  subscription = accountOf({ expires: timestamp(info.user_info.exp_date), connections: Number(info.user_info.max_connections),
    trial: [true, 1, "1"].includes(info.user_info.is_trial) });
  setTimeZone(info.server_info?.timezone);
  const advertised = info.user_info.allowed_output_formats;
  const formats = Array.isArray(advertised)
    ? advertised.map((value) =>
        String(value).trim().toLowerCase().replace(/^hls$/, "m3u8").replace(/^mpegts$/, "ts"),
      )
    : [];
  const preferred = tvFormat === "ts" ? "ts" : "m3u8";
  const other = preferred === "ts" ? "m3u8" : "ts";
  const liveFormats = [preferred, other].filter(
    (format) => !formats.length || formats.includes(format),
  );
  const port = String(info.server_info?.https_port || "");
  if (base.protocol === "https:" && /^\d{1,5}$/.test(port) && +port > 0 && +port <= 65535 &&
      String(info.server_info.url || "").toLowerCase() === base.hostname) {
    const endpoint = new URL(base);
    endpoint.port = port;
    if (endpoint.origin !== base.origin) endpoints.push(endpoint);
  }
  function mediaURLs(path, id, ext) {
    if (!prefixes.has(path)) {
      const directory = [path, username, password].map(encodeURIComponent).join("/") + "/";
      prefixes.set(path, endpoints.map(endpoint => transport(new URL(directory, endpoint)).href));
    }
    // Both the ID and extension have already been restricted to path-safe characters.
    return prefixes.get(path).map(prefix => prefix + id + "." + ext);
  }
  function directURL(value) {
    const url = address(value, base);
    if (!url || url.username || url.password) return null;
    if (!androidMedia && base.protocol === "https:" && url.protocol === "http:" && url.host === base.host)
      url.protocol = "https:";
    if (!androidMedia && (base.protocol === "https:" || transportOrigin) && url.protocol === "http:" && url.origin !== base.origin) return null;
    return transport(url).href;
  }
  function playback(candidates) {
    const [url, ...alternatives] = new Set(candidates.filter(Boolean));
    return { url, alternatives };
  }
  function vodPlayback(path, id, record, previous) {
    const ext = extension(record.container_extension, null);
    const direct = directURL(record.direct_source);
    const candidates = ext ? mediaURLs(path, id, ext) : [];
    candidates.push(direct);
    if (previous) candidates.push(previous.url, ...previous.alternatives);
    else if (!ext) candidates.push(...mediaURLs(path, id, "mp4"), ...mediaURLs(path, id, "mkv"));
    return playback(candidates);
  }
  async function loadType(type) {
    // « ils sont ou les pays ? » (5/12) : une liste de catégories que le fournisseur refuse
    // prend tous les pays de la liste sans un son, et une liste gardée sur l'appareil ne la
    // redemanderait jamais. Elle est demandée deux fois ; si elle échoue encore, la partie en
    // est avisée et le catalogue est partiel : il est montré, et redemandé à l'ouverture
    // suivante.
    let degraded = false;
    checkAbort(signal);
    const job = new AbortController(), cancel = () => job.abort();
    signal?.addEventListener("abort", cancel, { once: true });
    const read = action => request(action, {}, job.signal).then(providerRows);
    async function askedCategories() {
      try { return await read(type.categories); }
      catch { await retryDelay(job.signal); }
      try { return await read(type.categories); }
      catch { checkAbort(job.signal); degraded = true; return []; }
    }
    let categories, streams;
    try {
      [categories, streams] = await Promise.all([askedCategories(), read(type.streams)]);
    } catch (error) {
      cancel();
      throw error;
    } finally { signal?.removeEventListener("abort", cancel); }
    checkAbort(signal);
    const groups = new Map();
    for (const category of categories) {
      const id = category?.category_id ?? category?.id;
      if (id != null && id !== "") groups.set(String(id), category);
    }
    const missingGroups = new Set();
    let grouped = false;
    const rows = [],
      seen = new Set();
    for (let at = 0; at < streams.length; at++) {
      if (at && at % 512 === 0) await pauseList(signal);
      const stream = streams[at];
      const title = typeof stream?.name === "string" && stream.name.trim() ||
        typeof stream?.title === "string" && stream.title.trim();
      if (!title) continue;
      const id = providerID(type.kind === "series" ? stream.series_id : stream.stream_id) || providerID(stream.id);
      if (!id || seen.has(id)) continue;
      const categoryID = stream.category_id ?? stream.category;
      const category = categoryID == null ? undefined : groups.get(String(categoryID));
      const group = [category?.category_name, category?.name, stream.category_name]
        .find(value => typeof value === "string" && value.trim()) || "";
      if (group) grouped = true;
      else if (shown?.length && categoryID != null && categoryID !== "") missingGroups.add(type.kind + "-" + id);
      const item = {
        id: type.kind + "-" + id,
        kind: type.kind,
        title,
        group,
        art: artwork(stream.stream_icon || stream.cover || stream.logo || category?.category_icon || category?.icon),
      };
      // What the list itself says of a title, small enough to be kept with it (« recupere le max
      // d'informations depuis le flux iptv, ne laisse rien passer », David, 10/12): when it came,
      // its mark, the number of a channel and the days it can be watched again, and for a series
      // its trailer and its number at TMDB.
      const added = timestamp(stream.added) || timestamp(stream.last_modified);
      if (added > 946684800000) item.added = added;
      const mark = rating(stream);
      if (mark) item.rating = mark;
      if (type.kind === "live") {
        const number = Number(stream.num);
        if (Number.isInteger(number) && number > 0 && number < 100000) item.number = number;
        const days = Number(stream.tv_archive_duration);
        if ([true,1,"1"].includes(stream.tv_archive) && days>=1) {
          item.catchup=Math.min(Math.floor(days),90);
          item.archive={mode:"xc",days:item.catchup,liveURL:mediaURLs("live",id,"ts")[0],zone:info.server_info?.timezone};
        }
        // The guide identifier of the channel, when the panel gives one: it serves the logo of a
        // channel without a picture (channel-logo.mjs, 10/12), never an address of the provider.
        const guide = typeof stream.epg_channel_id === "string" ? stream.epg_channel_id.trim().slice(0, 80) : "";
        if (guide) item.guide = guide;
      }
      // The number at TMDB, of a film too: it brings its versions together, and finds its trailer.
      if (type.kind !== "live") {
        const tmdb = tmdbNumber(stream.tmdb) || tmdbNumber(stream.tmdb_id);
        if (tmdb) item.tmdb = tmdb;
        // Search the list itself without fetching sheets or changing the work key.
        const genre = listText(stream.genre, 80);
        if (genre) item.genre = genre;
        const cast = listText(stream.cast, 256) || listText(stream.actors, 256);
        const director = listText(stream.director, 128);
        if (cast || director) item.people = (cast + " " + director).trim();
        const seconds = stream.duration_secs;
        const minutes = durationMinutes(stream.duration) ??
          ((typeof seconds === "number" || typeof seconds === "string") && /^\d+$/.test(seconds) ? Math.floor(seconds / 60) : 0);
        if (minutes > 0 && minutes <= 1440) item.minutes = minutes;
      }
      if (type.kind === "series") {
        const trailer = routeTrailer(preferredTrailer(stream));
        if (trailer) item.trailer = trailer;
      }
      else {
        if (type.kind === "live") {
          const candidates = [];
          if (liveFormats.length) candidates.push(...mediaURLs(type.path, id, liveFormats[0]));
          candidates.push(directURL(stream.direct_source));
          if (liveFormats.length > 1) candidates.push(...mediaURLs(type.path, id, liveFormats[1]));
          Object.assign(item, playback(candidates));
          if (!item.url) continue;
        } else {
          Object.assign(item, vodPlayback(type.path, id, stream));
          item.trailer = routeTrailer(preferredTrailer(stream));
        }
        item.streamId = id;
      }
      const year = mediaYear(stream.year) || mediaYear(stream.releaseDate) || mediaYear(stream.release_date);
      if (year) item.year = year;
      if (typeof stream.plot === "string") item.synopsis = stream.plot;
      seen.add(id);
      rows.push(item);
    }
    // A nonempty reply without a usable row is not a deletion.
    if (streams.length && !rows.length) degraded = true;
    // A partial category table can also expose titles from a hidden group.
    if (missingGroups.size && shown.some(item => item.kind === type.kind && item.group &&
        (!grouped || missingGroups.has(item.id)))) degraded = true;
    return { rows, degraded };
  }
  const tell = event => { if (!signal?.aborted) report?.(event); };
  tell({ type: "signed" });
  const outcomes = await Promise.allSettled(catalogTypes.map(type => {
    tell({ type: "part", kind: type.kind, state: "loading" });
    return loadType(type).then(part => {
      tell({ type: "part", kind: type.kind, state: "done", count: part.rows.length });
      if (part.degraded) tell({ type: "part", kind: type.kind, state: "failed" });
      return part;
    }, error => {
      tell({ type: "part", kind: type.kind, state: "failed" });
      throw error;
    });
  }));
  if (signal?.aborted)
    throw new DOMException(uiText("Chargement annulé."), "AbortError");
  if (outcomes.some(part => part.status === "rejected") && !outcomes.some(part => part.value?.rows.length))
    throw new Error(uiText("Catalogue Xtream indisponible."));
  // An update keeps the titles on screen for a part that failed, or that came without its
  // categories: a provider that answered for its channels alone took every film away.
  const items = outcomes.flatMap((part, n) => {
    const rows = part.value?.rows || [];
    if (part.status === "fulfilled" && !part.value.degraded) return rows;
    const before = (shown || []).filter(item => item.kind === catalogTypes[n].kind);
    return before.length ? before : rows;
  });
  await indexTitles(items);
  // A catalogue of which a part failed, or whose categories the provider refused, is shown, and
  // asked for again the next time.
  return { ...catalogue(items), partial: outcomes.some(part =>
    part.status === "rejected" || (part.status === "fulfilled" && part.value.degraded)) };
  // What a provider writes of a programme: text in base64, most often.
  function said(value) {
    if (typeof value !== "string" || !value.trim()) return "";
    try {
      const bytes = Uint8Array.from(atob(value.trim()), letter => letter.charCodeAt(0));
      return new TextDecoder("utf-8", { fatal: true }).decode(bytes).trim();
    } catch { return value.trim(); }
  }
  function moment(text) {
    if (typeof text !== "string") return NaN;
    const value = text.trim().replace(" ", "T");
    const iso = /^(\d{4}-\d\d-\d\dT\d\d:\d\d(?::\d\d(?:\.\d+)?)?)(Z|[+-]\d\d:?\d\d)?$/i.exec(value);
    if (!iso) return Date.parse(value);
    const civil = iso[1].slice(0, 23), wall = Date.parse(civil + "Z");
    if (!Number.isFinite(wall) || !new Date(wall).toISOString().startsWith(civil)) return NaN;
    if (iso[2] || !providerClock) return Date.parse(value);
    // Convert the provider's wall time, checking the offset again across DST changes.
    const milliseconds = new Date(wall).getUTCMilliseconds();
    let instant = wall;
    for (let attempt = 0; attempt < 3; attempt++) {
      const p = Object.fromEntries(providerClock.formatToParts(instant).map(part => [part.type, part.value]));
      const local = Date.UTC(+p.year, +p.month - 1, +p.day, +p.hour % 24, +p.minute, +p.second, milliseconds);
      if (local === wall) return instant;
      instant += wall - local;
    }
    return NaN;
  }
  // The last caller to leave cancels the shared request. Only series answers
  // survive it: the movie sheet must ask for fresh playback addresses.
  function sharedInfo(id, action, params, activeSignal) {
    checkAbort(activeSignal);
    const cached = seriesAnswers.get(id);
    if (cached) {
      seriesAnswers.delete(id);
      seriesAnswers.set(id, cached);
      return Promise.resolve(cached.data);
    }
    let answer = pendingDetails.get(id);
    const forget = () => { if (pendingDetails.get(id) === answer) pendingDetails.delete(id); };
    if (!answer) {
      const job = new AbortController();
      answer = { job, callers: 0, done: false };
      pendingDetails.set(id, answer);
      answer.data = request(action, params, job.signal).then(data => {
        answer.done = true;
        forget();
        checkAbort(job.signal);
        const groups = Array.isArray(data) ? data : data?.episodes;
        if (action === "get_series_info" && groups && typeof groups === "object" && !data.error)
          rememberSeries(id, data, groups);
        return data;
      }, error => { forget(); throw error; });
    }
    answer.callers++;
    if (!activeSignal) return answer.data;
    return new Promise((resolve, reject) => {
      const leave = () => {
        if (--answer.callers === 0 && !answer.done) { forget(); answer.job.abort(); }
        reject(activeSignal.reason || new DOMException("Aborted", "AbortError"));
      };
      answer.data.then(resolve, reject).finally(() => activeSignal.removeEventListener("abort", leave));
      if (activeSignal.aborted) leave(); else activeSignal.addEventListener("abort", leave, { once: true });
    });
  }
  function seriesInfo(id, activeSignal) {
    const series = seriesIDs.get(id);
    return series ? sharedInfo(id, "get_series_info", { series_id: series }, activeSignal) : null;
  }
  // An episode's mark, date, and what its stream holds in picture and sound.
  function episodeExtras(info) {
    if (!info || typeof info !== "object") return {};
    const details = filmMetadata(info);
    return Object.fromEntries(["rating", "released", "technical"].filter(key => details[key]).map(key => [key, details[key]]));
  }
  function catalogue(items) { return {
    items,
    account: { endpoints: endpoints.map(endpoint => endpoint.href), ...subscription },
    // The guide of a channel, asked of the provider when the channel is watched and not with
    // the list: "guide des programme aussi on active ou pas car ça fait charger longtemps la
    // playlist" (David, 2/12). What is on, and what follows.
    async programmes(id, guideSignal, archives=false) {
      checkAbort(guideSignal);
      const stream=channels.get(id);
      if (!stream) return [];
      const data=await request(archives ? "get_simple_data_table" : "get_short_epg", {stream_id:stream,...(archives ? {} : {limit:6})},guideSignal);
      const rows=Array.isArray(data?.epg_listings) ? data.epg_listings : [];
      const shows = [];
      for (let at = 0; at < Math.min(rows.length, 2000); at++) {
        if (at && at % 128 === 0) await pauseList(guideSignal);
        const row = rows[at];
        const start = timestamp(row?.start_timestamp), end = timestamp(row?.stop_timestamp);
        const from = start || moment(row?.start), until = end || moment(row?.end ?? row?.stop);
        if (!(from < until)) continue;
        const title = said(row?.title);
        if (title) shows.push({ title, description: said(row.description), start: from, end: until, archiveClock: !!(start && end) });
      }
      checkAbort(guideSignal);
      return shows.sort((a,b) => a.start - b.start);
    },
    async details(id, detailSignal) {
      const item = movies.get(id);
      if (!item) return null;
      const data = await sharedInfo(id, "get_vod_info", { vod_id: item.streamId }, detailSignal);
      checkAbort(detailSignal);
      const metadata = filmMetadata(data?.info || {});
      if (transportOrigin) {
        if (metadata.backdrop) metadata.backdrop = artwork(metadata.backdrop);
        if (metadata.trailer) metadata.trailer = routeTrailer(metadata.trailer);
        if (Array.isArray(metadata.cast)) {
          for (const person of metadata.cast) if (person?.photo) person.photo = artwork(person.photo);
        }
      }
      return {
        ...metadata,
        ...vodPlayback("movie", item.streamId, data?.movie_data || {}, item),
      };
    },
    /** The sheet of a series, from the answer its episodes came with: summary, people, trailer,
        number at TMDB, wide picture, and each season's name, summary, picture and date. */
    async seriesDetails(id, detailSignal) {
      const data = await seriesInfo(id, detailSignal);
      checkAbort(detailSignal);
      if (!data) return null;
      const details = filmMetadata(data.info || {});
      if (details.backdrop) details.backdrop = artwork(details.backdrop);
      if (details.trailer) details.trailer = routeTrailer(details.trailer);
      if (Array.isArray(details.cast)) for (const person of details.cast) if (person?.photo) person.photo = artwork(person.photo);
      return { ...details, seasons: seasonDetails(data.seasons, artwork) };
    },
    async episodes(id, episodeSignal) {
      const series = seriesIDs.get(id);
      const data = await seriesInfo(id, episodeSignal);
      checkAbort(episodeSignal);
      if (!data) return [];
      const groups = Array.isArray(data) ? data : data?.episodes;
      if (!groups || typeof groups !== "object") return [];
      const episodes = [],
        seen = new Set();
      const number = value => typeof value === "number" && Number.isSafeInteger(value) && value >= 0 ? value :
        typeof value === "string" && /^\d+$/.test(value.trim()) && Number.isSafeInteger(+value) ? +value : undefined;
      const add = (record, seasonNumber) => {
        const id = providerID(record?.id) || providerID(record?.episode_id) || providerID(record?.stream_id);
        if (!id || seen.has(id)) return;
        seen.add(id);
        const season = number(record.season) ?? number(seasonNumber) ?? 0;
        const episode = number(record.episode_num) ?? number(record.episode) ?? number(record.episode_number) ?? 0;
        const title = [record.title, record.name].find(value => typeof value === "string" && value.trim());
        episodes.push({
          id: "episode-" + series + "-" + id,
          kind: "series",
          title: title || "Épisode " + episode,
          season,
          episode,
          art: artwork(record.info?.movie_image || record.cover || record.info?.cover),
          duration: typeof record.info?.duration === "string" ? record.info.duration : "",
          synopsis: typeof record.info?.plot === "string" ? record.info.plot : "",
          ...episodeExtras(record.info),
          ...vodPlayback("series", id, record),
        });
      };
      const listed = Array.isArray(groups);
      let processed = 0;
      for (const key in groups) {
        if (!Object.hasOwn(groups, key)) continue;
        if (++processed % 256 === 0) await pauseList(episodeSignal);
        const records = groups[key];
        // A list of lists holds one season in each, from the first.
        const season = listed ? Number(key) + 1 : key;
        if (Array.isArray(records)) {
          for (const record of records) {
            if (++processed % 256 === 0) await pauseList(episodeSignal);
            add(record, season);
          }
        } else if (records && typeof records === "object") {
          if (
            records.id != null ||
            records.episode_id != null ||
            records.stream_id != null
          )
            add(records, listed ? 0 : season);
          else for (const name in records) {
            if (!Object.hasOwn(records, name)) continue;
            if (++processed % 256 === 0) await pauseList(episodeSignal);
            add(records[name], season);
          }
        }
      }
      if (!episodes.length && seriesAnswers.get(id)?.data === data) dropSeries(id);
      return episodes.sort(
        (a, b) => a.season - b.season || a.episode - b.episode,
      );
    },
  }; }
}
