// What the home screen shows above its bar for the icon that is selected there: what was left
// unfinished and what has just come, the channels of the user, their lists, their searches, the
// pages of the settings. The same parts, in the same order, as HomeShelf.swift:
// "page d’accueil fais mieux que ça" (David, 3/12).
import { el, icon, normalized } from "./desktop.mjs";
import { comparable, readableName } from "./film-names.mjs";

export const limits = { resume: 5, newest: 16, channels: 12, lists: 8, listTitles: 8, queries: 8,
  // What was watched last of the kind asked for, and of each other kind beside it; the titles of one folder.
  watched: 12, beside: 6, folder: 24 };
const enough = 6, spare = 6;

// ---- The categories a home screen does not show of itself.
const adultWords = new Set(("xxx adult adults adulte adultes adulto adultos adulti porn porno hentai erotic erotica erotico " +
  "erotik erotique erotiques onlyfans 18plus xrated").split(" "));
const adultGroups = new Map();
export function isAdult(category) {
  const group = category || "";
  if (!adultGroups.has(group)) {
    const folded = normalized(group);
    adultGroups.set(group, /18\+|\+ ?18|x-rated/.test(folded) || (folded.match(/[\p{L}\p{N}]+/gu) || []).some(word => adultWords.has(word)));
  }
  return adultGroups.get(group);
}
/** The lines a provider writes between two groups of channels: "##### SPORT #####". */
export function isSeparator(name) {
  const marks = [...String(name || "").trim()].slice(0, 2);
  return marks.length === 2 && marks[0] === marks[1] && !/[\p{L}\p{N}]/u.test(marks[0]);
}

// ---- Choosing among a whole catalogue.
function distinct(items, limit) {
  const seen = new Set(), result = [];
  for (const item of items) {
    const name = comparable(readableName(item.title)) || item.id;
    if (seen.has(name)) continue;
    seen.add(name);
    result.push(item);
    if (result.length === limit) break;
  }
  return result;
}
/** Provider dates are the only evidence of a recent addition on the first observation. */
export function newest(items, { limit = limits.newest, pictures = true, accepts = () => true } = {}) {
  const kept = [], room = limit * spare;
  for (const item of items) {
    if (pictures && !item.art) continue;
    const number = Number.isFinite(item.added) && item.added > 0 ? item.added : -1;
    if (!(number >= 0) || (kept.length === room && number <= kept[room - 1].number)) continue;
    if (isAdult(item.group) || !accepts(item)) continue;
    let low = 0, high = kept.length;
    while (low < high) {
      const middle = (low + high) >> 1;
      if (number > kept[middle].number) high = middle; else low = middle + 1;
    }
    kept.splice(low, 0, { number, item });
    if (kept.length > room) kept.pop();
  }
  return distinct(kept.map(entry => entry.item), limit);
}
/** Titles of the day, spread over a list that does not say when they came: the same until tomorrow. */
export function ofTheDay(items, day, { limit = limits.newest, pictures = true, accepts = () => true } = {}) {
  const count = items.length;
  if (!count || limit < 1) return [];
  const step = Math.max(1, Math.floor(count / (limit * spare)));
  const offset = (((day % count) + count) % count) * 7 % count;
  const picked = [];
  for (let turn = 0; turn < Math.min(count, limit * spare); turn++) {
    const item = items[(offset + turn * step) % count];
    if ((item.art || !pictures) && !isAdult(item.group) && accepts(item)) picked.push(item);
  }
  return distinct(picked, limit);
}
/** What a list has to offer: with a picture unless it gives none, of the languages of the user
    unless there are hardly any. */
export function pickTitles(items, day, { limit = limits.newest, accepts } = {}) {
  let best = { items: [], newest: false };
  const floor = Math.min(enough, limit);
  for (const wanted of accepts ? [accepts, () => true] : [() => true]) {
    for (const pictures of [true, false]) {
      const latest = newest(items, { limit, pictures, accepts: wanted });
      if (latest.length >= floor) return { items: latest, newest: true };
      if (latest.length > best.items.length) best = { items: latest, newest: true };
      const today = ofTheDay(items, day, { limit, pictures, accepts: wanted });
      if (today.length >= floor) return { items: today, newest: false };
      if (today.length > best.items.length) best = { items: today, newest: false };
    }
  }
  return best;
}

