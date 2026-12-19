import { t as uiText } from "./interface-language.mjs";
import {
  $,
  rooms,
  el,
  button,
  asset,
  image,
  icon,
  setBackdrop,
  showDialog,
  namedButton,
} from "./desktop.mjs";

import { drawnPictures, planOf, slotAt } from "./windows-backdrops.mjs";

export const spaces = {
  all: "Tous les écrans",
  accueil: "Accueil",
  ...Object.fromEntries(Object.entries(rooms).map(([k, r]) => [k, r.label])),
};
// The backgrounds David kept (10/12 : « Palmarès favoris-festival met pour accueil et vire toutes les
// autres dans accueil. vire western, etalonage, banc optique, atelier costumes, films-argentiques »).
// A screen set on a background no longer here goes back to its own (`defaultArt`).
const pictures = [
  ["direct", "Salon néon 90"],
  ["tv-2", "Loft panoramique"],
  ["tv-3", "Régie de diffusion"],
  ["cinema", "Grande salle"],
  ["films-2", "Drive-in au crépuscule"],
  ["series", "Coin binge-watching"],
  ["series-3", "Bibliothèque des séries"],
  ["recherche-1", "Observatoire"],
  ["recherche-2", "Archives infinies"],
  ["recherche-3", "Phare dans la nuit"],
  ["reglages-1", "Cabine de projection"],
  ["reglages-2", "Salle des machines"],
  ["reglages-3", "Studio aux boutons"],
  ["direct-stade", "Soir de match à Marseille", 1920],
  ["direct-regie", "Car de régie", 1920],
  ["direct-studio", "En studio", 1920],
  ["films-nocturne", "Tokyo sous la pluie", 1920],
  ["series-enquete", "Le bureau de l’enquêteur", 1920],
  ["series-cosmos", "Escale orbitale", 1920],
  ["favoris-vinyles", "Bandes originales", 1920],
  ["favoris-festival", "Palmarès", 1920],
  ["favoris-bibliotheque", "Bibliothèque du cinéphile", 1920],
  ["reglages-patch", "Console analogique", 1920],
  ["store-1", "Boutique néon"],
  ["store-2", "Galerie de verre"],
  ["store-3", "Comptoir Art déco"],
];
export const themes = {
  glass: "Verre",
  vivid: "Couleurs",
  smoked: "Fumé",
  neon: "Néon",
  floating: "Sans fond",
  tactile: "Tactile",
  pebbles: "Galets",
  frost: "Givre",
  gel: "Gélule",
  hills: "Collines",
  bevel: "Biseaux",
  eightColor: "Huit couleurs",
  fourColor: "Quatre couleurs",
  greenDesk: "Bureau vert",
  phosphor: "Phosphore",
  neon90: "Néon 90",
  nightGlass: "Verre nocturne",
  artDeco: "Art déco",
  amber: "Verre ambré",
  ceramic: "Bleu céramique",
};
const packs = {
  neon90: "neon-90",
  nightGlass: "verre-nocturne",
  artDeco: "art-deco",
  amber: "ambre",
  ceramic: "ceramique",
};
const defaultArt = {
  accueil: "favoris-festival",
  direct: "direct",
  films: "cinema",
  series: "series",
  recherche: "recherche-1",
  favoris: globalThis.dockWindows ? "recherche-2" : "favoris-vinyles",
  reglages: "reglages-3",
};
const icons = {
  direct: "live",
  films: "movie",
  series: "series",
  recherche: "search",
  favoris: "favorites",
  reglages: "settings",
};
function preference(prefs, type, scope, defaultValue) {
  const local = prefs[type + "_" + scope];
  return (
    (local && local !== "follow" ? local : prefs[type + "_all"]) || defaultValue
  );
}
export function themePreview(theme) {
  const strip = el("span", null, "theme-preview");
  strip.dataset.theme = theme;
  strip.setAttribute("aria-hidden", "true");
  if (packs[theme]) strip.style.backgroundImage = 'url("' + asset("dock/plate-" + packs[theme] + ".png") + '")';
  for (const room of ["direct", "films", "series", "recherche"]) {
    if (packs[theme]) {
      strip.append(image(asset("dock/" + packs[theme] + "-" + icons[room] + ".png")));
    } else {
      const tile = el("span", null, "dock-tile");
      tile.dataset.room = room;
      tile.append(icon(rooms[room].icon));
      strip.append(tile);
    }
  }
  return strip;
}
// Fluide shows one light picture per screen and nothing else: the small version of the picture,
// never the large one, and no slideshow (David, 10/12 : « rapide doit etre vraiment rapide »).
const fluid = () => document.body.dataset.quality === "fluid";
function setWallpaper(room, id) {
  if (fluid()) {
    setBackdrop(room, asset(id + ".jpg"));
    return;
  }
  const fullWidth = pictures.find(([key]) => key === id)?.[2] || 3840;
  // A television draws 1920 pixels across: it takes the 1920 version of the large pictures, the
  // only one the Android package carries (« c lourd comme app , on doit l'alleger », David, 10/12).
  if (fullWidth > 1920 && (document.body.classList.contains("tv-remote") || location.hostname === "appassets.androidplatform.net")) {
    setBackdrop(room, asset(id + ".jpg"), asset("walls-tv/" + id + ".jpg"), null, 1920);
    return;
  }
  setBackdrop(room, asset(id + ".jpg"), wallpaper(id), null, fullWidth);
}
function wallpaper(id) {
  return asset("walls/" + id + ".jpg");
}
function showLook(theme, prefs) {
  // Windows tells the theme of the dock from that of the windows, and takes the colours of the screen.
  if (globalThis.dockLook && prefs) theme = globalThis.dockLook.dress(prefs, theme);
  if (document.body.dataset.theme === theme) return;
  document.body.dataset.theme = theme;
  const pack = packs[theme];
  const style = document.body.style;
  for (const [room, name] of Object.entries(icons)) {
    if (pack)
      style.setProperty(
        "--pack-" + room,
        'url("' + asset("dock/" + pack + "-" + name + ".png") + '")',
      );
    else style.removeProperty("--pack-" + room);
  }
  if (pack)
    style.setProperty(
      "--pack-plate",
      'url("' + asset("dock/plate-" + pack + ".png") + '")',
    );
  else style.removeProperty("--pack-plate");
  document.body.classList.toggle("drawn-pack", Boolean(pack));
}
const intervals = [
  [15, "15 s"],
  [30, "30 s"],
  [60, "1 min"],
  [300, "5 min"],
  [900, "15 min"],
];
let slideTimer;
let slideKey = "";

