// Windows desktop only: the dock of the Mac application (FluxDock.swift), drawn with its own
// measures, magnifier, folders and menus. dock-sections.mjs hands it what the dock keeps when
// `globalThis.dockBar` exists; Android TV and Linux never load this file.
import { t } from "./interface-language.mjs";
import { deskWidth } from "./windows-remote.mjs";
import { button, el, icon, image, rooms, safeImage, textCount } from "./desktop.mjs";
import { deskScale } from "./windows-display.mjs";
import { bareTitle } from "./film-names.mjs";
import { keptEntry, restEntry } from "./dock-sections.mjs";
import { breaksOf, capacity, fitted, heroLimit, heroScale, largest, length, magnifier, measures, nameBottom, shrink, spring } from "./windows-loupe.mjs";
import { pixelIcon } from "./windows-pixels.mjs";
import { descendants, folderIcon, folderIcons, foldersIn, keysUnder, pathTo, sectionOf } from "./windows-shelves.mjs";

const kinds = { direct: "live", films: "movie", series: "series", recherche: "search", favoris: "favorites", reglages: "settings" };
const signs = { live: "live", movie: "movie", series: "series", search: "search", favorites: "star", settings: "gear" };
const outlines = { live: "tvline", movie: "filmline", series: "stackline", search: "search", favorites: "staroutline", settings: "gearoutline" };
const packs = { neon90: "neon-90", nightGlass: "verre-nocturne", artDeco: "art-deco", amber: "ambre", ceramic: "ceramique" };
const pixelated = new Set(["bevel", "eightColor", "fourColor", "greenDesk", "phosphor"]);
/** Corner of a picture in the skins, as a share of its side; the Flux themes keep that of the tile. */
const skinCorners = { tactile: .225, pebbles: .5, frost: .18, gel: .3, hills: .22, bevel: 0, eightColor: 0, fourColor: 0, greenDesk: 0, phosphor: 0 };
const positions = [["bottom", "En bas"], ["top", "En haut"], ["leading", "À gauche"], ["trailing", "À droite"]];
const zoomNames = [["off", "Aucune"], ["light", "Légère"], ["normal", "Normale"], ["strong", "Forte"], ["maximum", "Maximale"]];
const looks = [["ring", "Contour"], ["halo", "Halo"], ["lift", "Soulevé"]];
const families = [
  ["Flux", [["glass", "Verre"], ["vivid", "Couleurs"], ["smoked", "Fumé"], ["neon", "Néon"], ["floating", "Sans fond"]]],
  ["Téléphones et bureaux d’aujourd’hui", [["tactile", "Tactile"], ["pebbles", "Galets"], ["frost", "Givre"]]],
  ["Années 2000", [["gel", "Gélule"], ["hills", "Collines"]]],
  ["Rétro", [["bevel", "Biseaux"], ["eightColor", "Huit couleurs"], ["fourColor", "Quatre couleurs"], ["greenDesk", "Bureau vert"], ["phosphor", "Phosphore"]]],
  ["Illustrés", [["neon90", "Néon 90"], ["nightGlass", "Verre nocturne"], ["artDeco", "Art déco"], ["amber", "Verre ambré"], ["ceramic", "Bleu céramique"]]],
];
const px = value => value.toFixed(3) + "px";
const still = () => document.body.dataset.motion === "off" || matchMedia("(prefers-reduced-motion: reduce)").matches;
const noLoupe = () => document.body.dataset.quality === "fluid" || matchMedia("(prefers-reduced-motion: reduce)").matches;
const theme = () => document.body.dataset.dockTheme || "glass";
const counted = (key, count) => t(key).replace("%lld", count);

/** The picture of a title (FluxDockArt): a whole logo in its margins, a cover that fills its tile. */
function drawArt(title, side, corner, more = {}) {
  const box = el("span", null, "bar-art"), frame = el("span", null, "bar-picture");
  box.dataset.tint = title.kind;
  box.style.setProperty("--art", px(side));
  box.style.setProperty("--art-corner", px(corner));
  const src = safeImage(title.art);
  const sign = () => { const mark = icon(signs[title.kind]); if (title.missing) mark.classList.add("missing"); return mark; };
  if (src) {
    const picture = image(src);
    picture.loading = "eager";
    picture.decoding = "sync";
    picture.onerror = () => picture.replaceWith(sign());
    frame.classList.toggle("logo", title.kind === "live");
    frame.append(picture);
  } else frame.append(sign());
  box.append(frame);
  if (more.progress != null) {
    const line = el("i", null, "bar-progress"), done = el("i");
    done.style.width = `max(${px(Math.max(3, side * .075))}, ${Math.max(0, Math.min(1, more.progress)) * 100}%)`;
    line.append(done);
    box.append(line);
  }
  if (more.badge) box.append(el("b", more.badge, "bar-badge"));
  return box;
}
function drawFace(tile, look, m, chosen) {
  const face = el("span", null, "bar-face"), side = m.tile, pixels = pixelated.has(look);
  const corner = skinCorners[look] == null ? m.corner : skinCorners[look] * side;
  face.dataset.face = tile.kind === "destination" ? "room" : tile.covers ? "folder" : "title";
  if (tile.kind === "destination") {
    if (pixels) face.append(pixelIcon(tile.tint, look, chosen, side));
    else if (packs[look]) {
      const picture = image("./assets/dock/" + packs[look] + "-" + tile.tint + ".png");
      picture.loading = "eager";
      picture.onerror = () => picture.replaceWith(icon(signs[tile.tint]));
      face.append(picture);
    } else face.append(icon(look === "pebbles" && !chosen ? outlines[tile.tint] : signs[tile.tint]));
    // Frost lights its signs from above: the same one in white, fading downwards.
    if (look === "frost") { const pale = icon(signs[tile.tint]); pale.classList.add("pale"); face.append(pale); }
  } else if (tile.covers) {
    if (pixels && (tile.covers.length || tile.symbol === "folderfull")) {
      const back = pixelIcon("folder", look, chosen, side);
      back.classList.toggle("behind", tile.covers.length > 0);
      face.append(back);
    }
    const shown = tile.covers.slice(0, 3);
    for (let depth = shown.length - 1; depth >= 0; depth--) {
      const cover = drawArt(shown[depth], side * .66, corner * .55);
      cover.classList.add("bar-cover");
      cover.style.transform = `translate(${px((depth - (shown.length - 1) / 2) * side * .17)}, ${px(-depth * side * .035)}) scale(${1 - depth * .1})`;
      cover.style.opacity = 1 - depth * .16;
      face.append(cover);
    }
    if (!shown.length && !(pixels && tile.symbol === "folderfull")) face.append(icon(tile.symbol));
    if (tile.count > 0) face.append(el("b", String(tile.count), "bar-badge bar-count"));
  } else face.append(drawArt(tile.title, side, corner, tile));
  return face;
}

