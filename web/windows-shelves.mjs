// What the dock keeps on Windows, as on the Mac: folders inside folders (DockShelf.swift) and the
// libraries that fill themselves (AutoShelf.swift). No page here: the tests read it as it is.

/** Folders inside folders, as far as this; the bar is not a disk. */
export const folderDepth = 4;
const bar = "shortcuts";
const same = (one, other) => one.localeCompare(other, "fr", { sensitivity: "base" }) === 0;
export const sectionOf = (sections, id) => sections.find(section => section.id === id);
export const isFolder = section => Boolean(section.folder || section.parentID);
export const foldersIn = (sections, id) => sections.filter(section => section.parentID === id);

/** What was read is made whole again: the first section is in the bar, and a folder whose own folder
    is gone, or that would hold itself, returns to the bar. */
export function whole(sections) {
  const next = sections.map(section => ({ ...section }));
  for (const section of next) {
    if (section.id === bar) { section.folder = false; delete section.parentID; }
    if (!section.parentID) { delete section.parentID; continue; }
    const seen = new Set([section.id]);
    let above = section.parentID, steps = 0, sound = true;
    while (above) {
      const parent = sectionOf(next, above);
      if (seen.has(above) || !parent || parent.id === bar || steps >= folderDepth) { sound = false; break; }
      seen.add(above); above = parent.parentID; steps++;
    }
    section.folder = true;
    if (!sound) delete section.parentID;
  }
  return next;
}
/** Every folder under this one, at any depth. */
export function descendants(sections, id) {
  const result = [], seen = new Set([id]), pending = [id];
  while (pending.length) for (const child of foldersIn(sections, pending.pop()))
    if (!seen.has(child.id)) { seen.add(child.id); result.push(child); pending.push(child.id); }
  return result;
}
/** The folders from the bar down to this one, itself last. */
export function pathTo(sections, id) {
  const result = [], seen = new Set();
  for (let one = sectionOf(sections, id); one && !seen.has(one.id); one = sectionOf(sections, one.parentID)) { seen.add(one.id); result.unshift(one); }
  return result;
}
const depthOf = (sections, id) => pathTo(sections, id).length - 1;
/** The sections, then each folder followed by those it holds, with its depth. */
export function treeOf(sections) {
  const result = sections.filter(section => !isFolder(section)).map(section => ({ section, depth: 0 }));
  const add = (section, depth) => { result.push({ section, depth }); for (const child of foldersIn(sections, section.id)) add(child, depth + 1); };
  for (const section of sections) if (section.folder && !section.parentID) add(section, 0);
  return result;
}
/** The shortcuts of a folder and of all those under it, each once: what its icon counts and shows. */
export function keysUnder(sections, id) {
  return [...new Set([sectionOf(sections, id), ...descendants(sections, id)].filter(Boolean).flatMap(section => section.keys))];
}

/** The name as it is kept, or nothing when it cannot stand among its neighbours. */
export function availableName(sections, name, except, parentID) {
  const clean = name.trim();
  return clean && clean.length <= 40 && !clean.includes("/") &&
    !sections.some(other => other.id !== except && (other.parentID || "") === (parentID || "") && same(other.name, clean)) ? clean : "";
}
// Each of these gives the sections as they become, or nothing when the change is refused.
const changed = (sections, id, change) => sections.map(section => section.id === id ? change({ ...section }) : section);
export function createFolder(sections, id, name, parentID, keys = []) {
  if (parentID) {
    const parent = sectionOf(sections, parentID);
    if (!parent || !isFolder(parent) || depthOf(sections, parentID) + 1 >= folderDepth) return null;
  }
  const clean = availableName(sections, name, null, parentID);
  return clean ? [...sections, { id, name: clean, folder: true, keys, ...(parentID ? { parentID } : {}) }] : null;
}
export function renameSection(sections, id, name) {
  const clean = sectionOf(sections, id) && availableName(sections, name, id, sectionOf(sections, id).parentID);
  return clean ? changed(sections, id, section => ({ ...section, name: clean })) : null;
}
/** The first section always stays; a folder leaves with those it holds. */
export function removeSection(sections, id) {
  if (id === bar || !sectionOf(sections, id)) return null;
  const gone = new Set([id, ...descendants(sections, id).map(section => section.id)]);
  return sections.filter(section => !gone.has(section.id));
}
/** One icon that opens as a fan, or its shortcuts side by side in the bar: the folders it held then
    stand in the bar themselves. */