export function slidesFor(prefs, scope) {
  const saved = prefs["slides_" + scope];
  return Array.isArray(saved)
    ? saved.filter((id) => pictures.some(([key]) => key === id))
    : [];
}
function drawAlbum(prefs, room, scope) {
  const slides = slidesFor(prefs, scope);
  const seconds = Number(prefs["seconds_" + scope]) || 60;
  const shuffle = prefs["order_" + scope] === "shuffle";
  const fade = prefs["transition_" + scope] !== "cut";
  const key = JSON.stringify([room, slides, seconds, shuffle, fade]);
  if (key === slideKey) return;
  clearInterval(slideTimer);
  slideKey = key;
  let index = 0;
  const show = () =>
    setWallpaper(room, slides[index] || defaultArt[room]);
  show();
  if (slides.length < 2) return;
  slideTimer = setInterval(() => {
    if (document.hidden) return;
    const step = shuffle
      ? 1 + Math.floor(Math.random() * (slides.length - 1))
      : 1;
    index = (index + step) % slides.length;
    show();
    if (
      fade &&
      prefs.motion !== "off" &&
      !matchMedia("(prefers-reduced-motion: reduce)").matches
    )
      $("#wall img")?.animate([{ opacity: 0.25 }, { opacity: 1 }], {
        duration: 550,
      });
  }, seconds * 1000);
}
/** Windows: the pictures of the plan of the screen, as the clock turns them (FluxSpaceStage), and the
    title in front above them whatever the plan. Each fades into the next. */