// ---- What each destination shows.
/** Every title once, in the first group that has it. */
export function makeShelf(groups) {
  const seen = new Set();
  return groups.map(group => ({ ...group, tiles: group.tiles.filter(tile => !seen.has(tile.id) && seen.add(tile.id)) }))
    .filter(group => group.tiles.length);
}
const title = item => ({ id: item.id, item });
export function titleShelf(resume, pick) {
  return makeShelf([
    { part: "resume", shape: "cover", tiles: resume.slice(0, limits.resume) },
    { part: pick.newest ? "newest" : "discover", shape: "cover", tiles: pick.items.map(title) },
  ]);
}
/** Those watched last, the favourites, then those of a category. A column of two is never left half empty. */
export function channelShelf({ recent = [], favorites = [], category = [], name = "" }) {
  const seen = new Set(), chosen = [];
  const add = (items, limit) => {
    for (const item of items) if (chosen.length < limit && !seen.has(item.id)) { seen.add(item.id); chosen.push(item); }
  };
  add(recent, limits.channels / 2);
  add(favorites, limits.channels);
  const known = chosen.length > 0;
  add(recent, limits.channels);
  add(category, limits.channels);
  return makeShelf([{ part: known ? "channels" : "live", shape: "screen", name: known ? "" : name, tiles: wholeColumns(chosen).map(title) }]);
}
const wholeColumns = list => list.length > 1 && list.length % 2 ? list.slice(0, -1) : list;
const shapeOf = kind => kind === "live" ? "screen" : "cover";
/** What was watched last, each kind apart and the one asked for first; before it, what was left
    unfinished, which then stands there alone: "quand on survole les derniers regardé serie film ou tv
    on affiche en grand la liste des derniers vus" (David, 14/12). `seen`: tiles by kind. */
export function watchedShelf(seen, first = "", unfinished = []) {
  const begun = unfinished.slice(0, limits.watched), held = new Set(begun.map(tile => tile.id));
  const kinds = [first, "movie", "series", "live"].filter((kind, n, all) => kind && all.indexOf(kind) === n);
  return makeShelf([{ part: "resume", shape: "cover", tiles: begun }, ...kinds.map(kind => {
    const tiles = (seen[kind] || []).filter(tile => !held.has(tile.id)).slice(0, kind === first ? limits.watched : limits.beside);
    return { part: "watched", shape: shapeOf(kind), kind, tiles: kind === "live" ? wholeColumns(tiles) : tiles };
  })]);
}
/** What a folder of the dock keeps, by kind and in its order, then each folder beside it under its
    name: "quand on survole un dossier dans le dock on doit voir son contenu en grand aussi". */
