// « la liste doit se lancer une fois par jour ou une fois tous les 3 jours ou à chaque demarage,
// on doit pouvoir choisir ça et ça doit fonctionner » (David, 7/12) : when the provider of a kept
// list is due, as CatalogStore.swift says it for the applications of an Apple — in milliseconds,
// for the page.
export const day = 86400000;

// How old a kept list may be before its provider is asked again; Infinity when only its user
// asks. An unknown choice is the default, one day, as CatalogStore.choice says it.
export function listAge(choice) {
  switch (choice) {
    case "manual": return Infinity;
    case "launch": return 0;
    case "3": return 3 * day;
    default: return day;
  }
}

// Whether the provider is due for a list read at `listDate` (milliseconds, as Date.now).
export function isDue(listDate, choice, now = Date.now()) {
  if (choice === "launch") return true;
  const age = now - listDate;
  // A clock set back since the list was read says nothing of its age.
  if (age < -60000) return true;
  const limit = listAge(choice);
  return Number.isFinite(limit) && age >= limit;
}

// Whether a page left open asks its provider again: at its return to the front and every hour.
// « À chaque démarrage » (David, 7/12) is asked of a launch, not of a return to the front, so it
// is never due while the page is open.
export function isDueWhileOpen(listDate, choice, now = Date.now()) {
  return choice !== "launch" && isDue(listDate, choice, now);
}
