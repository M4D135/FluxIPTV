// What the computer keeps of the library before it is looked at (LibraryReserve.swift on the Mac):
// the pictures and the sheets of the titles of its user, then of the others, a little at a time,
// while nothing plays and the hand rests. And its card in the settings.
import { t, interfaceLocale } from "./interface-language.mjs";
import { el, button, icon, showDialog, namedButton } from "./desktop.mjs";
import { countFiches, ficheName, forgetFiches, freshFiches, keepFiches, writeFiche } from "./windows-fiches.mjs";

export const reserveDefaults = { reserveRoom: 500, reserveDepth: "mine" };
export const reserveRooms = [0, 200, 500, 1000, 2000];
export const newestKept = 150;

/** The titles worth keeping, those of the user first, then the last that came; with `everything`,
    the channels and all the others. What a category of adults holds is never prepared. */
export function reservePlan({ own, byKind, accepts, adult, everything }) {
  const taken = new Set(), order = [];
  const take = item => { if (item && !taken.has(item.id)) { taken.add(item.id); order.push(item); } };
  own.forEach(take);
  const shown = kind => (byKind[kind] || []).filter(item => accepts(item) && !adult(item.group));
  const latest = kind => {
    const titles = shown(kind), dated = titles.some(item => item.added);
    return { dated, titles: dated ? titles.sort((a, b) => (b.added || 0) - (a.added || 0)) : titles };
  };
  const films = latest("movie"), series = latest("series");
  for (const { dated, titles } of [films, series]) if (dated) titles.slice(0, newestKept).forEach(take);
  if (!everything) return order;
  shown("live").forEach(take);
  let film = 0;
  for (const title of series.titles) {
    while (film < films.titles.length && (films.titles[film].added || 0) > (title.added || 0)) take(films.titles[film++]);
    take(title);
  }
  films.titles.slice(film).forEach(take);
  return order;
}