export function folderShelf(items, inside = []) {
  const byKind = list => {
    const kinds = new Map();
    for (const item of list) {
      if (!kinds.has(item.kind)) kinds.set(item.kind, []);
      kinds.get(item.kind).push(title(item));
    }
    return [...kinds];
  };
  return makeShelf([
    ...byKind(items.slice(0, limits.folder)).map(([kind, tiles]) => ({ part: "kept", shape: shapeOf(kind), kind, tiles })),
    ...inside.slice(0, limits.lists).flatMap(folder => byKind(folder.items.slice(0, limits.listTitles))
      .map(([kind, tiles]) => ({ part: "list", shape: shapeOf(kind), kind, name: folder.name, key: folder.id + ":" + kind, tiles }))),
  ]);
}
export function categoryChannels(items, { seen = "", accepts = () => true, limit = limits.channels } = {}) {
  const groups = new Map();
  for (const item of items) {
    if (isSeparator(item.title) || isAdult(item.group)) continue;
    const list = groups.get(item.group || "");
    if (!list) groups.set(item.group || "", [item]);
    else if (list.length < limit) list.push(item);
  }
  const names = [], found = [];
  const add = name => {
    const list = groups.get(name);
    if (!list || names.includes(name)) return;
    names.push(name);
    found.push(...list.slice(0, limit - found.length));
  };
  if (seen && groups.has(seen)) add(seen);
  for (const name of [...groups.keys()].sort((a, b) => a.localeCompare(b, "fr")).slice(0, 200)) {
    if (found.length >= 8) break;
    if (name !== seen && accepts(groups.get(name)[0])) add(name);
  }
  return { name: names.length === 1 ? names[0] : "", items: found };
}
// A list can hold the whole catalogue. Keep only the first screenful of each kind.
export function favoritePreviews(keys, catalog, compare) {
  const groups = { live: [], movie: [], series: [] };
  for (const key of keys) {
    const item = catalog.get(key);
    if (!item || !Object.hasOwn(groups, item.kind)) continue;
    const group = groups[item.kind], limit = item.kind === "live" ? limits.channels : limits.listTitles;
    if (group.length === limit && compare(item.title, group[limit - 1].title) >= 0) continue;
    let low = 0, high = group.length;
    while (low < high) {
      const mid = (low + high) >> 1;
      if (compare(item.title, group[mid].title) < 0) high = mid;
      else low = mid + 1;
    }
    group.splice(low, 0, item);
    if (group.length > limit) group.pop();
  }
  return groups;
}
export function listShelf(lists) {
  return makeShelf(lists.filter(list => list.items.length).slice(0, limits.lists).map(list => ({
    part: "list", shape: list.kind === "live" ? "screen" : "cover", name: list.name, key: list.id,
    tiles: list.items.slice(0, limits.listTitles).map(title),
  })));
}
export function searchShelf(queries, pick) {
  return makeShelf([
    { part: "queries", shape: "plate", tiles: queries.slice(0, limits.queries).map(text => ({ id: "query-" + text, query: text })) },
    { part: pick.newest ? "newest" : "discover", shape: "cover", tiles: pick.items.map(title) },
  ]);
}
export function pageShelf(pages) {
  return makeShelf([{ part: "pages", shape: "plate", tiles: pages.map(([name, sign]) => ({ id: "page-" + name, page: name, sign })) }]);
}

// ---- The remote and the keys.
/** How many stand one above the other in the height of a cover. */
export const rowsOf = (shape, screens) => shape === "cover" ? 1 : shape === "plate" ? 2 : Math.max(1, screens);
/** Its tiles from left to right, each column from top to bottom; the first row holds the first tiles. */
export function columnsOf(group, screens) {
  const rows = rowsOf(group.shape, screens);
  const width = Math.ceil(group.tiles.length / rows);
  return Array.from({ length: width }, (_, column) => {
    const tiles = [];
    for (let at = column; at < group.tiles.length; at += width) tiles.push(group.tiles[at]);
    return tiles;
  });
}
/** Where an arrow leads: the id of a tile, or "above", "below", "stay". At an end of the shelf a
    fresh press comes to its other end, as it does along the bar. */
export function step(shelf, id, direction, screens, fresh = false) {
  const columns = shelf.flatMap(group => columnsOf(group, screens));
  for (let x = 0; x < columns.length; x++) {
    const y = columns[x].findIndex(tile => tile.id === id);
    if (y >= 0) return stepFrom(columns, x, y, direction, fresh);
  }
  return { to: "stay" };
}
function stepFrom(columns, x, y, direction, fresh) {
  const reach = index => ({ tile: columns[index][Math.min(y, columns[index].length - 1)].id });
  if (direction === "up") return y > 0 ? { tile: columns[x][y - 1].id } : { to: "above" };
  if (direction === "down") return y + 1 < columns[x].length ? { tile: columns[x][y + 1].id } : { to: "below" };
  if (direction === "back") return x > 0 ? reach(x - 1) : fresh && columns.length > 1 ? reach(columns.length - 1) : { to: "stay" };
  if (direction === "forward") return x + 1 < columns.length ? reach(x + 1) : fresh && columns.length > 1 ? reach(0) : { to: "stay" };
  return { to: "stay" };
}