/** The dock as a screen draws it, with the destinations alone: the studio shows a theme on it before
    it is kept. `room`: the screen in front, whose icon is lit. */
export function dockSample(look, count, room) {
  const m = measures({ tv: deskScale(innerWidth, innerHeight) }), bar = el("span", null, "dock-sample"), dock = el("span", null, "dock-bar"), plate = el("i", null, "dock-plate");
  const names = Object.keys(kinds).slice(0, count), front = names.includes(room) ? room : "direct";
  for (const [name, value] of Object.entries({ "cell-w": m.width, "cell-h": m.height, "bar-tile": m.tile, "bar-glyph": m.glyph, "bar-corner": m.corner,
    "bar-name": m.name, "bar-gap": m.nameGap, "bar-radius": m.radius, "bar-center": m.tileCenter })) bar.style.setProperty("--" + name, px(value));
  bar.dataset.side = "bottom";
  bar.setAttribute("aria-hidden", "true");
  dock.dataset.skin = look;
  dock.classList.toggle("pack", look in packs);
  dock.style.width = px(length(m, names.length, 0, false));
  dock.style.height = px(m.height + m.pad * 2);
  if (look in packs) plate.style.setProperty("--plate", `url("./assets/dock/plate-${packs[look]}.png")`);
  plate.style.width = plate.style.height = "100%";
  dock.append(plate, ...names.map((name, at) => {
    const node = el("span", null, "dock-item"), chosen = name === front, tint = kinds[name];
    node.dataset.tint = tint;
    node.dataset.kind = "destination";
    node.classList.toggle("chosen", chosen);
    node.classList.toggle("keyed", chosen);
    node.style.transform = `translate(${px(m.pad + at * (m.width + m.spacing))}, ${px(m.pad)})`;
    node.append(el("i", null, "bar-halo"), drawFace({ kind: "destination", tint }, look, m, chosen), el("span", t(rooms[name].label), "bar-name"), el("i", null, "bar-mark"));
    return node;
  }));
  bar.append(dock);
  return bar;
}
/** Its names give up to a fifth of their size before they are cut, as those of the dock. */
export function fitSample(place) {
  for (const name of place.querySelectorAll(".dock-sample .bar-name"))
    if (name.clientWidth && name.scrollWidth > name.clientWidth) name.style.fontSize = `calc(var(--bar-name) * ${Math.max(.8, (name.clientWidth - 1) / name.scrollWidth).toFixed(3)})`;
}

/** A menu of the dock: rows, checks, families and the menus inside them. */
function openMenu(rows, x, y) {
  document.querySelector(".bar-menu")?.leave();
  const opener = document.activeElement, opened = [];
  const root = panel(rows);
  function panel(rows, parent) {
    const menu = el("div", null, "bar-menu");
    menu.setAttribute("role", "menu");
    const checks = rows.some(row => row.checked != null);
    for (const row of rows) {
      if (row === "-") { menu.append(el("hr")); continue; }
      if (row.heading) { menu.append(el("small", row.heading)); continue; }
      const key = button("", () => row.rows ? enter(row, key, true) : (leave(), row.run()));
      key.setAttribute("role", row.checked == null ? "menuitem" : "menuitemradio");
      if (checks) {
        const tick = el("i", null, "tick");
        if (row.checked) tick.append(icon("check"));
        key.append(tick);
        key.setAttribute("aria-checked", String(Boolean(row.checked)));
      }
      if (row.sign) key.append(icon(row.sign));
      key.append(el("span", row.label));
      if (row.rows) { key.append(icon("next")); key.setAttribute("aria-haspopup", "menu"); }
      key.onpointerenter = () => {
        key.focus({ preventScroll: true });
        clearTimeout(wait);
        wait = setTimeout(() => { closeAfter(menu); if (row.rows) enter(row, key); }, 120);
      };
      key.row = row;
      menu.append(key);
    }
    menu.parent = parent;
    opened.push(menu);
    document.body.append(menu);
    return menu;
  }
  let wait;
  function closeAfter(menu) { while (opened.length && opened.at(-1) !== menu) opened.pop().remove(); }
  function enter(row, key, inside) {
    const menu = key.closest(".bar-menu");
    closeAfter(menu);
    const next = panel(row.rows, key), from = key.getBoundingClientRect(), box = next.getBoundingClientRect();
    const right = from.right - 4 + box.width < innerWidth - 6 ? from.right - 4 : from.left + 4 - box.width;
    place(next, right, from.top - 5);
    if (inside) (next.querySelector('[aria-checked="true"]') || next.querySelector("button"))?.focus({ preventScroll: true });
  }
  function place(menu, left, top) {
    const box = menu.getBoundingClientRect();
    menu.style.left = px(Math.max(6, Math.min(left, innerWidth - box.width - 6)));
    menu.style.top = px(Math.max(6, Math.min(top, innerHeight - box.height - 6)));
  }
  function leave() {
    clearTimeout(wait);
    for (const menu of opened.splice(0)) menu.remove();
    removeEventListener("pointerdown", outside, true);
    removeEventListener("blur", leave);
    removeEventListener("resize", leave);
    removeEventListener("keydown", keys, true);
    if (opener?.isConnected && (document.activeElement === document.body || !document.activeElement)) opener.focus({ preventScroll: true });
  }
  const outside = event => { if (!event.target.closest?.(".bar-menu")) { leave(); if (event.button === 0) { event.preventDefault(); event.stopPropagation(); } } };
  function keys(event) {
    event.stopPropagation();
    if (["Tab", "Shift", "Control", "Alt", "Meta"].includes(event.key)) { if (event.key === "Tab") event.preventDefault(); return; }
    event.preventDefault();
    const menu = opened.at(-1), all = [...menu.querySelectorAll("button")], at = all.indexOf(document.activeElement);
    if (event.key === "ArrowDown") all[(at + 1) % all.length].focus();
    else if (event.key === "ArrowUp") all[(at - 1 + all.length) % all.length].focus();
    else if (event.key === "Home") all[0].focus();
    else if (event.key === "End") all.at(-1).focus();
    else if (event.key === "ArrowRight") { if (at >= 0 && all[at].row.rows) enter(all[at].row, all[at], true); }
    else if (event.key === "ArrowLeft" || event.key === "Escape") {
      if (menu.parent) { const key = menu.parent; opened.pop().remove(); key.focus(); } else if (event.key === "Escape") leave();
    } else if (event.key === "Enter" || event.key === " ") all[at]?.click();
  }
  root.leave = leave;
  place(root, x, y);
  addEventListener("pointerdown", outside, true);
  addEventListener("blur", leave);
  addEventListener("resize", leave);
  addEventListener("keydown", keys, true);
  root.tabIndex = -1;
  root.focus({ preventScroll: true });
}

