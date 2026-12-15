import { t as uiText, interfaceLocale } from "./interface-language.mjs";
export const $ = (s) => document.querySelector(s);
export const rooms = {
  direct: {
    get label() { return uiText("TV"); },
    get title() { return uiText("Télévision"); },
    get screen() { return uiText("Télévision"); },
    kind: "live",
    get all() { return uiText("Toutes les chaînes"); },
    get one() { return uiText("chaîne"); },
    get many() { return uiText("chaînes"); },
    icon: "live",
  },
  films: {
    get label() { return uiText("Films"); },
    get title() { return uiText("Films"); },
    get screen() { return uiText("Cinéma"); },
    kind: "movie",
    get all() { return uiText("Tous les films"); },
    get one() { return uiText("film"); },
    get many() { return uiText("films"); },
    icon: "movie",
  },
  series: {
    get label() { return uiText("Séries"); },
    get title() { return uiText("Séries"); },
    get screen() { return uiText("Vidéoclub"); },
    kind: "series",
    get all() { return uiText("Toutes les séries"); },
    get one() { return uiText("série"); },
    get many() { return uiText("séries"); },
    icon: "series",
  },
  recherche: { get label() { return uiText("Recherche"); }, get title() { return uiText("Recherche"); }, icon: "search" },
  favoris: { get label() { return uiText("Favoris"); }, get title() { return uiText("Favoris"); }, icon: "star" },
  reglages: { get label() { return uiText("Réglages"); }, get title() { return uiText("Réglages"); }, icon: "gear" },
};
export function dockOrder(saved) {
  const chosen = Array.isArray(saved) ? saved.filter(id => Object.hasOwn(rooms, id)) : [];
  return [...new Set([...chosen, ...Object.keys(rooms)])];
}

// Installing a list starts a new path. Keep a real home entry below a room opened
// from the welcome dock, so native Back and the on-screen button pop the same entry.
export function startRoomHistory(browser, destination, previous = []) {
  const rewind = previous[0] === "accueil" && browser.state?.fluxRoomDepth === previous.length;
  browser.replaceState({fluxRoomDepth:0}, "", "#accueil");
  if (destination === "accueil") {
    // Paint home synchronously, then move the native cursor to the original home.
    if (rewind) browser.go(-previous.length);
    return [];
  }
  browser.pushState({fluxRoomDepth:1}, "", "#" + destination);
  return ["accueil"];
}

/** Browser-like room history: never pushes the current room, never loops on itself,
 *  and resets when returning to the home screen while remembering which room was left. */
export function transitionRoomHistory(history, from, to, retracing = true) {
  const next = history.slice();
  if (to === "accueil") {
    return { history: [], homeRoom: Object.hasOwn(rooms, from) ? from : null };
  }
  if (retracing && next.at(-1) === to) {
    while (next.length && next.at(-1) === to) next.pop();
    return { history: next, homeRoom: null };
  }
  if (from !== to && next.at(-1) !== from) next.push(from);
  return { history: next, homeRoom: null };
}

export function previousRoom(history, current) {
  for (let i = history.length - 1; i >= 0; i--) {
    if (history[i] && history[i] !== current) return history[i];
  }
  return null;
}

// A direct link has no earlier room. replaceState is synchronous and does
// not emit hashchange: only in that case must the caller draw the new room.
export function leaveRoom(browser, history, current, home) {
  if (current === "accueil") return false;
  if (home && history[0] === "accueil") browser.go(-history.length);
  else if (!home && previousRoom(history, current)) browser.go(-1);
  else {
    browser.replaceState({fluxRoomDepth:0}, "", "#accueil");
    return true;
  }
  return false;
}

export function screenNavigation(back, backLabel = uiText("Retour")) {
  const nav = el("div", null, "screen-navigation");
  nav.append(namedButton(backLabel, () => back(), "back"),
    namedButton(uiText("Accueil"), () => back(true), "home"));
  return nav;
}

