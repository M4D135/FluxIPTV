import {
  $,
  rooms,
  el,
  button,
  asset,
  image,
  setBackdrop,
  showDialog,
} from "./desktop.mjs";

const spaces = {
  all: "Tous les écrans",
  accueil: "Accueil",
  ...Object.fromEntries(Object.entries(rooms).map(([k, r]) => [k, r.label])),
};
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
  accueil: "recherche-2",
  direct: "direct",
  films: "cinema",
  series: "series",
  recherche: "recherche-1",
  favoris: "direct",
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
export function showAppearance(prefs, room, media) {
  const art = preference(prefs, "art", room, "default");
  let picture = pictures.some(([id]) => id === art) ? art : defaultArt[room];
  showLook(preference(prefs, "theme", room, "glass"));
  if (art === "none") setBackdrop("plain");
  else if (media && art === "default") setBackdrop(room, media);
  else setBackdrop(room, asset(picture + ".jpg"));
}
export function openStudio(prefs, save, first) {
  let shelf = first,
    scope = "all";
  const dialog = el("dialog", null, "studio");
  dialog.setAttribute("aria-label", "Studio d’apparence");
  const tabBar = el("nav", null, "studio-tabs"),
    scopes = el("nav", null, "studio-scopes"),
    content = el("div", null, "studio-choices");
  const title = el("h2");
  tabBar.append(el("strong", "Studio"));
  const shelfButtons = new Map();
  const scopeButtons = new Map();
  for (const [id, label] of [
    ["art", "Fonds"],
    ["theme", "Thème"],
  ]) {
    const b = button(
      label,
      () => {
        shelf = id;
        draw();
      },
      id === "art" ? "eye" : "grid",
    );
    tabBar.append(b);
    shelfButtons.set(id, b);
  }
  tabBar.append(button("Terminé", () => dialog.close(), "check"));
  for (const [id, label] of Object.entries(spaces)) {
    const b = button(
      label,
      () => {
        scope = id;
        draw();
      },
      rooms[id]?.icon,
    );
    scopes.append(b);
    scopeButtons.set(id, b);
  }
  dialog.append(tabBar, scopes, title, content);
  function draw() {
    const key = shelf + "_" + scope,
      selected =
        prefs[key] ||
        (scope === "all" ? (shelf === "art" ? "default" : "glass") : "follow");
    const room = scope === "all" ? "direct" : scope;
    const pickedArt = preference(prefs, "art", room, "default");
    const picture =
      pictures.find(([id]) => id === pickedArt)?.[0] || defaultArt[room];
    dialog.style.backgroundImage =
      pickedArt === "none"
        ? "none"
        : 'linear-gradient(0deg,#090a0deb,#090a0d66),url("' +
          asset(picture + ".jpg") +
          '")';
    showLook(preference(prefs, "theme", room, "glass"));
    for (const [id, b] of shelfButtons)
      b.setAttribute("aria-pressed", String(id === shelf));
    for (const [id, b] of scopeButtons)
      b.setAttribute("aria-pressed", String(id === scope));
    title.textContent = spaces[scope];
    const choices =
      shelf === "art"
        ? [["default", "Automatique"], ["none", "Aucun"], ...pictures]
        : Object.entries(themes);
    if (scope !== "all") choices.unshift(["follow", "Comme tous les écrans"]);
    content.replaceChildren();
    for (const [id, label] of choices) {
      const b = button(label, () => {
        save(key, id);
        draw();
        content.querySelector('[aria-pressed="true"]')?.focus();
      });
      b.setAttribute("aria-pressed", String(selected === id));
      if (shelf === "art" && pictures.some(([k]) => k === id))
        b.prepend(image(asset(id + ".jpg")));
      if (shelf === "theme" && packs[id])
        b.prepend(image(asset("dock/" + packs[id] + "-live.png")));
      content.append(b);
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