// ---- Where they stand: the lengths of HomeShelfMetrics and HomeShelfPlace.
export function metrics(height, unit) {
  const cover = Math.round(height), row = Math.floor((cover - 26 * unit) / 2);
  const caption = text => 7 * unit + (18 + 15) * unit * text * 1.25 + unit;
  const screen = (tall, text) => ({ height: tall, width: Math.round(Math.max(1, tall - caption(text)) * 16 / 9), text });
  const small = screen(row, 1);
  const rows = small.width >= 250 * unit ? 2 : 1;
  return {
    unit, cover: { width: Math.round(cover * 2 / 3), height: cover }, rows,
    screen: rows === 2 ? small : screen(Math.floor(Math.min(cover, 284 * unit)), 1.28),
    plate: { width: Math.round(Math.max(250 * unit, small.width)), height: row },
  };
}
/** Between the line at the top of the screen and the icons of the bar at their largest; null where
    that leaves no room for a shelf. */
export function place({ top, foot, unit, width }) {
  const headline = 158 * unit, between = 26 * unit, heading = 52 * unit;
  const room = foot - 22 * unit - top - 8 * unit - headline - between - heading;
  const height = Math.min(430 * unit, room);
  if (height < 190 * unit || width < 300) return null;
  const free = Math.max(0, room - height);
  const headlineTop = top + 8 * unit + free * 0.4;
  return { metrics: metrics(height, unit), headlineTop, headlineHeight: headline, shelfTop: headlineTop + headline + between };
}

// ---- The screen.
/**
 * `act`: {open(tile, node), hold(tile), rest(tile, node), leave(), bar(), heading(group), face(tile, shape), star(tile)}.
 * Every tile is a button; the one the remote left stays the way in.
 */