const shapes = {
  live: '<rect x="2" y="3" width="20" height="14" rx="2" fill="currentColor"/><path d="M8 21h8"/>',
  flux: '<path fill="currentColor" fill-rule="evenodd" stroke="none" d="M3 2h18a2 2 0 0 1 2 2v13a2 2 0 0 1-2 2H3a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2Zm6 3v11l9-5.5Z"/><path d="M8 22h8"/>',
  movie:
    '<path fill="currentColor" fill-rule="evenodd" stroke="none" d="M2 3h20a1 1 0 0 1 1 1v16a1 1 0 0 1-1 1H2a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1Zm4 2v6h12V5Zm0 8v6h12v-6ZM2.5 5v2h2V5Zm0 4v2h2V9Zm0 4v2h2v-2Zm0 4v2h2v-2ZM19.5 5v2h2V5Zm0 4v2h2V9Zm0 4v2h2v-2Zm0 4v2h2v-2Z"/>',
  series:
    '<path fill="currentColor" d="m2 8 10-6 10 6-10 6Z"/><path d="m3 13 9 5 9-5M3 17l9 5 9-5"/>',
  search: '<circle cx="10.5" cy="10.5" r="7.5"/><path d="m16 16 6 6"/>',
  star: '<path fill="currentColor" d="m12 1.8 3 6.5 7.3.8-5.5 4.9 1.6 7.1-6.4-3.7-6.4 3.7 1.6-7.1-5.5-4.9 7.3-.8Z"/>',
  gear: '<path fill="currentColor" fill-rule="evenodd" stroke="none" d="m10 1 4 0 .8 3 2 .9 2.7-1.6 2.3 3.3-2.1 2.3.4 2.1 2.9 1.2-1 3.9-3.1-.1-1.4 1.6.4 3-3.8 1.6-1.8-2.5-2.1-.2-2.2 2.2-3.3-2.4 1.1-2.9-1-1.9-3.1-.5.1-4.1 3-.8.9-2L3.2 5.6 6.4 3l2.5 1.8 1-.5Zm2 6.5a4.5 4.5 0 1 0 .01 9 4.5 4.5 0 0 0-.01-9Z"/>',
  up: '<path d="m5 15 7-7 7 7"/>',
  down: '<path d="m5 9 7 7 7-7"/>',
  back: '<path d="m15 5-7 7 7 7"/>',
  next: '<path d="m9 5 7 7-7 7"/>',
  home: '<path d="m2 10 10-8 10 8m-17 0v11h5v-7h4v7h5V10"/>',
  server:
    '<rect x="2" y="3" width="20" height="18" rx="2"/><path d="M2 9h20M2 15h20m-4-9h1m-1 6h1m-1 6h1"/>',
  plus: '<path d="M12 4v16M4 12h16"/>',
  plusbox:
    '<rect x="2" y="4" width="20" height="16" rx="2"/><path d="M8 12h8m-4-4v8"/>',
  link: '<path d="m9 15 6-6m-5 0 3-3a4 4 0 0 1 6 6l-3 3m-2 0-3 3a4 4 0 0 1-6-6l3-3"/>',
  file: '<path d="M5 2h9l5 5v15H5Zm8 0v6h6M8 13h8m-8 4h8"/>',
  eye: '<path d="M1 12s4-7 11-7 11 7 11 7-4 7-11 7S1 12 1 12Z"/><circle cx="12" cy="12" r="3"/>',
  play: '<path fill="currentColor" d="M5 3v18l16-9Z"/>',
  layout:
    '<rect x="2" y="4" width="20" height="16" rx="2"/><path d="M8 4v16"/>',
  remote: '<path d="m4 6 8 6-8 6Zm12 0v12m5-12v12"/>',
  grid: '<rect x="3" y="3" width="7" height="7" rx="1"/><rect x="14" y="3" width="7" height="7" rx="1"/><rect x="3" y="14" width="7" height="7" rx="1"/><rect x="14" y="14" width="7" height="7" rx="1"/>',
  folder: '<path d="M2 6h7l2 2h11v12H2Z"/>',
  refresh: '<path d="M18 7a8 8 0 1 0 2 7M18 2v5h-5"/>',
  list: '<path d="M4 6h16M4 12h12M4 18h8"/>',
  clock: '<circle cx="12" cy="12" r="9"/><path d="M12 6v6l4 2"/>',
  // The day and its line of time, as on the other versions.
  guide:
    '<path stroke-width="1.8" stroke-linecap="butt" d="M5.7 10V7.2a2.3 2.3 0 0 1 2.3-2.3h11a2.3 2.3 0 0 1 2.3 2.3V10M5.7 14v2.8A2.3 2.3 0 0 0 8 19.1h11a2.3 2.3 0 0 0 2.3-2.3V14"/><path stroke-width="1.5" d="M2.2 12h20"/><path stroke-width="2.3" d="M2.2 5h0m0 3.5h0m0 3.5h0m0 3.5h0m0 3.5h0"/>',
  trash: '<path d="M3 5h18m-14 0 1 16h8l1-16m-7 0V3h4v2"/>',
  globe:
    '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3q-8 9 0 18 8-9 0-18"/>',
  audio: '<path d="M3 9h4l5-5v16l-5-5H3Zm13-2q4 5 0 10m3-13q6 8 0 16"/>',
  close: '<path d="m5 5 14 14M19 5 5 19"/>',
  image:
    '<rect x="3" y="4" width="18" height="16" rx="2"/><circle cx="8.5" cy="9.5" r="1.6"/><path d="m4 18 5-5 4 4 3-3 4 4"/>',
  check: '<path d="m4 12 5 5L21 5"/>',
  // The graphics presets: Automatique, Fluide, Équilibré, Qualité (the symbols of the Apple tiles).
  wand: '<path d="m3 21 12-12M17 3v4m-2-2h4m1 5v2m-1-1h2"/>',
  bolt: '<path d="M13 2 4 14h7l-1 8 9-12h-7Z"/>',
  dial: '<path d="M4 18a8 8 0 1 1 16 0"/><path d="m12 18 4-6"/>',
  sparkle: '<path d="M12 2l2.4 6.6L21 11l-6.6 2.4L12 20l-2.4-6.6L3 11l6.6-2.4Z"/>',
  keyboard:
    '<rect x="1" y="5" width="22" height="15" rx="2"/><path d="M5 10h2m3 0h2m3 0h2m-10 5h10"/>',
};
export function icon(name) {
  const e = document.createElement("i");
  e.className = "symbol";
  e.setAttribute("aria-hidden", "true");
  e.innerHTML =
    '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">' +
    (shapes[name] || shapes.file) +
    "</svg>";
  return e;
}
export function el(name, text, cls) {
  const e = document.createElement(name);
  if (text != null) e.textContent = text;
  if (cls) e.className = cls;
  return e;
}
export function button(text, action, symbol, cls = "") {
  const e = el("button", null, cls);
  e.type = "button";
  if (symbol) e.append(icon(symbol));
  if (text) e.append(document.createTextNode(text));
  e.onclick = action;
  return e;
}
// A held remote OK or primary pointer press performs one action; release cannot open the short-press menu.
export function onHold(button, action) {
  let timer, held = false;
  function cancel() { clearTimeout(timer); timer = undefined; }
  function begin() {
    cancel(); held = false;
    timer = setTimeout(() => {
      timer = undefined;
      if (!button.isConnected) return;
      held = true;
      action();
    }, 650);
  }
  button.addEventListener("pointerdown", event => { if (event.button === 0 && event.isPrimary) begin(); });
  for (const type of ["pointerup", "pointerleave", "pointercancel", "blur"]) button.addEventListener(type, cancel);
  // A touch release can synthesize its click on the dialog opened by the hold.
  button.addEventListener("touchend", event => {
    if (held && event.cancelable) event.preventDefault();
  }, {passive:false});
  const activation = event => event.key === "Enter" || event.key === " ";
  button.addEventListener("keydown", event => {
    if (!activation(event)) return;
    event.preventDefault(); event.stopPropagation();
    if (!event.repeat && timer === undefined) begin();
  });
  button.addEventListener("keyup", event => {
    if (!activation(event)) return;
    event.preventDefault(); event.stopPropagation();
    const short = timer !== undefined && !held;
    cancel(); held = false;
    if (short) button.click();
  });
  button.addEventListener("click", event => {
    if (held) { event.preventDefault(); event.stopImmediatePropagation(); held = false; }
  }, true);
  button.addEventListener("contextmenu", event => event.preventDefault());
  return button;
}
export function namedButton(label, action, symbol) {
  const e = button("", action, symbol);
  e.title = label;
  e.setAttribute("aria-label", label);
  return e;
}
export function badge(text, cls = "") {
  return el("span", text, "badge " + cls);
}
export function asset(file) {
  return new URL("./assets/" + file, import.meta.url).href;
}
export function isPackagedAsset(url) {
  return import.meta.url.startsWith("flux://app/") && url.href.startsWith("flux://app/assets/");
}
export function safeImage(s) {
  if (!s) return "";
  try {
    const u = new URL(s);
    return ["http:", "https:"].includes(u.protocol) || isPackagedAsset(u)
      ? u.href
      : "";
  } catch {
    return "";
  }
}
export function image(src, cls) {
  const e = el("img", null, cls);
  e.alt = "";
  e.referrerPolicy = "no-referrer";
  e.loading = "lazy";
  // Decoding happens off the main thread: on the boxes, a scroll does not wait for a logo.
  e.decoding = "async";
  e.onerror = () => e.remove();
  e.src = src;
  return e;
}
export function normalized(s) {
  return String(s || "")
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase();
}
// Keep only the last region selection for each immutable projection.
const groupsByList = new WeakMap();
export async function catalogGroups(items, selected, regionOf, pause, active) {
  if (!items) return { selected, regions:[], subset:[], counts:new Map() };
  const cached = groupsByList.get(items);
  if (cached && selected.length === cached.selected.length &&
      selected.every((code, index) => code === cached.selected[index])) return cached;
  const regions = new Set(), wanted = new Set(selected), counts = new Map();
  const subset = wanted.size ? [] : items;
  for (let n = 0; n < items.length; n++) {
    if (n && n % 1024 === 0) { await pause(); if (!active()) return; }
    const item = items[n], code = regionOf(item);
    regions.add(code);
    if (wanted.size && !wanted.has(code)) continue;
    if (wanted.size) subset.push(item);
    if (item.group) counts.set(item.group, (counts.get(item.group) || 0) + 1);
  }
  if (wanted.size && !subset.length) return catalogGroups(items, [], regionOf, pause, active);
  const result = { selected:selected.filter(code => regions.has(code)), regions:[...regions], subset, counts };
  groupsByList.set(items, result);
  return result;
}

