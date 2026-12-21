import { t as uiText } from "./interface-language.mjs";
import { filmMetadata, preferredTrailer, providerScore, rating, seasonDetails } from "./metadata.mjs";

/** What is kept of a subscription: no name and no password, only its end, its screens, a trial. */
export function accountOf(value) {
  const expires = Number(value?.expires), connections = Number(value?.connections);
  return Object.fromEntries(Object.entries({
    expires: Number.isFinite(expires) && expires > 946684800000 ? expires : undefined,
    connections: Number.isInteger(connections) && connections > 0 && connections < 1000 ? connections : undefined,
    trial: value?.trial === true || undefined,
  }).filter(([, kept]) => kept !== undefined));
}

/** Only HTTP(S) addresses are meaningful to a provider. */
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
  let quote = "",
    comma = -1;
  for (let i = 0; i < line.length; i++) {
    const c = line[i];
    if (quote) {
      if (c === quote && line[i - 1] !== "\\") quote = "";
    } else if (c === '"' || c === "'") quote = c;
    else if (c === ",") {
      comma = i;
      break;
    }
  }
  const attrs = Object.create(null);
  const before = comma < 0 ? line : line.slice(0, comma);
  for (const m of before.matchAll(
    /([\w-]+)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s,]+))/g,
  ))
    attrs[m[1].toLowerCase()] = m[2] ?? m[3] ?? m[4] ?? "";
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
export function parseM3U(text, base) {
  if (typeof text !== "string") throw new Error(uiText("Format M3U invalide."));
  if (/^\s*#EXT-X-(TARGETDURATION|STREAM-INF|MEDIA-SEQUENCE):/im.test(text))
    throw new Error(uiText("Ce fichier est un flux HLS."));
  if (/^\s*</.test(text))
    throw new Error(uiText("Cette adresse renvoie une page web."));
  const rows = [],
    seen = new Set();
  let current = null,
    group = "",
    header = {};
  for (let line of text.replace(/^\uFEFF/, "").split(/\r\n|[\n\r]/)) {
    line = line.trim();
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
      art: address(attrs["tvg-logo"], base)?.href || "",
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
  }
  return rows;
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
  if (values.every((v) => v && typeof v === "object" && !Array.isArray(v)))
    return values;
  throw new Error(uiText("Catalogue Xtream invalide."));
}

function providerID(value) {
  if (typeof value === "number" && Number.isSafeInteger(value) && value >= 0)
    return String(value);
  return typeof value === "string" && /^[a-z\d_-]+$/i.test(value)
    ? value
    : null;
}
function extension(value, fallback) {
  return typeof value === "string" && /^[a-z0-9]{1,7}$/i.test(value)
    ? value
    : fallback;
}

// Keep diagnostics independent of the address and of any provider text.
const connectionAdvice = new Map([
  ["DNS", "Le nom du serveur est introuvable. Vérifiez le nom et les réglages DNS de cet appareil."],
  ["HORS-LIGNE", "Cet appareil est hors ligne. Vérifiez sa connexion Internet."],
  ["INACCESSIBLE", "Aucun chemin réseau vers le serveur. Vérifiez la connexion de cet appareil."],
  ["REFUS", "Connexion refusée avant toute réponse HTTP. Vérifiez le serveur et le port."],
  ["DELAI", "Le serveur ne répond pas à temps. Réessayez dans un instant."],
  ["COUPURE", "La connexion a été interrompue sans réponse complète. Réessayez."],
  ["BLOCAGE", "Accès réseau bloqué. Vérifiez le port et les autorisations de Dock IPTV sur cet appareil."],
  ["PROXY", "Connexion au proxy impossible. Vérifiez les réglages du proxy sur cet appareil."],
  ["TLS", "Échec de la connexion sécurisée. Vérifiez la date de cet appareil et le certificat du serveur."],
  ["REDIRECTION", "Redirection refusée. Demandez l’adresse directe du serveur à votre fournisseur."],
  ["APP", "Le module de connexion de Dock IPTV ne répond pas. Fermez puis rouvrez l’application."],
  ["RESEAU", "Impossible de joindre le fournisseur. Vérifiez l’adresse, le port et la connexion."],
]);
function desktopConnectionError(reason, protocol, action) {
  const code = connectionAdvice.has(reason) ? reason : "RESEAU";
  const step = uiText(action ? "Catalogue" : "Compte");
  return Object.assign(new Error(
    `${step} Xtream ${protocol} [${code}] · ${uiText(connectionAdvice.get(code))}`
  ), { connectionCode:code });
}

// `kept` is the list as it was read the last time ({ items, account }): nothing is then asked
// of the provider until a film or a series is opened. `report` is told how far a list has come,
// with the events of list-loading.mjs.
export async function loadXtream(
  { server, username, password, tvFormat = "m3u8", transportOrigin, androidMedia = false },
  signal, report, kept, shown,
) {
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
  const desktop = globalThis.location?.protocol === "flux:" && location.host === "app";
  // The desktop transport only returns an endpoint after checking every hop.
  // The URL object is also the first endpoint for TV, movies and episodes.
  function useEndpoint(href) {
    const target = address(href);
    if (target && !target.username && !target.password && !target.search && !target.hash &&
        target.pathname.endsWith("/") && (base.protocol === "http:" || target.protocol === "https:"))
      base.href = target.href;
  }
  let accountRoute;
  async function request(action, params = {}, activeSignal = signal) {
    const url = new URL("player_api.php", base);
    url.search = new URLSearchParams(auth).toString();
    if (action) url.searchParams.set("action", action);
    for (const [key, value] of Object.entries(params))
      url.searchParams.set(key, value);
    let response;
    const protocol = base.protocol === "https:" ? "HTTPS" : "HTTP";
    try {
      // Desktop providers need not expose their API to a browser origin.
      // Keep the address out of the local request URL and preserve aborts.
      response = await fetch(desktop ? "flux://app/-/xtream" : transport(url), {
        ...(desktop ? {
          method: "POST",
          headers: { "Content-Type": "application/json", "X-Dock-Catalogue": "xtream" },
          body: JSON.stringify(url.href),
        } : {}),
        redirect: "error",
        signal: activeSignal,
        credentials: "omit",
        cache: "no-store",
        referrerPolicy: "no-referrer",
      });
    } catch {
      if (activeSignal?.aborted) throw activeSignal.reason || new DOMException("Aborted", "AbortError");
      if (desktop) throw desktopConnectionError("APP", protocol, action);
      // From an HTTPS page the browser refuses an HTTP provider: say so, and name the
      // applications of the devices rather than an address to check (David, 5/12). The
      // Android application reaches its HTTP provider by its own transport: not this case.
      if (base.protocol === "http:" && location.protocol === "https:" && !transportOrigin)
        throw new Error(
          "Le navigateur du site interdit le http : pour un fournisseur uniquement HTTP, passez par une application de l’appareil (Android TV, Apple TV, Mac, Windows, Linux), ou ouvrez Dock IPTV via WireGuard.",
        );
      throw new Error(
        `Impossible de joindre le fournisseur en ${protocol}. Vérifiez l’adresse et l’autorisation d’accès depuis Dock IPTV.`,
      );
    }
    if (desktop && response.headers.get("X-Dock-Unreachable") === "1") {
      if (activeSignal?.aborted) throw activeSignal.reason || new DOMException("Aborted", "AbortError");
      const error = desktopConnectionError(response.headers.get("X-Dock-Reason"), protocol, action);
      if (error.connectionCode === "REDIRECTION") error.refused = true;
      throw error;
    }
    // Only the local transport knows which redirects were actually followed.
    // The form, restore dialog and settings must never receive a provider URL.
    const redirected = desktop || transportOrigin ? response.headers.get("X-Dock-Redirect") : null;
    const moved = redirected === "HTTP" || redirected === "HTTPS";
    const route = moved ? `Redirection suivie vers ${redirected}.` : `Requête ${protocol}.`;
    if (!response.ok) {
      // `refused` marks an account its provider turns away: no other way in is tried with it.
      if (!action && [401, 403, 511].includes(response.status))
        throw Object.assign(new Error(
          `Le fournisseur a refusé l’accès (HTTP ${response.status}). Vérifiez vos identifiants et l’état de votre abonnement.`,
        ), { refused: true });
      if (response.status === 521 && (!action || catalogTypes.some(type => type.streams === action || type.categories === action))) {
        const stage = action ? "Compte vérifié. Catalogue indisponible." : "Vérification du compte impossible.";
        const details = action && accountRoute?.moved && !moved ? accountRoute.text : route;
        throw Object.assign(new Error(`HTTP 521 · ${stage} ${details}`), { status:521 });
      }
      throw Object.assign(new Error(
        `Le fournisseur a renvoyé une erreur HTTP ${response.status}.`,
      ), { status: response.status });
    }
    if (!action) {
      accountRoute = {text:route, moved};
      if (desktop) useEndpoint(response.headers.get("X-Dock-Endpoint"));
    }
    try {
      return await response.json();
    } catch {
      if (activeSignal?.aborted) throw activeSignal.reason || new DOMException("Aborted", "AbortError");
      throw new Error(uiText("Le serveur a renvoyé une réponse Xtream illisible."));
    }
  }
  const seriesIDs = new Map();
  const seriesAnswers = new Map();
  const movies = new Map();
  const endpoints = [base];
  // The subscription as the provider tells it at sign-in, kept with the list: until when, and
  // how many screens at once (Réglages › Sources).
  let subscription = {};
  if (kept) {
    subscription = accountOf(kept.account);
    if (desktop) useEndpoint(kept.account?.endpoints?.[0]);
    // The other door of the provider, as it said it the day the list was read.
    for (const href of kept.account?.endpoints || []) {
      const endpoint = address(href);
      if (endpoint && !endpoints.some(known => known.origin === endpoint.origin)) endpoints.push(endpoint);
    }
    for (const item of kept.items) {
      if (item.kind === "series") seriesIDs.set(item.id, item.id.slice("series-".length));
      else if (item.kind === "movie") movies.set(item.id, item);
    }
    return catalogue(kept.items);
  }
  const info = await request();
  if (
    !info?.user_info ||
    ![true, 1, "1"].includes(info.user_info.auth) ||
    /^(disabled|banned|expired|inactive)$/i.test(info.user_info.status || "")
  )
    throw Object.assign(new Error(uiText("Le fournisseur a refusé cette connexion.")), { refused: true });
  subscription = accountOf({ expires: Number(info.user_info.exp_date) * 1000, connections: Number(info.user_info.max_connections),
    trial: [true, 1, "1"].includes(info.user_info.is_trial) });
  const advertised = info.user_info.allowed_output_formats;
  const formats = Array.isArray(advertised)
    ? advertised.map((value) =>
        String(value).toLowerCase().replace(/^hls$/, "m3u8"),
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
    const relative = [path, username, password, id + "." + ext].map(encodeURIComponent).join("/");
    return endpoints.map(endpoint => transport(new URL(relative, endpoint)).href);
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
    const askedCategories = () => request(type.categories)
      .then(providerRows)
      .catch(async error => {
        // Do not schedule more requests after an unavailable provider or a cancelled import.
        if (error?.status === 521 || signal?.aborted) { degraded = true; return []; }
        await new Promise(resolve => setTimeout(resolve, 500));
        if (signal?.aborted) { degraded = true; return []; }
        return request(type.categories)
          .then(providerRows)
          .catch(() => { degraded = true; return []; });
      });
    const [categories, streams] = await Promise.all([
      askedCategories(),
      request(type.streams).then(providerRows),
    ]);
    const groups = new Map(
      categories.filter(Boolean).map((c) => [String(c.category_id ?? c.id), c]),
    );
    const rows = [],
      seen = new Set();
    for (const stream of streams) {
      const title = stream?.name || stream?.title;
      if (typeof title !== "string" || !title.trim()) continue;
      const id = providerID(
        (type.kind === "series" ? stream.series_id : stream.stream_id) ??
          stream.id,
      );
      if (!id || seen.has(id)) continue;
      seen.add(id);
      const category = groups.get(
        String(stream.category_id ?? stream.category),
      );
      const item = {
        id: type.kind + "-" + id,
        kind: type.kind,
        title: title.trim(),
        group:
          category?.category_name ||
          category?.name ||
          stream.category_name ||
          "",
        art: artwork(stream.stream_icon || stream.cover || stream.logo || category?.category_icon || category?.icon),
      };
      // What the list itself says of a title, small enough to be kept with it (« recupere le max
      // d'informations depuis le flux iptv, ne laisse rien passer », David, 10/12): when it came,
      // its mark, the number of a channel and the days it can be watched again, and for a series
      // its trailer and its number at TMDB.
      const added = Number(stream.added ?? stream.last_modified);
      if (Number.isFinite(added) && added > 946684800) item.added = added * 1000;
      const mark = rating(stream);
      if (mark) item.rating = mark;
      if (globalThis.dockWindows && type.kind !== "live") {
        const precise = providerScore(stream);
        if (precise) {
          item.ratingMillis = precise;
          item.rating = String(Math.round(precise/100)/10);
        }
      }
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
        const tmdb = String(stream.tmdb ?? stream.tmdb_id ?? "").trim();
        if (/^[1-9]\d{0,8}$/.test(tmdb)) item.tmdb = tmdb;
        if (typeof stream.genre === "string" && stream.genre.trim()) item.genre = stream.genre.trim().slice(0, 80);
        const year = /^\d{4}/.exec(String(stream.releaseDate || stream.release_date || ""))?.[0];
        if (year && !stream.year) item.year = year;
      }
      if (type.kind === "series") {
        seriesIDs.set(item.id, id);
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
          movies.set(item.id, item);
        }
        item.streamId = id;
      }
      if (stream.year) item.year = String(stream.year);
      if (typeof stream.plot === "string") item.synopsis = stream.plot;
      rows.push(item);
    }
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
  if (outcomes.some(part => part.status === "rejected") && !outcomes.some(part => part.value?.rows.length)) {
    const failed = outcomes.find(part => part.reason?.connectionCode || part.reason?.status);
    if (failed) throw failed.reason;
    throw new Error(uiText("Catalogue Xtream indisponible."));
  }
  // An update keeps the titles on screen for a part that failed, or that came without its
  // categories: a provider that answered for its channels alone took every film away.
  const items = outcomes.flatMap((part, n) => {
    const rows = part.value?.rows || [];
    if (part.status === "fulfilled" && !part.value.degraded) return rows;
    const before = (shown || []).filter(item => item.kind === catalogTypes[n].kind);
    if (!before.length) return rows;
    for (const item of before) {
      if (item.kind === "series") seriesIDs.set(item.id, item.id.slice("series-".length));
      else if (item.kind === "movie") movies.set(item.id, item);
    }
    return before;
  });
  // A catalogue of which a part failed, or whose categories the provider refused, is shown, and
  // asked for again the next time.
  return { ...catalogue(items), ...(desktop ? {xtreamRoute:accountRoute.text} : {}), partial: outcomes.some(part =>
    part.status === "rejected" || (part.status === "fulfilled" && part.value.degraded)) };
  // What a provider writes of a programme: text in base64, most often.
  function said(value) {
    if (typeof value !== "string" || !value.trim()) return "";
    try {
      const bytes = Uint8Array.from(atob(value.trim()), letter => letter.charCodeAt(0));
      return new TextDecoder("utf-8", { fatal: true }).decode(bytes).trim();
    } catch { return value.trim(); }
  }
  function moment(seconds, text) {
    const stamp = Number(seconds);
    if (Number.isFinite(stamp) && stamp > 0) return stamp * 1000;
    const read = typeof text === "string" ? Date.parse(text.trim().replace(" ", "T")) : NaN;
    return Number.isFinite(read) ? read : NaN;
  }
  // The answer of get_series_info serves the episodes and the sheet of the series: asked once.
  // A caller that leaves does not take the answer from the others: the sheet opened while the
  // background read the same series lost its episodes with it. The last one to leave cancels it.
  function seriesInfo(id, activeSignal) {
    const series = seriesIDs.get(id);
    if (!series) return Promise.resolve(null);
    let answer = seriesAnswers.get(id);
    const forget = () => { if (seriesAnswers.get(id) === answer) seriesAnswers.delete(id); };
    if (!answer) {
      if (seriesAnswers.size >= 30) seriesAnswers.delete(seriesAnswers.keys().next().value);
      const job = new AbortController(), made = (answer = { job, callers: 0, done: false });
      seriesAnswers.set(id, made);
      made.data = request("get_series_info", { series_id: series }, job.signal)
        .then(data => { made.done = true; return data; }, error => { forget(); throw error; });
    }
    answer.callers++;
    if (answer.done || !activeSignal) return answer.data;
    return new Promise((resolve, reject) => {
      const leave = () => {
        if (--answer.callers === 0 && !answer.done) { forget(); answer.job.abort(); }
        reject(activeSignal.reason || new DOMException("Aborted", "AbortError"));
      };
      answer.data.then(resolve, reject).finally(() => activeSignal.removeEventListener("abort", leave));
      if (activeSignal.aborted) leave(); else activeSignal.addEventListener("abort", leave, { once: true });
    });
  }
  // An episode's mark, date, and what its stream holds in picture and sound.
  function episodeExtras(info) {
    const details = filmMetadata(info && typeof info === "object" ? info : {});
    if (details.backdrop) details.backdrop = artwork(details.backdrop);
    return Object.fromEntries(["rating", "released", "technical", "backdrop"].filter(key => details[key]).map(key => [key, details[key]]));
  }
  function catalogue(items) { let channels; return {
    items,
    account: { endpoints: endpoints.map(endpoint => endpoint.href), ...subscription },
    // The guide of a channel, asked of the provider when the channel is watched and not with
    // the list: "guide des programme aussi on active ou pas car ça fait charger longtemps la
    // playlist" (David, 2/12). What is on, and what follows.
    async programmes(id, guideSignal, archives=false) {
      channels ||= new Map(items.filter(item=>item.kind==="live" && item.streamId).map(item=>[item.id,item.streamId]));
      const stream=channels.get(id);
      if (!stream) return [];
      const data=await request(archives ? "get_simple_data_table" : "get_short_epg", {stream_id:stream,...(archives ? {} : {limit:6})},guideSignal);
      const rows=Array.isArray(data?.epg_listings) ? data.epg_listings : [];
      return rows.slice(0,2000).map(row=>({title:said(row?.title),description:said(row?.description),
        start:moment(row?.start_timestamp,row?.start),end:moment(row?.stop_timestamp,row?.end ?? row?.stop),
        archiveClock: Number(row?.start_timestamp)>0 && Number(row?.stop_timestamp)>0}))
        .filter(p=>p.title && p.start<p.end).sort((a,b)=>a.start-b.start);
    },
    async details(id, detailSignal) {
      const item = movies.get(id);
      if (!item) return null;
      const data = await request("get_vod_info", { vod_id: item.streamId }, detailSignal);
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
      if (!data) return [];
      const groups = Array.isArray(data) ? data : data?.episodes;
      if (!groups || typeof groups !== "object") return [];
      const episodes = [],
        seen = new Set();
      const add = (record, seasonNumber) => {
        const id = providerID(
          record?.id ?? record?.episode_id ?? record?.stream_id,
        );
        if (!id || seen.has(id)) return;
        seen.add(id);
        const season = Number(record.season ?? seasonNumber) || 0,
          episode =
            Number(
              record.episode_num ?? record.episode ?? record.episode_number,
            ) || 0;
        episodes.push({
          id: "episode-" + series + "-" + id,
          kind: "series",
          title: record.title || record.name || "Épisode " + episode,
          season,
          episode,
          art: artwork(record.info?.movie_image || record.movie_image || record.cover || record.info?.cover),
          duration: typeof record.info?.duration === "string" ? record.info.duration : "",
          synopsis: typeof record.info?.plot === "string" ? record.info.plot : "",
          ...episodeExtras(record.info),
          ...vodPlayback("series", id, record),
        });
      };
      const listed = Array.isArray(groups);
      for (const [key, records] of Object.entries(groups)) {
        // A list of lists holds one season in each, from the first.
        const season = listed ? Number(key) + 1 : key;
        if (Array.isArray(records))
          for (const record of records) add(record, season);
        else if (records && typeof records === "object") {
          if (
            records.id != null ||
            records.episode_id != null ||
            records.stream_id != null
          )
            add(records, listed ? 0 : season);
          else for (const record of Object.values(records)) add(record, season);
        }
      }
      return episodes.sort(
        (a, b) => a.season - b.season || a.episode - b.episode,
      );
    },
  }; }
}