export function mountHomeShelf(host, act) {
  const doc = host.ownerDocument, win = doc.defaultView;
  const strip = el("div", null, "home-strip");
  host.append(strip);
  let shelf = [], size, selected, nodes = new Map(), left = new Map(), room = "";
  const columns = [], positions = new Map();
  const rtl = () => doc.documentElement.dir === "rtl";

  function reveal(node, smooth) {
    const frame = strip.getBoundingClientRect(), box = node.getBoundingClientRect();
    const margin = parseFloat(win.getComputedStyle(strip).paddingLeft) || 0;
    const before = box.left - frame.left - margin, after = box.right - frame.right + margin;
    const by = before < 0 ? before : after > 0 ? after : 0;
    if (!by) return;
    const animate = smooth && doc.body.dataset.motion !== "off" && doc.body.dataset.quality !== "fluid" &&
      !doc.body.classList.contains("profile-reduce-motion") && !win.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
    strip.scrollBy({ left: by, behavior: animate ? "smooth" : "auto" });
  }
  function choose(tile) {
    const id = tile.id;
    if (selected === id) return;
    nodes.get(selected)?.classList.remove("selected");
    selected = id;
    const node = nodes.get(id);
    if (!node) return;
    node.classList.add("selected");
    left.set(room, id);
    act.rest(tile, node);
  }
  function leave() {
    if (selected == null) return;
    nodes.get(selected)?.classList.remove("selected");
    selected = undefined;
    act.leave();
  }
  function draw() {
    positions.clear();
    columns.length = 0;
    nodes = new Map();
    selected = undefined;
    const boxes = shelf.map(group => {
      const box = el("section", null, "home-group " + group.shape);
      const row = el("div", null, "home-columns");
      for (const column of columnsOf(group, size.rows)) {
        const stack = el("div", null, "home-column");
        const x = columns.push(column) - 1;
        for (const [y, tile] of column.entries()) {
          const node = act.button(tile, group.shape);
          positions.set(node, {x, y});
          node.classList.add("home-tile", group.shape);
          node.dataset.tile = tile.id;
          node.addEventListener("focus", () => choose(tile));
          node.addEventListener("pointermove", event => {
            if (event.pointerType !== "touch" && (event.movementX || event.movementY)) choose(tile);
          });
          nodes.set(tile.id, node);
          stack.append(node);
        }
        row.append(stack);
      }
      box.append(el("h2", act.heading(group)), row);
      return box;
    });
    strip.replaceChildren(...boxes);
  }
  const controller = {
    /** Shows the shelf of a destination. The same tiles keep their place and the focus. */
    show(nextRoom, next, nextSize) {
      const changed = nextRoom !== room;
      const holder = strip.contains(doc.activeElement) ? doc.activeElement.dataset.tile : undefined;
      const reuse = !changed && next === shelf && size?.rows === nextSize.rows;
      const offset = strip.scrollLeft;
      room = nextRoom; shelf = next; size = nextSize;
      const { cover, screen, plate, unit } = size;
      for (const [name, value] of Object.entries({ "cover-w": cover.width, "cover-h": cover.height, "screen-w": screen.width,
        "screen-h": screen.height, "plate-w": plate.width, "plate-h": plate.height, u: unit }))
        host.style.setProperty("--" + name, value + "px");
      host.style.setProperty("--screen-text", screen.text);
      if (reuse) {
        const kept = nodes.get(holder ?? left.get(room));
        if (kept) reveal(kept, false);
        return;
      }
      // A hovered tile can disappear without a pointerleave or a new focus.
      if (holder == null) leave();
      draw();
      strip.scrollLeft = changed ? 0 : offset;
      if (holder != null) {
        if (!controller.focus(holder)) act.bar();
        return;
      }
      const kept = nodes.get(left.get(room));
      if (changed && kept) reveal(kept, false);
    },
    get room() { return room; },
    /** The tile that the remote finds first on that shelf. */
    aim(name, id) { left.set(name, id); },
    get shown() { return nodes.size > 0; },
    node: id => nodes.get(id),
    /** The tile the remote left on this shelf, or the first one. */
    entry() { return nodes.get(left.get(room)) || nodes.values().next().value; },
    focus(id) {
      const node = nodes.get(id) || controller.entry();
      node?.focus({ preventScroll: true });
      if (node) reveal(node, false);
      return Boolean(node);
    },
    leave,
    handleKey(event) {
      const node = event.target.closest?.(".home-tile");
      if (!node || !strip.contains(node) || event.altKey || event.ctrlKey || event.metaKey) return false;
      const forward = rtl() ? "ArrowLeft" : "ArrowRight", backward = rtl() ? "ArrowRight" : "ArrowLeft";
      const direction = { ArrowUp: "up", ArrowDown: "down", [forward]: "forward", [backward]: "back" }[event.key];
      if (!direction) return false;
      event.preventDefault();
      event.stopPropagation();
      const position = positions.get(node);
      if (!position) return true;
      const next = stepFrom(columns, position.x, position.y, direction, !event.repeat);
      if (next.tile) {
        const target = nodes.get(next.tile);
        target.focus({ preventScroll: true });
        reveal(target, !event.repeat);
      } else if (next.to === "below") act.bar();
      return true;
    },
    clear() {
      const held = strip.contains(doc.activeElement);
      positions.clear(); columns.length = 0;
      leave(); shelf = []; room = ""; nodes = new Map(); strip.replaceChildren();
      if (held) act.bar();
    },
  };
  host.addEventListener("focusout", event => { if (!strip.contains(event.relatedTarget)) leave(); });
  host.addEventListener("pointerleave", () => { if (!strip.contains(doc.activeElement)) leave(); });
  return controller;
}

/** A name on a plate: a search sent before, a page of the settings. */
export function plateFace(sign, text) {
  const face = [icon(sign), el("strong", text)];
  return face;
}