export function foldSection(sections, id, folder) {
  const section = sectionOf(sections, id);
  if (!section || id === bar || section.parentID || !availableName(sections, section.name, id)) return null;
  return sections.map(one => {
    if (one.id === id) return { ...one, folder };
    if (folder || one.parentID !== id) return one;
    const { parentID: _gone, ...free } = one;
    return free;
  });
}
/** Into another folder, or back into the bar: never into its own, nor too deep, nor beside its name. */
export function moveSection(sections, id, parentID) {
  const section = sectionOf(sections, id);
  if (!section || id === bar) return null;
  if (parentID) {
    const parent = sectionOf(sections, parentID), under = descendants(sections, id);
    if (parentID === id || !parent || !isFolder(parent) || under.some(one => one.id === parentID)) return null;
    const below = Math.max(0, ...under.map(one => depthOf(sections, one.id) - depthOf(sections, id)));
    if (depthOf(sections, parentID) + 1 + below >= folderDepth) return null;
  }
  if (!availableName(sections, section.name, id, parentID)) return null;
  return changed(sections, id, ({ parentID: _left, ...rest }) => ({ ...rest, folder: true, ...(parentID ? { parentID } : {}) }));
}
/** The next place that can take a folder: the bar, then each folder down the tree. */
export function moveOn(sections, id) {
  const places = ["", ...treeOf(sections).filter(({ section }) => isFolder(section)).map(({ section }) => section.id)];
  const own = sectionOf(sections, id)?.parentID || "", start = Math.max(0, places.indexOf(own));
  for (let step = 1; step < places.length; step++) {
    const place = places[(start + step) % places.length], next = place !== own && moveSection(sections, id, place);
    if (next) return next;
  }
  return null;
}

/** The icons a folder may be given: the name the system of the Mac knows them by, that of the sign
    drawn here, and what it is called. A folder kept with the first goes through a backup whole. */
export const folderIcons = [["folder.fill", "folderfull", "Dossier"], ["star.fill", "star", "Étoile"], ["heart.fill", "heart", "Cœur"], ["film.fill", "movie", "Film"],
  ["tv.fill", "live", "Télévision"], ["popcorn.fill", "popcorn", "Pop-corn"], ["theatermasks.fill", "masks", "Théâtre"], ["sparkles", "sparkle", "Étincelles"],
  ["flame.fill", "flame", "Flamme"], ["bolt.fill", "bolt", "Éclair"], ["moon.stars.fill", "moon", "Nuit"], ["sun.max.fill", "sun", "Soleil"],
  ["face.smiling.fill", "smile", "Sourire"], ["figure.and.child.holdinghands", "family", "Enfants"], ["gamecontroller.fill", "gamepad", "Jeux"],
  ["music.note", "note", "Musique"], ["sportscourt.fill", "court", "Sport"], ["trophy.fill", "trophy", "Trophée"], ["globe.europe.africa.fill", "globe", "Monde"],
  ["newspaper.fill", "newspaper", "Actualités"], ["leaf.fill", "leaf", "Nature"], ["pawprint.fill", "paw", "Animaux"], ["car.fill", "car", "Voitures"],
  ["airplane", "plane", "Voyages"], ["book.fill", "book", "Livres"], ["crown.fill", "crown", "Couronne"]];
/** The icon of a folder, or nothing for the pictures of its titles. The 0.9.83 kept its own names. */
export function folderIcon(symbol) {
  return folderIcons.find(([name, sign]) => symbol && (symbol === name || symbol === sign));
}

export const autoShelves = [
  { name: "watchedChannels", kind: "live", title: "Chaînes récentes", sign: "history" },
  { name: "watchedFilms", kind: "movie", title: "Derniers films vus", sign: "history" },
  { name: "watchedSeries", kind: "series", title: "Dernières séries vues", sign: "history" },
  { name: "resumeFilms", kind: "movie", title: "Films à reprendre", sign: "playcircle", unfinished: true },
  { name: "resumeSeries", kind: "series", title: "Séries à reprendre", sign: "playcircle", unfinished: true },
];
export const autoPlaces = { off: "Masquée", lists: "Dans les listes", dock: "Listes et dock" };
export const autoCounts = [5, 10, 15, 20, 30];
export const shelfDefaults = { autoCount: "15", ...Object.fromEntries(autoShelves.map(shelf => ["auto_" + shelf.name, "lists"])) };
export const autoPlace = (prefs, shelf) => Object.hasOwn(autoPlaces, prefs["auto_" + shelf.name]) ? prefs["auto_" + shelf.name] : "lists";
export const autoCount = prefs => autoCounts.includes(Number(prefs.autoCount)) ? Number(prefs.autoCount) : 15;
export const autoShelf = name => autoShelves.find(shelf => "auto:" + shelf.name === name);

/** A list of favourites in the dock: one kind of it, as each list of the Mac has its own. */
export const stackID = (kind, name) => kind + ":" + name;
export function stackOf(id) {
  const at = String(id).indexOf(":");
  return { kind: id.slice(0, at), name: id.slice(at + 1) };
}
