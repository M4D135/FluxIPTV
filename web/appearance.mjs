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
} from "./desktop.mjs";

const spaces = {
  all: "Tous les écrans",
  accueil: "Accueil",
  ...Object.fromEntries(Object.entries(rooms).map(([k, r]) => [k, r.label])),
};
const pictures = [
  ["accueil-flux", "FLUX"],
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
  ["store-1", "Boutique néon"],
  ["store-2", "Galerie de verre"],
  ["store-3", "Comptoir Art déco"],
];
const themes = {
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
};
const packs = {
  neon90: "neon-90",
  nightGlass: "verre-nocturne",
  artDeco: "art-deco",
};
const defaultArt = {
  accueil: "accueil-flux",
  direct: "direct",
  films: "cinema",
  series: "series",
  recherche: "recherche-1",
  favoris: "recherche-2",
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
function themePreview(theme) {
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
function setWallpaper(room, id) {
  const portrait = id === "accueil-flux" ? {
    small: asset("accueil-flux-portrait.jpg"),
    full: wallpaper("accueil-flux-portrait"),
  } : null;
  setBackdrop(room, asset(id + ".jpg"), wallpaper(id), portrait);
}
function wallpaper(id) {
  return asset("walls/" + id + ".jpg");
}
function showLook(theme) {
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

function slidesFor(prefs, scope) {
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
export function showAppearance(prefs, room, media) {
  const art = preference(prefs, "art", room, "default");
  showLook(preference(prefs, "theme", room, "glass"));
  if (art === "slides") {
    drawAlbum(prefs, room, prefs["art_" + room] === "slides" ? room : "all");
    return;
  }
  clearInterval(slideTimer);
  slideKey = "";
  const picture = pictures.some(([id]) => id === art) ? art : defaultArt[room];
  if (art === "none") setBackdrop("plain");
  else if (media && art === "default") setBackdrop(room, media);
  else setWallpaper(room, picture);
}
export function openStudio(prefs, save, first) {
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
  tabBar.append(button(uiText("Terminé"), () => dialog.close(), "check"));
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
  dialog.append(tabBar, scopes, title, content, slideControls);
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
    showLook(preference(prefs, "theme", scope, "glass"));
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
}
