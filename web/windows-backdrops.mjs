// What the Mac application keeps of the pictures behind its screens (SpaceAppearance.swift), and the
// Windows one with it (David, 18/12). No page here: the tests read it as it is. The other
// applications of the web keep the studio and the rotation of appearance.mjs.

export const screens = ["accueil", "direct", "films", "series", "recherche", "favoris", "reglages"];
/** The screen each picture was drawn for; the boutique has none. */
const drawnFor = {
  accueil: ["favoris-festival"],
  direct: ["direct", "tv-2", "tv-3", "direct-stade", "direct-regie", "direct-studio"],
  films: ["cinema", "films-2", "films-nocturne"],
  series: ["series", "series-3", "series-enquete", "series-cosmos"],
  recherche: ["recherche-1", "recherche-2", "recherche-3"],
  favoris: ["favoris-vinyles", "favoris-bibliotheque"],
  reglages: ["reglages-1", "reglages-2", "reglages-3", "reglages-patch"],
};
export const boutique = ["store-1", "store-2", "store-3"];
const known = new Set([...Object.values(drawnFor).flat(), ...boutique]);
export const drawnPictures = room => drawnFor[room] || [];
export const screenOf = picture => screens.find(room => drawnFor[room].includes(picture)) || null;
/** The pictures of a new install, one for each screen. */
export const ownPictures = { accueil: "favoris-festival", direct: "direct", films: "cinema", series: "series",
  recherche: "recherche-1", favoris: "recherche-2", reglages: "reglages-3" };

export const intervals = [[15, "15 s"], [30, "30 s"], [60, "1 min"], [300, "5 min"], [900, "15 min"]];
const chosenAll = prefs => Boolean(prefs.art_all) && prefs.art_all !== "default";
/** Whether a screen keeps a choice of its own. A new install gives each its picture; an older one,
    where a choice was made for all of them, had the others follow it. */
export function keepsOwn(prefs, type, room) {
  const value = prefs[type + "_" + room];
  return value ? value !== "follow" : type === "art" && !chosenAll(prefs);
}
/** The plan of a screen, or of all of them with « all ». `kept`: its pictures whatever the mode;
    `shown`: those that pass, none unless they were chosen. */
export function planOf(prefs, scope) {
  if (scope !== "all" && !keepsOwn(prefs, "art", scope)) scope = "all";
  const value = prefs["art_" + scope], saved = prefs["slides_" + scope], seconds = Number(prefs["seconds_" + scope]);
  const single = scope !== "all" && !value ? ownPictures[scope] : known.has(value) ? value : null;
  const kept = single ? [single] : (Array.isArray(saved) ? saved : []).filter(id => known.has(id));
  const mode = single || value === "slides" ? "pictures" : value === "none" ? "plain" : "automatic";
  return { mode, kept, shown: mode === "pictures" ? kept : [], seconds: intervals.some(([time]) => time === seconds) ? seconds : 60,
    order: prefs["order_" + scope] === "shuffle" ? "shuffle" : "listed", transition: prefs["transition_" + scope] === "cut" ? "cut" : "fade" };
}
/** What a plan changes in the preferences. Before a first choice for all the screens, each takes the
    picture it shows for its own. */
export function planChanges(prefs, scope, plan) {
  const next = { ["art_" + scope]: { automatic: "default", plain: "none", pictures: "slides" }[plan.mode], ["slides_" + scope]: plan.kept,
    ["seconds_" + scope]: plan.seconds, ["order_" + scope]: plan.order, ["transition_" + scope]: plan.transition };
  if (scope === "all" && !chosenAll(prefs)) for (const room of screens) if (!prefs["art_" + room]) next["art_" + room] = ownPictures[room];
  return Object.fromEntries(Object.entries(next).filter(([key, value]) => JSON.stringify(prefs[key]) !== JSON.stringify(value)));
}
/** A picture chosen or taken out. From another mode it begins a list of its own. */
export function toggled(plan, picture) {
  const held = plan.mode === "pictures" ? plan.kept : [];
  const kept = held.includes(picture) ? held.filter(id => id !== picture) : [...held, picture];
  return { ...plan, kept, mode: kept.length ? "pictures" : "automatic" };
}
export function moved(plan, from, by) {
  const to = Math.max(0, Math.min(plan.kept.length - 1, from + by)), kept = [...plan.kept];
  if (from in kept && to !== from) kept.splice(to, 0, ...kept.splice(from, 1));
  return { ...plan, kept };
}