// One screen owns one prefix and one sort. Typing supersedes a scan, not a
// sort still needed by the next letter. Only stable filters may reuse a prefix.
export function catalogSearch(catalog, kind, subset, pause, active, restrict) {
  let previous, sorting, revision = 0;
  return async (needle, order, accept) => {
    const request = ++revision;
    const current = () => request === revision && active();
    if (!current()) return;
    const preordered = subset === catalog?.byKind[kind] && (order === "az" || order === "recent");
    if (sorting?.order !== order) sorting = undefined;
    let base = subset;
    if (preordered) {
      if (!sorting) {
        const job = sorting = { order };
        job.rows = catalog.sortedKind(kind, order, pause, () => sorting === job && active());
      }
      base = await sorting.rows;
      if (!current()) return;
    }
    const extend = !accept && needle && previous?.base === base && needle.startsWith(previous.needle);
    const candidates = extend ? previous.matches : base;
    let matches = candidates;
    if (extend && needle === previous.needle) return { matches, preordered };
    if (needle || restrict || accept) {
      for (let at = 0; at < candidates.length; at++) {
        if (at && at % 768 === 0) { await pause(); if (!current()) return; }
        const item = candidates[at];
        if ((!extend && restrict && !restrict(item)) || (needle && !catalog.searchKey(item).includes(needle)) ||
            (accept && !accept(item))) {
          // Keep the original array until the first exclusion.
          if (matches === candidates) matches = candidates.slice(0, at);
        } else if (matches !== candidates) matches.push(item);
      }
    }
    previous = accept ? undefined : { base, needle, matches };
    return { matches, preordered };
  };
}