const pause = time => new Promise(resolve => setTimeout(resolve, time));
/** `plan()` gives { source, items, pictures } or nothing; `playing()` and `rested()` say whether the computer is free. */
export function createReserve({ pictures, plan, playing, rested, address }) {
  let phase = "idle", done = 0, wanted = 0, kept = null, held = false, job = null;
  const told = new Set();
  const tell = () => { for (const one of told) one(); };
  const say = next => { if (phase !== next) { phase = next; tell(); } };
  const waiting = () => held ? "paused" : playing() ? "playing" : rested() < 4000 ? "rest" : null;
  async function rest(signal) {
    for (let reason; (reason = waiting());) {
      say(reason);
      await pause(reason === "rest" ? 1000 : 2000);
      signal.throwIfAborted();
    }
    signal.throwIfAborted();
    say("working");
  }
  const count = (more = 1) => { done += more; tell(); };
  class Stop extends Error { constructor(why) { super(why); this.why = why; } }
  async function keepPictures(list, signal) {
    let missed = 0, absent = 0;
    for (let next = 0; next < list.length; next += 2) {
      await rest(signal);
      if (await pictures.full()) { count(list.length - next); return; }
      const came = await Promise.all(list.slice(next, next + 2).map(one => pictures.ahead(one)));
      signal.throwIfAborted();
      if (came.includes("busy")) throw new Stop("refused");
      // Lists name many pictures that no longer exist, and their server says so: a long run of
      // silences tells that the network is gone, a much longer one of absences, that it has nothing.
      if (came.includes("kept")) missed = absent = 0;
      else for (const one of came) if (one === "silent") missed++; else absent++;
      if (missed >= 60 || absent >= 600) throw new Stop("silent");
      count(came.length);
    }
  }
  async function askFiches({ source }, list, signal) {
    let failures = 0, unkept = 0;
    for (const item of list) {
      await rest(signal);
      try {
        if (item.kind === "movie") await source.details(item.id, signal);
        else { await source.freshEpisodes(item.id, signal); await source.freshSeries(item.id, signal); }
        failures = 0;
      } catch (error) {
        signal.throwIfAborted();
        if ([401, 403, 429].includes(error?.status)) throw new Stop("refused");
        if (error?.status === 404) unkept = await writeFiche(source.filterID, "info", ficheName(item), null) ? 0 : unkept + 1;
        else if (++failures >= 5) throw new Stop("silent");
      }
      if (unkept >= 5) throw new Stop("full");
      count();
      await pause(600);
    }
  }
  async function measure() {
    const [fiches, held] = await Promise.all([countFiches(), pictures.census().catch(() => null)]);
    kept = { fiches: fiches.count, pictures: held?.count || 0, bytes: fiches.bytes + (held?.bytes || 0) };
    tell();
  }
  async function begin(after = 6000) {
    job?.abort();
    const mine = job = new AbortController(), { signal } = mine;
    done = wanted = 0;
    say(held ? "paused" : "idle");
    try {
      await pause(after);
      await rest(signal);
      say("counting");
      const made = await plan();
      signal.throwIfAborted();
      if (!made) { say("idle"); return; }
      const { source, items } = made, fresh = source.details || source.freshEpisodes ? await freshFiches(source.filterID) : null;
      const asked = new Set();
      for (const item of items) { const one = address(item); if (one) asked.add(one); }
      const list = made.pictures ? await pictures.missing([...asked].slice(0, 20000)) : [];
      const sheets = fresh ? items.filter(item => (item.kind === "movie" ? source.details : item.kind === "series" && source.freshEpisodes) && !fresh.has(ficheName(item))) : [];
      signal.throwIfAborted();
      wanted = list.length + sheets.length;
      tell();
      const both = new AbortController(), stop = () => both.abort(signal.reason);
      signal.addEventListener("abort", stop, { once: true });
      // What stops the one stops the other, at once.
      const runs = [keepPictures(list, both.signal), askFiches(made, sheets, both.signal)].map(run => run.catch(error => { both.abort(error); throw error; }));
      await Promise.allSettled(runs);
      await Promise.all(runs);
      say("done");
    } catch (error) {
      if (signal.aborted) return;
      say(error.why || error.cause?.why || "silent");
    }
    if (!signal.aborted) await measure();
  }
  return {
    begin, measure,
    state: () => ({ phase, done, wanted, kept, running: ["counting", "working", "playing", "rest"].includes(phase) }),
    pause() { held = true; if (["counting", "working", "playing", "rest"].includes(phase)) say("paused"); },
    resume() { held = false; if (phase === "paused") say("rest"); if (!job || ["done", "refused", "silent", "full", "idle"].includes(phase)) void begin(0); },
    async give(room) { await pictures.give(room); await measure(); },
    async empty() { job?.abort(); say("idle"); done = wanted = 0; await Promise.all([pictures.empty(), forgetFiches()]); await measure(); },
    watch(one) { told.add(one); return () => told.delete(one); },
  };
}
export { forgetFiches, keepFiches };