/** The draw of Swift, in whole numbers of 64 bits. Their own notation would stop the televisions that
    read this file without using it. */
function draw(round, count) {
  const order = Array.from({ length: count }, (_, at) => at), wide = value => BigInt.asUintN(64, value);
  const [step, first, second] = ["0x9E3779B97F4A7C15", "0xBF58476D1CE4E5B9", "0x94D049BB133111EB"].map(BigInt);
  const folded = (value, by) => value ^ (value >> BigInt(by));
  let state = wide(BigInt(round) + step);
  for (let at = count - 1; at > 0; at--) {
    state = wide(state + step);
    const drawn = folded(wide(folded(wide(folded(state, 30) * first), 27) * second), 31);
    const other = Number(drawn % BigInt(at + 1));
    [order[at], order[other]] = [order[other], order[at]];
  }
  return order;
}
/** A new order every round, the same on every device: a round never starts with the picture that
    ended the one before. */
export function shuffled(round, count) {
  const order = draw(round, count);
  if (order[0] === draw(round - 1, count).at(-1)) [order[0], order[1]] = [order[1], order[0]];
  return order;
}
/** Among `count` pictures, the one of that time, the one after it and when it comes, in milliseconds.
    Every screen works the same picture out of the clock alone, which starts in 2001 as Apple's does. */
export function slotAt(now, count, plan) {
  if (count < 2) return { current: 0, next: 0, change: Infinity };
  const start = Date.UTC(2001, 0, 1), step = plan.seconds * 1000, turn = Math.floor((now - start) / step);
  const place = turn => {
    const at = ((turn % count) + count) % count;
    return plan.order === "shuffle" && count > 2 ? shuffled(Math.floor(turn / count), count)[at] : at;
  };
  return { current: place(turn), next: place(turn + 1), change: start + (turn + 1) * step };
}

/** The themes of the dock, by collection, and what is said of each. */
export const themeFamilies = [
  ["Flux", ["glass", "vivid", "smoked", "neon", "floating"]],
  ["Téléphones et bureaux d’aujourd’hui", ["tactile", "pebbles", "frost"]],
  ["Années 2000", ["gel", "hills"]],
  ["Rétro", ["bevel", "eightColor", "fourColor", "greenDesk", "phosphor"]],
  ["Illustrés", ["neon90", "nightGlass", "artDeco", "amber", "ceramic"]],
];
export const themeWords = {
  glass: "Plaque translucide, icônes teintées.", vivid: "Pastilles pleines, couleurs franches.", smoked: "Plaque sombre et sobre.",
  neon: "Contour lumineux aux couleurs de l’écran.", floating: "Icônes séparées, sans plaque.",
  tactile: "Carrés arrondis en dégradé sur verre clair, comme un téléphone.", pebbles: "Ronds aux tons doux, plaque en pilule, sélection en gélule.",
  frost: "Verre dépoli, coins doux, trait sous l’écran ouvert.", gel: "Gel brillant sur fines rayures, triangle sous l’écran ouvert. 2001.",
  hills: "Bleu franc, boutons ronds et brillants. 2001.", bevel: "Gris en relief, bouton enfoncé, pixels de 1995.",
  eightColor: "Gris biseauté et bleu, pixels fins de 1992.", fourColor: "Bleu, blanc, noir et orange, pixels de 1987.",
  greenDesk: "Noir et blanc sur fond vert, sélection inversée. 1985.", phosphor: "Vert sur noir, gros pixels, vidéo inverse. 1977.",
  neon90: "Tuiles violettes, pictogrammes néon aux couleurs vives.", nightGlass: "Verre bleu nuit, pictogrammes pastel et reflets.",
  artDeco: "Cadres de cuivre aux angles ciselés, pictogrammes de métal.", amber: "Verre ambré et pictogrammes ivoire.",
  ceramic: "Émail bleu profond et liserés dorés.",
};