// A page keeps its storage namespace for its lifetime, including pagehide callbacks.
let storageProfile = "principal";
export function useStorageProfile(id) { storageProfile = id; }
export function profileStorageKey(key, profile = storageProfile) {
  const personal = ["collections", "sections", "raccourcis", "viewed", "progress", "recents",
    "earlierEpisodesAsked", "searches", "preferences", "remote-controls", "live-choices",
    "versions", "disabledShelves", "tracks", "trackChoices", "measuredDurations", "episodeRefs"].includes(key) || key.startsWith("regions.");
  return "flux.web." + (personal && profile !== "principal" ? "profile." + profile + "." : "") + key;
}
const nonemptyText = value => typeof value === "string" && value.length > 0;
const storedStrings = list => Array.isArray(list) ? list.filter(nonemptyText) : [];
export function storeGet(key, fallback) {
  try {
    const name = profileStorageKey(key), raw = localStorage.getItem(name);
    let kept;
    if (raw != null) kept = JSON.parse(raw);
    else if (storageProfile !== "principal" && name.startsWith("flux.web.profile.")) {
      const imported = localStorage.getItem("flux.web.import." + storageProfile);
      if (imported) kept = JSON.parse(imported)[key];
    }
    if (kept == null) return fallback;
    // Imported and local data must have the same shape. An array used as a
    // table would accept marks but silently lose them at the next write.
    if (fallback != null && (typeof kept !== typeof fallback || Array.isArray(kept) !== Array.isArray(fallback))) return fallback;
    if (key === "viewed") {
      // Portable history requires an ISO date with a four-digit year.
      for (const mark of Object.values(kept)) {
        if (mark?.time == null) continue;
        const time = typeof mark.time === "string" ? Number(mark.time) : mark.time;
        if (!Number.isFinite(time) || time < -62167219200000 || time >= 253402300800000) mark.time = 0;
      }
    }
    if (key === "collections" || key.startsWith("regions.")) {
      for (const id of Object.keys(kept)) kept[id] = storedStrings(kept[id]);
      if (key === "collections") kept.Favoris ||= [];
    }
    if (key === "searches" || key === "recents" || key === "raccourcis") return storedStrings(kept);
    return kept;
  } catch {
    return fallback;
  }
}
export function storePut(key, value) {
  try {
    localStorage.setItem(profileStorageKey(key), JSON.stringify(value));
    return true;
  } catch { return false; }
}
export function textCount(n, one, many) {
  return n.toLocaleString(interfaceLocale) + " " + uiText(n === 1 ? one : many);
}
export function setBackdrop(space, custom, original, portrait, fullWidth = 3840) {
  document.body.dataset.space = space;
  const wall = $("#wall");
  wall.classList.toggle("poster-wall", Boolean(portrait));
  if (!custom) {
    wall.replaceChildren();
    return;
  }
  const src = safeImage(custom);
  const current = wall.querySelector("img");
  // The same picture without its large version (Fluide) replaces one that has it.
  if (src && (current?.src !== src || Boolean(current?.srcset) !== Boolean(original))) {
    const photo = image(src);
    if (original) {
      photo.sizes = "100vw";
      photo.srcset = src + " 960w, " + original + " " + fullWidth + "w";
    }
    photo.loading = "eager";
    if (portrait) {
      const picture = el("picture");
      const source = el("source");
      source.media = "(orientation: portrait)";
      source.sizes = "100vw";
      source.srcset = portrait.small + " 720w, " + portrait.full + " 1080w";
      picture.append(source, photo);
      wall.replaceChildren(picture);
    } else wall.replaceChildren(photo);
  }
  else if (!src) wall.replaceChildren();
}
export function showDialog(d) {
  if (!d.open) d.showModal();
}
export function notice(title, text) {
  const d = $("#message-dialog"),
    box = $("#message-body");
  box.replaceChildren(
    el("h2", title),
    el("p", text),
    button(uiText("Fermer"), () => d.close()),
  );
  showDialog(d);
}
export function sample() {
  const groups = [
      "Actualités",
      "Cinéma",
      "Culture et découverte",
      "Jeunesse",
      "Musique",
      "Sports",
    ],
    names = [
      "Horizon",
      "Panorama",
      "Grand écran",
      "Découverte",
      "Évasion",
      "Scène",
    ];
  const titles = [
    "La dernière séance",
    "Au-delà des dunes",
    "Les lumières du port",
    "L’été suspendu",
    "Les passagers du ciel",
    "La ville endormie",
    "Sur la route du nord",
    "Le jardin des possibles",
    "Un monde à part",
    "Les jours bleus",
    "La mémoire des vagues",
    "Le grand départ",
  ];
  const items = Array.from({ length: 24 }, (_, i) => ({
    id: "demo-tv-" + i,
    title: names[i % 6] + " " + (i + 1),
    group: groups[i % 6],
    kind: "live",
    art: asset("demo/tv-" + i + ".png"),
    url: asset("direct.m3u8"),
  }));
  items.push(
    ...titles.map((title, i) => ({
      id: "demo-film-" + i,
      title,
      group: i % 2 ? "Cinéma · Classiques" : "Cinéma · Aventure",
      kind: "movie",
      art: asset("demo/film-" + i + ".png"),
      backdrop: i < 4 ? asset("demo/wide-" + i + ".png") : "",
      url: asset("cinema.mp4"),
      year: i % 4 === 1 ? "1994" : "2011",
      duration: "1 h 48",
      genre: "Aventure · Drame",
      synopsis:
        "Une équipe rejoint un observatoire isolé pour une dernière nuit sous les étoiles. Les souvenirs des voyageurs se croisent et font naître une nouvelle aventure.",
    })),
  );
  Object.assign(
    items.find((i) => i.id === "demo-film-0"),
    {
      director: "Alexandre Laurent",
      producer: "Marion Dumas",
      cast: [
        { name: "Camille Morel", role: "La projectionniste" },
        { name: "Gabriel Martin", role: "Le musicien" },
        { name: "Louise Perrin", role: "L’ancienne comédienne" },
      ],
    },
  );
  items.push({
    id: "demo-serie",
    title: "Les saisons",
    kind: "series",
    group: "Séries · Drame",
    art: asset("demo/series.png"),
    backdrop: asset("demo/wide-2.png"),
    year: "2014",
    genre: "Drame",
  });
  return {
    label: "Catalogue local de démonstration",
    type: "Fichier M3U",
    items,
    episodes: async () =>
      Array.from({ length: 192 }, (_, i) => ({
        id: "demo-ep-" + i,
        duration: "42 min",
        synopsis: "Épisode de démonstration locale.",
        kind: "episode",
        title: "Épisode " + ((i % 16) + 1),
        season: Math.floor(i / 16) + 1,
        episode: (i % 16) + 1,
        url: asset("series.mp4"),
      })),
  };
}

export function downloadsLink() {
  const link = el("a", uiText("Télécharger Dock IPTV"), "downloads-link");
  link.href = "./applications.html";
  link.target = "_blank";
  link.rel = "noopener";
  link.hidden = location.protocol === "flux:" || location.hostname === "appassets.androidplatform.net";
  return link;
}
