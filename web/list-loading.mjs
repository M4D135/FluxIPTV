// What the loading panel says of a list while it is read at its provider: "je veux voir les
// etapes, logo tv film serie guide et status de chacun en live pendant loading liste"
// (David, 4/12). Nothing of the page here: the states, what is told of them, and how far
// the whole has come. The panel itself is built in sources.mjs.

/** The steps, in their order. The guide is the last one. */
export const listSteps = ["live", "movie", "series", "guide"];
const kinds = listSteps.slice(0, 3);
const settled = part => part.state === "done" || part.state === "failed";
const every = state => Object.fromEntries(kinds.map(kind => [kind, { state }]));

/** `guide` is the setting of the user, as the panel opens. */
export function beginList({ guide = true } = {}) {
  return { wanted: guide, guidable: true, steady: false, installed: false, parts: every("waiting") };
}

/**
 * What happened, in the order it does:
 * { type: "account" }  the account of a provider is asked, for its three parts: they all move at
 *                      once, as on the Mac, and come one by one;
 * { type: "list" }     a playlist is received in one piece: its kinds are known once it is read,
 *                      and it has no guide to ask for;
 * { type: "signed" }   the provider let the account in;
 * { type: "part", kind, state: "loading" | "done" | "failed", count };
 * { type: "guide", on } the setting changed, here or elsewhere;
 * { type: "installed" } everything that was to come has come.
 */
export function advanceList(list, event) {
  switch (event.type) {
    case "account": return { ...list, guidable: true, steady: false, parts: every("loading") };
    case "list": return { ...list, guidable: false, steady: false, parts: every("loading") };
    case "signed": return { ...list, steady: true };
    case "part":
      if (!kinds.includes(event.kind)) return list;
      return { ...list, parts: { ...list.parts, [event.kind]: { state: event.state, count: event.count } } };
    case "guide": return { ...list, wanted: Boolean(event.on) };
    case "installed": return { ...list, installed: true };
    default: return list;
  }
}

/** What is told of a step: { state, text } with the key of a text, or { state: "done", count }. */
export function listStatus(list, step) {
  if (step === "guide") {
    // Off comes first: the box answers whatever the source. The guide is read channel by channel
    // when one is watched, so it never holds the list back.
    if (!list.wanted) return { state: "off", text: "Sans guide" };
    if (!list.guidable) return { state: "failed", text: "Indisponible" };
    return list.installed ? { state: "ready", text: "À la demande" } : { state: "waiting", text: "En attente" };
  }
  const part = list.parts[step];
  if (part.state === "done") return { state: "done", count: part.count ?? 0 };
  return { state: part.state, text: { waiting: "En attente", loading: "Chargement…", failed: "Indisponible" }[part.state] };
}

/** Between 0 and 1, or null while nothing can be told: the account has not been let in yet,
    or a playlist is received in one piece. */
export function listFraction(list) {
  const done = kinds.filter(kind => settled(list.parts[kind])).length;
  if (list.installed || done === kinds.length) return 1;
  return list.steady ? (1 + done) / (1 + kinds.length) : null;
}