const words = {
  seen: "Rien n’est préparé. L’appareil garde les titres que vous parcourez, leurs voisins et les épisodes des séries que vous suivez.",
  mine: "Vos favoris, vos listes, votre dock, vos derniers titres vus et les derniers ajouts. La préparation avance quand rien ne joue et que la télécommande se repose.",
};
/** « Jaquettes et résumés gardés », in the page of the library. */
export function reserveCard(group, { reserve, choice, prefs, save }) {
  const size = room => room === 0 ? t("Aucune") : room < 1000 ? new Intl.NumberFormat(interfaceLocale, { style: "unit", unit: "megabyte" }).format(room)
    : new Intl.NumberFormat(interfaceLocale, { style: "unit", unit: "gigabyte" }).format(room / 1000);
  choice("Place pour les jaquettes", "reserveRoom", reserveRooms.map(room => [room, size(room)]));
  const depth = choice("Préparer à l’avance", "reserveDepth", [["seen", "Non"], ["mine", "Mes titres"], ["all", "Toute la bibliothèque"]]);
  const explained = el("p", null, "secondary-text"), summary = el("p", null, "state-line"), standing = el("div", null, "reserve-state"), keys = el("div", null, "inline");
  group.append(explained, summary, standing, keys);
  const figure = number => number.toLocaleString(interfaceLocale);
  const bytes = value => value < 1e6 ? new Intl.NumberFormat(interfaceLocale, { style: "unit", unit: "kilobyte", maximumFractionDigits: 0 }).format(value / 1e3)
    : value < 1e9 ? new Intl.NumberFormat(interfaceLocale, { style: "unit", unit: "megabyte", maximumFractionDigits: 1 }).format(value / 1e6)
    : new Intl.NumberFormat(interfaceLocale, { style: "unit", unit: "gigabyte", maximumFractionDigits: 2 }).format(value / 1e9);
  const line = el("p", null, "secondary-text"), bar = el("progress");
  line.setAttribute("role", "status");
  const key = (title, run, sign, cls = "") => namedButton(t(title), run, sign, "desk-key " + cls);
  const begin = key("Préparer maintenant", () => void reserve.begin(0), "down"), hold = key("Mettre en pause", () => reserve.pause(), "pause"), go = key("Reprendre", () => reserve.resume(), "play");
  const empty = key("Vider", ask, "trash", "danger");
  keys.append(hold, go, begin, empty);
  function ask() {
    const box = el("dialog", null, "glass desk-decision"), answers = el("div", null, "inline"), title = el("h2", t("Vider les jaquettes et les résumés gardés ?"));
    title.id = "desk-decision-title";
    box.setAttribute("aria-labelledby", title.id);
    const cancel = namedButton(t("Annuler"), () => box.close(), "close", "desk-key");
    answers.append(namedButton(t("Vider"), () => { box.close(); void reserve.empty(); }, "trash", "desk-key danger"), cancel);
    box.append(title, el("p", t("Vos listes, vos favoris et vos positions de lecture ne changent pas. Les jaquettes seront redemandées quand elles s’afficheront.")), answers);
    box.addEventListener("close", () => { box.remove(); empty.focus(); }, { once: true });
    document.body.append(box);
    showDialog(box);
    cancel.focus();
  }
  function show() {
    const { phase, done, wanted, kept, running } = reserve.state(), chosen = prefs.reserveDepth, at = t("%@ sur %@", figure(done), figure(wanted));
    explained.textContent = t(words[chosen] || "Les jaquettes des titres de vos langues et de vos pays, tant qu’il reste de la place, et leurs résumés quand la source en donne. Chaque résumé est demandé au fournisseur, un par un : cela peut prendre des heures. La préparation avance quand rien ne joue et reprend où elle s’était arrêtée.");
    summary.hidden = !kept;
    if (kept) summary.replaceChildren(icon("drive"), t("Fiches : %@ · Jaquettes : %@ · %@", figure(kept.fiches), figure(kept.pictures), bytes(kept.bytes)));
    const text = { counting: t("Recherche de ce qui manque…"), working: t("Préparation : %@", at), playing: t("En attente de la fin de la lecture : %@", at),
      rest: wanted ? t("Préparation : %@", at) : t("La préparation va commencer."), paused: wanted ? t("En pause : %@", at) : t("Préparation en pause."),
      done: t("Préparation terminée. La prochaine mise à jour de la liste ajoutera ses nouveautés."),
      refused: t("Le fournisseur a refusé la suite : nouvelle tentative à la prochaine ouverture."),
      silent: t("Plus de réponse : la préparation reprendra à la prochaine ouverture."),
      full: t("L’appareil n’a pas pu garder les fiches : la préparation s’est arrêtée.") }[chosen === "seen" ? "" : phase];
    if (text) { if (line.textContent !== text) line.textContent = text; bar.max = wanted || 1; bar.value = Math.min(done, wanted); }
    if (!text) standing.replaceChildren(); else if (!line.isConnected) standing.replaceChildren(line, bar);
    bar.hidden = !wanted || phase === "done";
    hold.hidden = chosen === "seen" || !running;
    go.hidden = chosen === "seen" || phase !== "paused";
    begin.hidden = chosen === "seen" || running || phase === "paused";
    empty.disabled = !kept?.bytes;
  }
  const stop = reserve.watch(() => { if (group.isConnected) show(); else stop(); });
  depth.addEventListener("click", show);
  show();
  void reserve.measure();
}