function showDeskBackdrop(prefs, room, media, shape) {
  const plan = planOf(prefs, room), frames = plan.shown.length ? plan.shown : drawnPictures(room);
  const plain = prefs.backdrops === "off" || plan.mode === "plain";
  const key = media ? "" : plain ? "plain" : JSON.stringify([room, frames, plan.seconds, plan.order, plan.transition, fluid()]);
  if (key && key === slideKey) return;
  clearTimeout(slideTimer);
  const turns = slideKey.startsWith("[") && key.startsWith("[" + JSON.stringify(room));
  slideKey = key;
  if (media) { setBackdrop(room, media, null, null, 3840, shape); return; }
  if (plain) { fadeWall(() => setBackdrop("plain"), 450); return; }
  const turn = time => {
    const slot = slotAt(Date.now(), frames.length, plan);
    fadeWall(() => setWallpaper(room, frames[slot.current]), time);
    // Fluide keeps the picture of the moment.
    if (!fluid() && slot.change < Infinity) slideTimer = setTimeout(turn, slot.change - Date.now(), plan.transition === "cut" ? 0 : 1400);
  };
  turn(turns ? 1400 : 450);
}
function fadeWall(change, time) {
  const wall = $("#wall"), before = wall.lastElementChild;
  change();
  const now = wall.lastElementChild;
  if (!before || now === before || !time || fluid() || document.hidden || document.body.dataset.motion === "off" ||
    matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  wall.prepend(before);
  const leave = () => before.remove();
  if (!now) { before.animate([{ opacity: 1 }, { opacity: 0 }], { duration: time, easing: "ease-in-out" }).finished.then(leave, leave); return; }
  now.style.opacity = "0";
  const come = () => {
    now.style.opacity = "";
    now.animate([{ opacity: 0 }, { opacity: 1 }], { duration: time, easing: "ease-in-out" }).finished.then(leave, leave);
  };
  if (now.decode) now.decode().then(come, come); else come();
}
export function showAppearance(prefs, room, media, shape) {
  const art = prefs.backdrops === "off" ? "none" : preference(prefs, "art", room, "default");
  // Without the artwork of the titles, the screens keep their own picture.
  if (prefs.sleeves === "off") media = null;
  if (globalThis.dockWindows) {
    // The home screen keeps its own theme whatever icon is pointed at.
    showLook(preference(prefs, "theme", document.body.classList.contains("room-home") ? "accueil" : room, "glass"), prefs);
    showDeskBackdrop(prefs, room, media, shape);
    return;
  }
  showLook(preference(prefs, "theme", room, "glass"), prefs);
  if (art === "slides" && !fluid()) {
    drawAlbum(prefs, room, prefs["art_" + room] === "slides" ? room : "all");
    return;
  }
  if (art === "slides") {
    clearInterval(slideTimer);
    slideKey = "";
    setWallpaper(room, slidesFor(prefs, prefs["art_" + room] === "slides" ? room : "all")[0] || defaultArt[room]);
    return;
  }
  clearInterval(slideTimer);
  slideKey = "";
  const picture = pictures.some(([id]) => id === art) ? art : defaultArt[room];
  if (art === "none") setBackdrop("plain");
  else if (media && art === "default") setBackdrop(room, media, null, null, 3840, shape);
  else setWallpaper(room, picture);
}
export function openStudio(prefs, save, first) {
  if (globalThis.dockStudio) {
    const desk = globalThis.dockStudio({ prefs, save, shelf: first, pictures, themes, look: theme => showLook(theme, prefs) });
    desk.addEventListener("close", () => showAppearance(prefs, "reglages"), { once: true });
    return desk;
  }
  let shelf = first,
    scope = "all";
  const dialog = el("dialog", null, "studio");
  dialog.setAttribute("aria-label", uiText("Studio d’apparence"));
  const tabBar = el("nav", null, "studio-tabs"),
    scopes = el("nav", null, "studio-scopes"),
    content = el("div", null, "studio-choices");
  const title = el("h2");
  const slideControls = el("section", null, "studio-slides");
  tabBar.append(el("strong", uiText("Studio")));
  const shelfButtons = new Map();
  const scopeButtons = new Map();
  for (const [id, label] of [
    ["art", "Fonds"],
    ["theme", "Thème"],
  ]) {
    const b = button(
      uiText(label),
      () => {
        shelf = id;
        draw();
      },
      id === "art" ? "eye" : "grid",
    );
    tabBar.append(b);
    shelfButtons.set(id, b);
  }
  const finish = namedButton(uiText("Terminé"), () => dialog.close(), "check", "action-confirm");
  const footer = el("div", null, "studio-actions");
  footer.append(finish);
  const selectedChoice = () => content.querySelector('[aria-pressed="true"]') || content.firstElementChild;
  const go = (event, target) => {
    if (!target) return;
    event.preventDefault(); event.stopPropagation(); target.focus();
  };
  finish.onkeydown = event => {
    if (event.key === "ArrowUp") go(event, verticalTarget?.isConnected ? verticalTarget : selectedChoice());
  };
  content.addEventListener("focusin", event => {
    if (shelf !== "theme") return;
    const value = event.target.closest("[data-choice]")?.dataset.choice;
    if (value) showLook(value === "follow" ? preference(prefs, "theme", "all", "glass") : value, prefs);
  });
  content.addEventListener("focusout", event => {
    if (!content.contains(event.relatedTarget)) showLook(preference(prefs, "theme", scope, "glass"), prefs);
  });
  for (const [id, label] of Object.entries(spaces)) {
    const b = button(
      uiText(label),
      () => {
        scope = id;
        draw();
      },
      rooms[id]?.icon || (id === "accueil" ? "home" : "grid"),
    );
    scopes.append(b);
    scopeButtons.set(id, b);
  }
  let preferredColumn, verticalTarget;
  content.addEventListener("keydown", event => {
    const current = event.target.closest("[data-choice]");
    if (!current || !event.key.startsWith("Arrow")) return;
    const cells = [...content.children];
    const columns = Math.max(1, getComputedStyle(content).gridTemplateColumns.split(/\s+/).length);
    const at = cells.indexOf(current);
    if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
      const forward = document.documentElement.dir === "rtl" ? "ArrowLeft" : "ArrowRight";
      const to = at + (event.key === forward ? 1 : -1);
      const next = cells[to] && Math.floor(to / columns) === Math.floor(at / columns) ? cells[to] : current;
      verticalTarget = null;
      go(event, next); return;
    }
    if (verticalTarget !== current) preferredColumn = at % columns;
    const start = (Math.floor(at / columns) + (event.key === "ArrowDown" ? 1 : -1)) * columns;
    if (start < 0) { go(event, scopeButtons.get(scope)); return; }
    if (start >= cells.length) {
      verticalTarget = current;
      go(event, !slideControls.hidden && slideControls.querySelector("select") || finish); return;
    }
    verticalTarget = cells[Math.min(start + preferredColumn, cells.length - 1)];
    event.preventDefault(); event.stopPropagation();
    verticalTarget.focus();
  });
  dialog.append(tabBar, scopes, title, content, slideControls, footer);
  function draw() {
    const key = shelf + "_" + scope,
      selected =
        prefs[key] ||
        (scope === "all" ? (shelf === "art" ? "default" : "glass") : "follow");
    const room = scope === "all" ? "direct" : scope;
    const pickedArt = preference(prefs, "art", scope, "default");
    const picture =
      (pickedArt === "slides"
        ? slidesFor(
            prefs,
            prefs["art_" + scope] === "slides" ? scope : "all",
          )[0]
        : pictures.find(([id]) => id === pickedArt)?.[0]) || defaultArt[room];
    dialog.style.backgroundImage =
      pickedArt === "none"
        ? "none"
        : 'linear-gradient(0deg,#090a0deb,#090a0d66),url("' +
          wallpaper(picture) +
          '")';
    showLook(preference(prefs, "theme", scope, "glass"), prefs);
    for (const [id, b] of shelfButtons)
      b.setAttribute("aria-pressed", String(id === shelf));
    for (const [id, b] of scopeButtons)
      b.setAttribute("aria-pressed", String(id === scope));
    title.textContent = uiText(spaces[scope]);
    const choices =
      shelf === "art"
        ? [
            ["default", "Automatique"],
            ["none", "Aucun"],
            ["slides", "Diaporama"],
            ...pictures,
          ]
        : Object.entries(themes);
    if (scope !== "all") choices.unshift(["follow", "Comme tous les écrans"]);
    content.dataset.shelf = shelf;
    content.replaceChildren();
    for (const [id, label] of choices) {
      const inAlbum =
        shelf === "art" &&
        selected === "slides" &&
        pictures.some(([name]) => name === id);
      const b = button(uiText(label), () => {
        if (inAlbum) {
          const current = slidesFor(prefs, scope);
          save(
            "slides_" + scope,
            current.includes(id)
              ? current.filter((key) => key !== id)
              : [...current, id],
          );
        } else {
          if (id === "slides" && !slidesFor(prefs, scope).length)
            save("slides_" + scope, [picture]);
          save(key, id);
        }
        draw();
        content.querySelector('[data-choice="' + id + '"]')?.focus();
      });
      b.dataset.choice = id;
      b.setAttribute(
        "aria-pressed",
        String(
          inAlbum ? slidesFor(prefs, scope).includes(id) : selected === id,
        ),
      );
      if (shelf === "art" && pictures.some(([k]) => k === id))
        b.prepend(image(asset(id + ".jpg")));
      if (shelf === "theme")
        b.prepend(themePreview(id === "follow" ? preference(prefs, "theme", "all", "glass") : id));
      else if (["default", "none", "slides", "follow"].includes(id))
        b.prepend(icon({default: "grid", none: "close", slides: "movie", follow: "layout"}[id]));
      content.append(b);
    }
    slideControls.replaceChildren();
    slideControls.hidden = !(shelf === "art" && selected === "slides");
    if (slideControls.hidden) return;
    slideControls.append(el("h3", uiText("Diaporama")));
    for (const [key, label, options, fallback] of [
      ["seconds", "Intervalle", intervals, 60],
      [
        "order",
        "Ordre",
        [
          ["listed", "Dans l’ordre"],
          ["shuffle", "Au hasard"],
        ],
        "listed",
      ],
      [
        "transition",
        "Transition",
        [
          ["fade", "Fondu"],
          ["cut", "Direct"],
        ],
        "fade",
      ],
    ]) {
      const row = el("label", uiText(label), "setting-row");
      const select = el("select");
      select.setAttribute("aria-label", uiText(label));
      for (const [value, title] of options)
        select.add(new Option(uiText(title), String(value)));
      select.value = String(prefs[key + "_" + scope] ?? fallback);
      select.onchange = () => save(key + "_" + scope, select.value);
      row.append(select);
      slideControls.append(row);
    }
  }
  document.body.append(dialog);
  dialog.addEventListener(
    "close",
    () => {
      dialog.remove();
      showAppearance(prefs, "reglages");
    },
    { once: true },
  );
  draw();
  showDialog(dialog);
  selectedChoice()?.focus();
  return dialog;
}