/** One dock per page: what moves in it outlives the drawing of its icons. */
function createBar(dock) {
  const bar = dock.parentNode, plate = el("i", null, "dock-plate"), bubble = el("span", null, "bar-bubble");
  plate.setAttribute("aria-hidden", "true");
  bubble.setAttribute("aria-hidden", "true");
  const intensity = spring(0, .24, .8), keyed = spring(0, .28, .82);
  const kept = new Map();
  let ctx, all = [[]], hidden = [], tiles = [], rules = [], m, lens, side = "bottom", hero = false, vertical = false, signature = "";
  let pointer = 0, hovering = false, hovered = null, quiet = false, frame = 0, last = 0, drag = null, suppressed = false, fan = null;

  const opened = node => fan && !fan.closing && fan.anchor === node.tile.id;
  const keyIndex = () => {
    if (hovering || quiet || drag) return -1;
    if (fan && !fan.closing) return fan.keys ? tiles.findIndex(tile => tile.id === fan.anchor) : -1;
    return document.activeElement?.matches("#dock .dock-item:focus-visible") ? tiles.findIndex(tile => tile.node === document.activeElement) : -1;
  };

  /** A folder, with the titles it holds at any depth: what its icon counts and shows. */
  function folderTile(kept) {
    const titles = keysUnder(ctx.sections, kept.id).map(key => ctx.items.get(key)).filter(Boolean), inside = descendants(ctx.sections, kept.id).length;
    const section = { ...kept, items: titles, kind: titles[0]?.kind }, symbol = folderIcon(kept.symbol)?.[1];
    return { kind: "folder", id: "folder-" + kept.id, section, titles, count: titles.length, symbol: symbol || "folderfull", name: kept.name,
      full: [kept.name, textCount(titles.length, "titre", "titres"), ...(inside ? [textCount(inside, "dossier", "dossiers")] : [])].join(" · "), tint: "favorites",
      covers: symbol ? [] : titles.slice(0, 3), run: anchor => openFan(anchor) };
  }
  // ---- What the dock keeps, in the order of the Mac: the destinations, the open sections, the
  // titles watched last, then the folders and the lists.
  function collect() {
    const { roomButtons, sections, items, open, manage } = ctx;
    const title = (item, more) => ({ title: item, name: bareTitle(item.title), full: item.title, art: item.art, tint: item.kind, ...more });
    const groups = [roomButtons.map(node => {
      const room = node.dataset.room, name = node.getAttribute("aria-label");
      return { kind: "destination", id: "tab-" + room, room, own: node, name, full: name, tint: kinds[room] };
    })];
    const recents = [], folders = [], lists = [];
    for (const section of sections) {
      if (section.parentID) continue;
      if (section.folder) {
        if (section.personal) {
          const titles = section.items, count = section.total ?? titles.length, kind = { live: "TV", movie: "Films", series: "Séries" }[section.kind];
          lists.push({ kind: "stack", id: "folder-" + section.id, section, titles, count, symbol: section.sign || "star",
            name: section.name, full: [section.name, ...(kind ? [t(kind)] : []), textCount(count, "titre", "titres")].join(" · "), tint: "favorites",
            covers: titles.slice(0, 3), run: anchor => openFan(anchor) });
        } else folders.push(folderTile(section));
        continue;
      }
      const group = [];
      for (const key of section.keys) {
        const item = items.get(key);
        if (!item) continue;
        const more = { key, section, run: () => open(item), manage: () => manage(item) };
        if (section.id !== "activity") { group.push(title(item, { ...more, kind: "shortcut", id: "item-" + section.id + "-" + key })); continue; }
        const resume = section.resume?.key === key, badge = section.badges?.[key];
        recents.push(title(item, { ...more, kind: resume ? "resume" : "recent", id: (resume ? "resume-" : "recent-") + key, badge,
          ...(resume ? { progress: section.resume.progress, full: t("Reprendre « %@ »", item.title) } : {}) }));
      }
      if (section.id !== "activity") groups.push(group);
    }
    all = [...groups, recents, [...folders, ...lists]].filter(group => group.length);
  }

  // ---- Where everything stands at rest.
  function layout(force = false) {
    if (!ctx || !dock.isConnected) return;
    const body = document.body, tv = deskScale(innerWidth, innerHeight), width = deskWidth() - 56 * tv, height = innerHeight - 44 * tv;
    const prefs = ctx.prefs(), look = theme();
    hero = body.matches(".room-home:not(.is-welcome)");
    side = hero ? "bottom" : body.dataset.dockPosition || "bottom";
    vertical = side === "leading" || side === "trailing";
    const next = [deskWidth(), innerHeight, hero, side, look, prefs.magnify].join();
    if (!force && next === signature) return;
    signature = next;
    const count = all.reduce((sum, group) => sum + group.length, 0), destinations = all[0].length, room = roomFor(tv, width, height);
    let shown = { groups: all, hidden: [] };
    if (hero) {
      const more = ctx.recentCount() > 3, limit = Math.max(heroLimit({ tv, width, total: count, more }), destinations + 1);
      if (count > limit) {
        shown = fitted(all, limit, true);
        if (shown.groups.flat().length > limit) shown = fitted(all, limit);
      }
    } else {
      const most = Math.min(vertical ? 9 : 12, capacity(tv, room, breaksOf(all).length, vertical));
      if (count > most) shown = fitted(all, Math.max(most, destinations + 1));
    }
    const groups = shown.groups.filter(group => group.length), breaks = breaksOf(groups);
    hidden = shown.hidden;
    tiles = groups.flat().map(tile => tile.kind === "more" ? overflow() : tile);
    m = hero ? measures({ tv, hero: heroScale({ tv, count: tiles.length, breaks: breaks.length, width, height, zoom: prefs.magnify }) })
      : measures({ tv, shrink: shrink(tv, room, tiles.length, breaks.length, vertical) });
    lens = magnifier({ count: tiles.length, cell: vertical ? m.height : m.width, spacing: m.spacing, breaks, gap: m.gap, maximum: largest(prefs.magnify, m.base) });
    lens.breaks = breaks;
    draw(look);
    paint();
  }
  function roomFor(tv, width, height) {
    const growth = measures({ tv }).growth, pt = 1.35 * tv;
    return Math.max(0, vertical ? height - 2 * (75 * pt + growth) : side === "top" ? width - 48 * pt - 2 * growth : width - 2 * (154 * pt + growth));
  }
  function overflow() {
    const titles = hidden.filter(tile => tile.title).map(tile => tile.title);
    return { kind: "more", id: "more", name: t("Autres"), full: t("Autres raccourcis"), tint: "favorites", symbol: "ellipsis", covers: titles.slice(0, 3),
      count: hidden.length, run: anchor => openFan(anchor) };
  }

  function draw(look) {
    const focused = document.activeElement, held = dock.contains(focused) ? focused.tile?.id : null;
    const set = (name, value) => bar.style.setProperty(name, px(value));
    for (const [name, value] of Object.entries({ tv: m.tv, "cell-w": m.width, "cell-h": m.height, "bar-tile": m.tile, "bar-glyph": m.glyph, "bar-corner": m.corner,
      "bar-name": m.name, "bar-gap": m.nameGap, "bar-radius": m.radius, "bar-rule": m.rule, "bar-pad": m.pad, "bar-side": m.side, "bar-side-gap": m.sideGap,
      "bar-center": m.tileCenter })) set("--" + name, value);
    bar.dataset.side = side;
    bar.classList.toggle("hero", hero);
    dock.classList.add("dock-bar");
    dock.dataset.skin = look;
    dock.classList.toggle("pack", look in packs);
    const along = length(m, tiles.length, lens.breaks.length, vertical), across = (vertical ? m.width : m.height) + m.pad * 2;
    dock.style.width = px(vertical ? across : along);
    dock.style.height = px(vertical ? along : across);
    document.body.style.setProperty("--dock-width", px(vertical ? across : along));
    document.body.style.setProperty("--dock-height", px(vertical ? along : across));
    if (look in packs) plate.style.setProperty("--plate", `url("./assets/dock/plate-${packs[look]}.png")`);
    rules = lens.breaks.map(() => { const rule = el("i", null, "dock-rule"); rule.setAttribute("aria-hidden", "true"); return rule; });
    for (const tile of tiles) dress(tile, look);
    const nodes = [plate, ...rules, ...tiles.map(tile => tile.node)];
    if (dock.childNodes.length !== nodes.length || nodes.some((node, at) => dock.childNodes[at] !== node)) dock.replaceChildren(...nodes);
    if (bubble.parentNode !== bar) bar.append(bubble);
    if (held && !dock.contains(document.activeElement)) (tiles.find(tile => tile.id === held) || tiles.at(-1))?.node.focus({ preventScroll: true });
    for (const tile of tiles) fitName(tile);
  }
  const keptOf = tile => tile.kind === "more" ? restEntry(hidden.map(other => ({ kept: keptOf(other) }))) : keptEntry(tile.section, tile.key, ctx.items);
  function dress(tile, look) {
    let node = tile.own || kept.get(tile.id);
    if (!node) {
      node = button("", event => { if (!event.defaultPrevented) node.tile.run(node); }, null, "dock-item dock-shortcut");
      kept.set(tile.id, node);
    }
    const chosen = tile.own ? !hero && node.hasAttribute("aria-current") : Boolean(fan && fan.anchor === tile.id);
    const sign = JSON.stringify([look, m.tile, m.name, chosen, tile.name, tile.full, tile.art, tile.badge, tile.progress, tile.count, tile.symbol, tile.covers?.map(item => item.art)]);
    tile.node = node;
    node.tile = tile;
    node.kept = tile.own ? undefined : keptOf(tile);
    if (!node.focusing) node.focusing = spring(1, .25, .85);
    if (!node.sliding) node.sliding = spring(0, .3, .82);
    if (node.sign === sign) return;
    node.sign = sign;
    node.dataset.tint = tile.tint;
    node.dataset.kind = tile.kind;
    node.draggable = false;
    node.ondragstart = event => event.preventDefault();
    node.classList.toggle("chosen", chosen);
    node.setAttribute("aria-label", tile.own ? tile.name : tile.title ? tile.title.title : tile.name);
    if (tile.own) node.title = tile.name;
    const halo = el("i", null, "bar-halo"), mark = el("i", null, "bar-mark");
    node.replaceChildren(halo, drawFace(tile, look, m, chosen), el("span", tile.name, "bar-name"), mark);
  }
  // The names are measured with the font of the application, which may arrive after the first drawing.
  document.fonts?.ready.then(() => {
    for (const tile of tiles) {
      const name = tile.node.querySelector(".bar-name");
      name.fitted = null;
      name.textContent = tile.name;
      name.style.fontSize = "";
      name.classList.remove("cut");
      fitName(tile);
    }
  });
  /** The name of a destination gives up to a fifth of its size before it is cut; that of a title
      ends on its last whole letter, without the space before the dots. */
  function fitName(tile) {
    const name = tile.node.querySelector(".bar-name");
    if (name.fitted === tile.node.sign) return;
    name.fitted = tile.node.sign;
    const room = name.clientWidth, asked = name.scrollWidth;
    if (asked <= room || !room) return;
    if (tile.own) { name.style.fontSize = `calc(var(--bar-name) * ${Math.max(.8, (room - 1) / asked).toFixed(3)})`; return; }
    const range = document.createRange(), text = name.firstChild;
    range.selectNodeContents(name);
    const unit = asked / range.getBoundingClientRect().width, left = room - m.name * .9;
    let kept = text.length;
    do { range.setEnd(text, --kept); } while (kept > 1 && range.getBoundingClientRect().width * unit > left);
    name.textContent = tile.name.slice(0, kept).trimEnd() + "…";
    name.classList.add("cut");
  }

  // ---- What moves.
  function paint() {
    if (!m || !tiles.length) return;
    const key = keyIndex(), at = hovering || key < 0 ? pointer : keyed.value;
    const now = lens.layout(at, intensity.value), origin = { bottom: "50% 100%", top: "50% 0", leading: "0 50%", trailing: "100% 50%" }[side];
    const base = length(m, tiles.length, lens.breaks.length, vertical), stretch = now.trailing - now.leading;
    plate.style[vertical ? "top" : "left"] = px(now.leading);
    plate.style[vertical ? "height" : "width"] = px(base + stretch);
    plate.style[vertical ? "left" : "top"] = "0";
    plate.style[vertical ? "width" : "height"] = "100%";
    const center = index => lens.center(index) + now.offsets[index], half = index => lens.length && (vertical ? m.height : m.width) * now.scales[index] / 2;
    lens.breaks.forEach((index, n) => {
      const along = m.pad + (center(index - 1) + half(index - 1) + center(index) - half(index)) / 2, across = m.pad + (vertical ? m.width / 2 : m.tileCenter);
      rules[n].style.transform = `translate(${px(vertical ? across : along)}, ${px(vertical ? along : across)}) translate(-50%,-50%)`;
    });
    tiles.forEach((tile, index) => {
      const node = tile.node, lifted = drag?.tile === tile;
      const shift = m.pad + lens.start(index) + (lifted ? drag.shift : now.offsets[index] + node.sliding.value);
      const scale = (lifted ? 1.1 : now.scales[index]) * node.focusing.value;
      node.style.transformOrigin = origin;
      node.style.transform = `translate(${px(vertical ? m.pad : shift)}, ${px(vertical ? shift : m.pad)}) scale(${scale.toFixed(4)})`;
      node.style.zIndex = lifted ? 1000 : Math.round(now.scales[index] * 100);
      node.classList.toggle("lifted", lifted);
      node.classList.toggle("keyed", index === key && !fan);
    });
    const named = fan || drag || hero ? null : hovering ? tiles.find(tile => tile.id === hovered && !tile.own) : key >= 0 && !tiles[key].own ? tiles[key] : null;
    bubble.classList.toggle("shown", Boolean(named));
    if (named) {
      const index = tiles.indexOf(named), rise = (vertical ? m.width : m.height) * (now.scales[index] - 1) + m.name * 1.1;
      if (bubble.textContent !== named.full) bubble.textContent = named.full;
      anchorTo(bubble, m.pad + center(index), rise, true);
    }
    if (fan) {
      const index = tiles.findIndex(tile => tile.id === fan.anchor);
      if (index >= 0) anchorTo(fan.dialog, m.pad + center(index), m.clearance + (vertical ? m.width : m.height) * Math.max(0, now.scales[index] - 1), false);
    }
  }
  /** FluxDockAnchored: over an icon, its edge on the one given, outside the plate. */
  function anchorTo(node, along, rise, centred) {
    const box = dock.getBoundingClientRect(), wide = node.offsetWidth, tall = node.offsetHeight;
    let x, y;
    if (vertical) {
      x = side === "leading" ? box.left + m.pad + m.width + rise : box.left + m.pad - rise - wide;
      y = box.top + along + (centred ? -tall / 2 : m.height / 2 - tall);
    } else {
      x = box.left + along + (centred ? -wide / 2 : m.width / 2 - wide);
      y = side === "top" ? box.top + m.pad + m.height + rise : box.top + m.pad - rise - tall;
    }
    if (centred) x = Math.max(6, Math.min(x, deskWidth() - wide - 6));
    node.style.left = px(x);
    node.style.top = px(y);
  }
  function wake() {
    const key = keyIndex(), prefs = ctx?.prefs(), loupe = prefs && prefs.magnify !== "off" && !drag && !noLoupe() && (hovering || key >= 0);
    intensity.to(loupe ? 1 : 0);
    if (key >= 0) {
      // The loupe opens on the icon of the keyboard; it travels from one to the next.
      if (!intensity.value) keyed.set(lens.center(key)); else keyed.to(lens.center(key));
      pointer = lens.center(key);
    }
    tiles.forEach((tile, index) => tile.node.focusing.to(index === key && !fan ? hero ? 1.06 : 1.12 : 1));
    if (still()) {
      intensity.set(intensity.target);
      keyed.set(keyed.target);
      for (const tile of tiles) { tile.node.focusing.set(tile.node.focusing.target); tile.node.sliding.set(0); }
    }
    if (!frame) { last = 0; frame = requestAnimationFrame(tick); }
  }
  function tick(time) {
    frame = 0;
    const seconds = last ? Math.min(.064, (time - last) / 1000) : 1 / 60, moving = [intensity, keyed, ...tiles.flatMap(tile => [tile.node.focusing, tile.node.sliding])];
    last = time;
    for (const value of moving) if (!value.still) value.step(seconds);
    paint();
    if (moving.some(value => !value.still)) frame = requestAnimationFrame(tick);
  }

  // ---- The pointer. The magnifier starts on the plate and follows in the room where icons grow.
  function track(event) {
    if (!m || event.pointerType === "touch" || !dock.isConnected || document.querySelector(".bar-menu")) return;
    // The button let go outside the window.
    if (drag && !(event.buttons & 1)) { drop(); return; }
    if (drag) { pull(event); return; }
    // A sheet or the player stands over the dock.
    if (document.querySelector("dialog[open]:not(.bar-fan)")) { rest(); return; }
    const box = dock.getBoundingClientRect();
    if (!box.width) { rest(); return; }
    const along = (vertical ? event.clientY - box.top : event.clientX - box.left) - m.pad;
    const across = vertical ? event.clientX - box.left : event.clientY - box.top, thick = (vertical ? m.width : m.height) + m.pad * 2;
    const outward = side === "bottom" || side === "trailing" ? [-m.growth, thick] : [0, thick + m.growth];
    const near = along >= -m.pad - m.growth && along <= lens.length + m.pad + m.growth && across >= outward[0] && across <= outward[1];
    const onPlate = across >= 0 && across <= thick && along >= -m.pad && along <= lens.length + m.pad && event.target.closest?.("#desk-bar");
    if (!near || !hovering && !onPlate) { rest(); return; }
    pointer = along;
    quiet = true;
    hovering = true;
    const tile = tiles[lens.index(along)];
    if (tile?.id !== hovered) { hovered = tile?.id; if (tile && !fan) ctx.hover(tile.node); }
    wake();
  }
  function rest() {
    if (!hovering) return;
    hovering = false;
    hovered = null;
    wake();
  }
  addEventListener("pointermove", track, { passive: true });
  document.documentElement.addEventListener("pointerleave", rest);
  addEventListener("blur", rest);
  addEventListener("keydown", () => { if (quiet) { quiet = false; hovering = false; hovered = null; if (dock.contains(document.activeElement) || fan) wake(); } }, true);

  // ---- An icon dragged among those of its own kind.
  function runOf(index) {
    const tile = tiles[index], mate = other => tile.own ? other?.own : tile.kind === "shortcut" && other?.kind === "shortcut" && other.section.id === tile.section.id;
    if (!mate(tile)) return null;
    let lower = index, upper = index;
    while (mate(tiles[lower - 1])) lower--;
    while (mate(tiles[upper + 1])) upper++;
    return [lower, upper];
  }
  let press = null;
  dock.addEventListener("pointerdown", event => {
    const node = event.target.closest(".dock-item");
    if (event.button === 0 && event.pointerType !== "touch" && node?.tile) press = { tile: node.tile, at: vertical ? event.clientY : event.clientX };
  });
  function pull(event) {
    const moved = (vertical ? event.clientY : event.clientX) - drag.at, index = tiles.indexOf(drag.tile);
    const wanted = Math.max(drag.run[0], Math.min(drag.run[1], Math.round(drag.from + moved / lens.pitch)));
    if (wanted !== index) {
      const before = new Map(tiles.map((tile, at) => [tile, lens.start(at)]));
      tiles.splice(index, 1);
      tiles.splice(wanted, 0, drag.tile);
      tiles.forEach((tile, at) => { if (tile !== drag.tile) tile.node.sliding.push(before.get(tile) - lens.start(at)); });
    }
    drag.shift = moved - (lens.start(wanted) - lens.start(drag.from));
    wake();
  }
  addEventListener("pointermove", event => {
    if (!press || drag || !(event.buttons & 1)) return;
    if (Math.abs((vertical ? event.clientY : event.clientX) - press.at) < 12) return;
    const from = tiles.indexOf(press.tile), run = from < 0 ? null : runOf(from);
    if (!run || run[0] === run[1]) { press = null; return; }
    if (fan) closeFan();
    drag = { tile: press.tile, at: press.at, from, run, shift: 0 };
    hovering = false;
    hovered = null;
    suppressed = true;
    getSelection()?.removeAllRanges();
    pull(event);
  }, true);
  function drop() {
    press = null;
    if (suppressed) setTimeout(() => { suppressed = false; }, 200);
    if (!drag) return;
    const { tile, shift, from, run } = drag;
    drag = null;
    tile.node.sliding.set(shift);
    tile.node.sliding.to(0);
    wake();
    if (tiles.indexOf(tile) === from) return;
    const order = tiles.slice(run[0], run[1] + 1);
    // The icon lands before the dock is written again.
    setTimeout(() => tile.own ? ctx.orderRooms(order.map(one => one.room)) : ctx.orderKeys(tile.section.id, order.map(one => one.key)), still() ? 0 : 320);
  }
  addEventListener("pointerup", drop, true);
  addEventListener("pointercancel", drop, true);
  dock.addEventListener("click", event => {
    if (suppressed) { event.preventDefault(); event.stopPropagation(); return; }
    const node = event.target.closest(".dock-item");
    if (fan && !fan.closing && node) {
      const same = fan.anchor === node.tile.id;
      closeFan();
      if (same) { event.preventDefault(); event.stopPropagation(); }
    }
  }, true);

  // ---- The folders: their titles rise from their icon, each with its name beside it.
  function fanRoom() {
    const tv = m.tv, pt = 1.35 * tv, height = innerHeight - 44 * tv;
    if (hero) {
      const plateTop = height - m.edge - m.height - 2 * m.pad, foot = plateTop + m.pad - m.clearance - m.height * (largest(ctx.prefs().magnify, m.base) - 1);
      return Math.max(2, Math.min(8, Math.floor((foot - 74 * pt + m.sideGap) / (m.side + m.sideGap)) - 1));
    }
    const own = measures({ tv }), thick = own.height + own.pad * 2 + own.edge + 16 * pt;
    return Math.max(3, Math.min(8, Math.floor((height - thick - 120 * pt) / (own.side + own.sideGap)) - 1));
  }
  function fanRows() {
    const anchor = tiles.find(tile => tile.id === fan.anchor), shown = fan.inside || anchor, room = fanRoom(), more = t("Tout afficher · %lld de plus");
    const titled = tile => ({ name: tile.title.title, title: tile.title, run: () => { closeFan(); tile.run(); }, manage: () => { closeFan(); tile.manage(); } });
    const listed = item => ({ name: item.title, title: item, run: () => { closeFan(); ctx.open(item); }, manage: () => { closeFan(); ctx.manage(item); } });
    const back = { name: fan.page ? t("Précédents") : t("Retour"), sign: "back", run: () => { if (fan.page) fan.page--; else { fan.inside = null; fan.page = fan.outside || 0; } fillFan(); } };
    const favorites = { name: t("Voir dans Favoris"), sign: "starbox", run: () => { closeFan(); ctx.openFolder(shown.section); } };
    const turn = (name, sign) => ({ name, sign, run: () => { fan.page++; fillFan(); } });
    if (shown.kind === "more") {
      const each = Math.max(1, room - 1), slice = hidden.slice(fan.page * each, (fan.page + 1) * each), rest = Math.max(0, hidden.length - (fan.page + 1) * each);
      const rows = slice.map(tile => tile.title ? titled(tile) : { name: tile.name + " · " + tile.count, folder: tile, run: () => { fan.outside = fan.page; fan.inside = tile; fan.folder = null; fan.page = 0; fillFan(); } });
      const kept = hidden.find(tile => tile.kind === "shortcut") || hidden.find(tile => tile.kind === "folder");
      const end = rest ? turn(counted("Suite · %lld de plus", rest), "upcircle")
        : kept ? { ...favorites, run: () => { closeFan(); ctx.openFolder({ ...kept.section, kind: kept.title?.kind }); } }
          : { name: t("Raccourcis et dossiers"), sign: "sliders", run: () => { closeFan(); ctx.settings(); } };
      return [...(fan.page ? [back] : []), ...rows, end];
    }
    if (shown.kind === "stack") {
      const rows = shown.titles.slice(0, fan.inside ? room - 1 : room).map(listed), rest = Math.max(0, shown.count - rows.length);
      return [...(fan.inside ? [back] : []), ...rows, { ...favorites, name: rest ? more.replace("%lld", rest) : rows.length ? t("Ouvrir la liste") : t("Liste vide · l’ouvrir"), sign: "outbox" }];
    }
    // The folders it holds, then its own titles; inside another folder, the first row leads back to it.
    const inner = fan.folder && pathTo(ctx.sections, fan.folder).some(one => one.id === shown.section.id) ? sectionOf(ctx.sections, fan.folder) : null;
    const kept = inner || sectionOf(ctx.sections, shown.section.id) || shown.section;
    const content = [...foldersIn(ctx.sections, kept.id).map(one => ({ name: one.name, folder: folderTile(one), id: one.id, run: () => { fan.folder = one.id; fan.page = 0; fillFan(); } })),
      ...kept.keys.map(key => ctx.items.get(key)).filter(Boolean).map(listed)];
    const paged = Boolean(fan.inside || inner) || content.length > room, each = Math.max(2, room - (paged ? 1 : 0));
    const slice = content.slice(fan.page * each, (fan.page + 1) * each), rest = Math.max(0, content.length - (fan.page + 1) * each);
    const up = inner && !fan.page ? { name: sectionOf(ctx.sections, inner.parentID)?.name || t("Retour"), sign: "back", run: () => {
      fan.folder = inner.parentID === shown.section.id ? null : inner.parentID;
      // Back on the row of the folder that was left.
      fillFan(false, inner.id);
    } } : back;
    const whole = { ...favorites, run: () => { closeFan(); ctx.openFolder(inner ? folderTile(inner).section : shown.section); } };
    return [...(fan.page || fan.inside || inner ? [up] : []), ...slice, rest ? { ...whole, name: more.replace("%lld", rest) } : whole];
  }
  /** Samples of a spring from one drawing to another, for the rows that fly from their icon. */
  function fly(node, index, from, to, folded, done) {
    const count = node.parentNode.childElementCount;
    if (still()) { if (done) done(); return; }
    const move = spring(0, .36, .74), frames = [];
    move.to(1);
    const at = progress => {
      const value = name => from[name] + (to[name] - from[name]) * progress;
      return { transform: `translate(${px(value("x"))}, ${px(value("y"))}) scale(${Math.max(.01, value("s")).toFixed(4)})`, opacity: Math.max(0, Math.min(1, value("o"))) };
    };
    for (let n = 0; n <= 36; n++) { frames.push(at(move.value)); move.step(1 / 60); }
    frames.push(at(1));
    const flight = node.animate(frames, { duration: 617, delay: folded ? (count - 1 - index) * 14 : index * 30, fill: "backwards", easing: "linear" });
    if (folded) flight.effect.updateTiming({ fill: "both" });
    if (done) flight.finished.then(done, done);
  }
  const curve = index => vertical ? 0 : Math.min(m.side * .55, index * index * m.side * .026);
  function folded(index) {
    const pitch = m.side + m.sideGap, back = index * pitch + m.side * .75;
    const [x, y] = { top: [0, -back], leading: [-m.side, index * pitch], trailing: [m.side, index * pitch], bottom: [0, back] }[side];
    return { x, y, s: .34, o: .02 };
  }
  const flat = index => ({ x: curve(index), y: 0, s: 1, o: 1 });
  function fillFan(first = false, wanted = null) {
    const rows = fanRows(), { dialog } = fan, focusable = dialog.contains(document.activeElement) || first;
    const nodes = rows.map((row, index) => {
      const key = button("", event => { event.stopPropagation(); row.run(); }, null, "bar-row"), line = el("span", null, "bar-line"), box = el("span", null, "bar-slot");
      if (row.title) box.append(drawArt(row.title, m.side, m.corner * .9));
      else {
        const sign = el("span", null, "bar-sign");
        if (row.folder) {
          sign.classList.add("bar-inner");
          sign.append(row.folder.covers.length ? drawArt(row.folder.covers[0], m.side * .62, m.corner * .5) : icon(row.folder.symbol));
          const round = el("i", null, "bar-more");
          round.append(icon("next"));
          sign.append(round);
        } else { sign.append(icon(row.sign)); if (row.sign === "back") sign.classList.add("bar-back"); }
        box.append(sign);
      }
      const name = el("span", row.name, "bar-line-name");
      name.dir = "auto";
      line.append(name, box);
      key.append(line);
      key.setAttribute("aria-label", row.name);
      key.style.transform = `translate(${px(curve(index))}, 0)`;
      if (row.manage) {
        const manage = event => { event.preventDefault(); event.stopPropagation(); row.manage(); };
        key.oncontextmenu = event => { event.preventDefault(); event.stopPropagation(); openMenu([{ label: t("Favoris, listes et dock"), run: row.manage }], event.clientX, event.clientY); };
        key.onkeydown = event => { if (["Delete", "Backspace"].includes(event.key)) manage(event); };
      }
      return key;
    });
    // The first title stands nearest to its icon.
    dialog.replaceChildren(...(side === "top" ? nodes : [...nodes].reverse()));
    nodes.forEach((node, index) => fly(node, index, folded(index), flat(index), false));
    fan.nodes = nodes;
    // Back goes up one step in the folder before it closes it.
    fan.back = rows[0].sign === "back" ? rows[0].run : null;
    paint();
    const left = wanted ? rows.findIndex(row => row.id === wanted) : -1;
    if (focusable) nodes[left >= 0 ? left : rows[0].sign === "back" && nodes.length > 1 ? 1 : 0].focus({ preventScroll: true });
  }
  function openFan(anchor) {
    if (fan && !fan.closing) { closeFan(); return; }
    document.querySelector("dialog.bar-fan")?.remove();
    document.querySelector(".bar-veil")?.remove();
    const keys = anchor.matches(":focus-visible") && !quiet;
    const dialog = el("dialog", null, "dock-fan bar-fan"), veil = el("div", null, "bar-veil");
    dialog.setAttribute("aria-label", anchor.tile.name);
    dialog.setAttribute("aria-modal", "true");
    const mine = fan = { anchor: anchor.tile.id, dialog, veil, page: 0, inside: null, keys, nodes: [], closing: false };
    dialog.stepBack = () => { if (!fan?.back) return false; fan.back(); return true; };
    veil.onpointerdown = event => { event.preventDefault(); closeFan(); };
    veil.oncontextmenu = event => event.preventDefault();
    dialog.addEventListener("keydown", event => {
      fan && (fan.keys = true);
      if (event.key === "Escape") { event.preventDefault(); event.stopPropagation(); if (!dialog.stepBack()) closeFan(); }
      else if (event.key === "Tab") event.preventDefault();
      else wake();
    });
    dialog.addEventListener("close", () => { if (fan === mine) folding(); });
    bar.prepend(veil);
    bar.append(dialog);
    document.body.classList.add("dock-fanned");
    dialog.show();
    requestAnimationFrame(() => veil.classList.add("shown"));
    draw(theme());
    fillFan(true);
    wake();
  }
  function closeFan() { if (fan && !fan.closing) fan.dialog.open ? (folding(), fan?.dialog.close()) : folding(); }
  /** The rows go back into their icon once nothing depends on them any more. */
  function folding() {
    if (!fan || fan.closing) return;
    const mine = fan, { dialog, veil, nodes } = mine;
    mine.closing = true;
    document.body.classList.remove("dock-fanned");
    veil.classList.remove("shown");
    veil.style.pointerEvents = "none";
    dialog.classList.add("closing");
    dialog.inert = true;
    const held = dialog.contains(document.activeElement), opener = tiles.find(tile => tile.id === mine.anchor)?.node;
    const gone = () => { dialog.remove(); veil.remove(); if (fan === mine) { fan = null; draw(theme()); wake(); } };
    if (still() || !nodes.length) gone();
    else nodes.forEach((node, index) => fly(node, index, flat(index), folded(index), true, index ? null : gone));
    if (held) opener?.focus({ preventScroll: true });
    wake();
  }

  // ---- The menu of the right button: what its icon offers, then the dock itself.
  function menuOf(tile) {
    const prefs = ctx.prefs(), pick = (key, list) => list.map(([value, name]) => ({ label: t(name), checked: prefs[key] === value || key === "theme" && value === ctx.theme(), run: () => key === "theme" ? ctx.setTheme(value) : ctx.save(key, value) }));
    const open = label => ({ label: t(label), run: () => tile.run(tile.node) }), rows = [];
    if (tile?.kind === "shortcut") rows.push(open("Ouvrir"), { label: t("Favoris, listes et dock…"), run: tile.manage }, { label: t("Retirer du dock"), run: () => ctx.remove(tile) }, "-");
    if (tile?.kind === "resume") rows.push(open("Reprendre"), { label: t("Garder dans le dock…"), run: tile.manage }, "-");
    if (tile?.kind === "recent") rows.push(open("Ouvrir"), { label: t("Garder dans le dock…"), run: tile.manage }, { label: t("Retirer des récents"), run: () => ctx.remove(tile) }, "-");
    if (tile?.kind === "stack") rows.push(open("Ouvrir"), { label: t("Retirer du dock"), run: () => ctx.remove(tile) }, "-");
    if (tile?.kind === "folder") rows.push(open("Ouvrir"), { label: t("Icône du dossier"), rows: [{ label: t("Images de ses titres"), checked: !folderIcon(tile.section.symbol), run: () => ctx.setSymbol(tile.section.id, null) }, "-",
      ...folderIcons.map(([name, sign, title]) => ({ label: t(title), sign, checked: folderIcon(tile.section.symbol)?.[0] === name, run: () => ctx.setSymbol(tile.section.id, name) }))] },
    { label: t("Gérer le dossier…"), run: () => ctx.settings(tile.section.id) }, "-");
    rows.push({ label: t("Position"), rows: pick("dockPosition", positions) },
      { label: t("Thème"), rows: families.flatMap(([name, list], at) => [...(at ? ["-"] : []), { heading: t(name) }, ...pick("theme", list)]) },
      { label: t("Agrandissement"), rows: pick("magnify", zoomNames) }, { label: t("Icône sélectionnée"), rows: pick("focusLook", looks) }, "-",
      { label: t("Réglages du dock…"), run: () => ctx.settings() });
    return rows;
  }
  dock.addEventListener("contextmenu", event => {
    event.preventDefault();
    if (fan) closeFan();
    const node = event.target.closest(".dock-item"), box = node?.getBoundingClientRect(), typed = event.button !== 2 && box;
    openMenu(menuOf(node?.tile), typed ? box.left + box.width / 2 : event.clientX, typed ? box.top : event.clientY);
  });
  dock.addEventListener("keydown", event => {
    const tile = event.target.tile;
    if (tile?.manage && ["Delete", "Backspace"].includes(event.key)) { event.preventDefault(); tile.manage(); }
  });
  dock.addEventListener("focusin", () => { if (!hovering) quiet = false; wake(); });
  dock.addEventListener("focusout", () => wake());
  addEventListener("resize", () => layout());
  new MutationObserver(() => layout()).observe(document.body, { attributes: true, attributeFilter: ["class", "data-dock-position", "data-dock-theme", "data-magnify", "data-dock"] });
  new MutationObserver(wake).observe(document.body, { attributes: true, attributeFilter: ["data-motion", "data-quality", "data-focus-look"] });

  return {
    show(next) {
      ctx = next;
      // Drawn again under an icon that is held: it goes back to its place.
      if (drag) { drag.tile.node.sliding.set(0); drag = press = null; }
      collect();
      layout(true);
      for (const id of kept.keys()) if (!tiles.some(tile => tile.id === id)) kept.delete(id);
      if (fan && !tiles.some(tile => tile.id === fan.anchor)) closeFan();
      wake();
      return () => {};
    },
    refresh: wake,
    closeFan,
    /** From the top of the window: where the icons of the home bar rise at their largest. */
    get iconsTop() {
      layout();
      if (!m) return 0;
      const tv = deskScale(innerWidth, innerHeight), height = innerHeight - 44 * tv;
      return 24 * tv + height - m.edge - m.height - m.pad * 2 - m.growth + nameBottom(m, ctx.prefs().magnify);
    },
  };
}

let bar;
globalThis.dockBar = {
  show(dock, next) { return (bar ||= createBar(dock)).show(next); },
  refresh() { bar?.refresh(); },
  get iconsTop() { return bar?.iconsTop; },
};
