// The series sheet and the player use the same cards (EpisodeCard.swift).
import { button, el, image, namedButton, safeImage } from "./desktop.mjs";
import { t } from "./interface-language.mjs";
import { durationMinutes } from "./catalog-discovery.mjs";

// A provider often puts the series and S01E01 in front of every title.
export function episodeName(raw, series = "") {
  const trim = text => text.replace(/^[\s–—:|·.,;/_-]+|[\s–—:|·.,;/_-]+$/gu, "");
  series = String(series || "").trim();
  const names = [series, series.replace(/^[a-z]{2,4}\s*[-|:]\s*/i, "")];
  names.push(...names.map(name => name.replace(/\s*[(\[].*$/, "")));
  const place = /^(?:s\s*\d{1,3}\s*[ex]\s*\d{1,4}|\d{1,2}\s*x\s*\d{1,3}|(?:(?:saison|season|temporada|staffel)\s*\d{1,3}\W*)?(?:[ée]pisode|episodio|folge|ep|e)\.?\s*\d{1,4})(?![\p{L}\p{N}])/iu;
  let text = trim(String(raw || ""));
  for (let i = 0; i < 3 && text; i++) {
    const prefix = names.find(name => {
      if (name.length < 2 || text.slice(0, name.length).localeCompare(name, undefined, { sensitivity:"base" })) return false;
      const rest = text.slice(name.length).trimStart();
      return !rest || /^[–—:|·.,;/_-]/.test(rest) || place.test(rest);
    });
    const next = trim(prefix ? text.slice(prefix.length) : text.replace(place, ""));
    if (text === next) break;
    text = next;
  }
  return /^\d{1,4}$/.test(text) ? "" : text;
}

export function episodeCard(play, ep, series, index, entry = {}) {
  const number = ep.episode > 0 ? ep.episode : index + 1;
  const name = episodeName(ep.title, series.title);
  const label = t("Épisode %@", number);
  play.classList.add("episode-card");
  play.setAttribute("aria-label", [label, name].filter(Boolean).join(" · "));
  const still = el("span", String(number), "episode-art");
  still.setAttribute("aria-hidden", "true");
  // Each image removes itself on failure. Keep the number in place even for a broken URL.
  const photo = safeImage(ep.backdrop) || (ep.art !== series.art && safeImage(ep.art)) || safeImage(series.backdrop);
  if (photo) still.append(image(photo));
  const title = el("span", null, "episode-name");
  const line = el("strong", name || label);
  if (name) line.prepend(el("b", number + "  "));
  title.append(line);
  const resume = entry.resumable && Number.isFinite(entry.fraction);
  if (resume) {
    const progress = el("progress");
    progress.value = entry.fraction;
    progress.setAttribute("aria-label", t("Position de lecture"));
    title.append(progress);
  }
  const minutes = durationMinutes(ep.duration);
  const duration = !minutes ? ep.duration : minutes < 60 ? minutes + " min" :
    Math.floor(minutes / 60) + " h " + String(minutes % 60).padStart(2, "0");
  const state = entry.completed ? t("Vu") : resume ? Math.round(entry.fraction * 100) + " %" : "";
  const foot = [duration, state].filter(Boolean).join("  ·  ");
  if (foot) play.setAttribute("aria-description", foot);
  else play.removeAttribute("aria-description");
  play.replaceChildren(still, title, el("small", foot || " ", "episode-duration"));
}

// As in ViewingHistory.episodeToResume, return to the episode playing first.
function landing(list, playing, state) {
  const current = list.findIndex(ep => ep.id === playing);
  if (current >= 0) return current;
  let last = -1;
  list.forEach((ep, i) => {
    if (state(ep) && (last < 0 || state(ep).time > state(list[last]).time)) last = i;
  });
  if (last < 0) return 0;
  const entry = state(list[last]);
  if (!entry.completed || entry.resumable) return last;
  if (last + 1 < list.length) return last + 1;
  return Math.max(0, list.findIndex(ep => !state(ep)?.completed));
}

export function episodeBanner(panel, item, { state, clean, spoiler, play, mark, close }) {
  const series = item.seriesInfo || {};
  const seasons = new Map();
  for (const ep of item.sequence) {
    const number = String(ep.season ?? 1);
    if (!seasons.has(number)) seasons.set(number, []);
    seasons.get(number).push(ep);
  }
  const head = el("div", null, "episode-panel-head");
  const tabs = el("div", null, "series-seasons");
  tabs.setAttribute("aria-label", t("Saisons"));
  const dismiss = namedButton(t("Fermer la liste des épisodes"), close, "close");
  const rail = el("div", null, "episode-panel-list episode-list");
  head.append(tabs, dismiss);
  panel.setAttribute("aria-label", t("Liste des épisodes"));
  panel.replaceChildren(head, rail);
  panel.hidden = false;
  let selected, target;
  function count(tab) {
    const episodes = seasons.get(tab.dataset.season);
    const seen = episodes.filter(ep => state(ep)?.completed).length;
    const cover = series.seasons instanceof Map && !episodes.some(spoiler)
      && safeImage(series.seasons.get(Number(tab.dataset.season))?.art);
    if (!cover) tab.querySelector("img")?.remove();
    else if (!tab.querySelector("img")) tab.prepend(image(cover));
    tab.querySelector("small").textContent = seen === episodes.length ? "✓" : (seen ? seen + "/" : "") + episodes.length;
  }
  function point(event) {
    if (event.pointerType === "mouse" && (event.movementX || event.movementY)) event.currentTarget.focus({ preventScroll:true });
  }
  function show(tab) {
    if (selected === tab) return;
    selected?.setAttribute("aria-pressed", "false");
    selected = tab;
    tab.setAttribute("aria-pressed", "true");
    const list = seasons.get(tab.dataset.season);
    const start = landing(list, item.id, state);
    rail.replaceChildren();
    list.forEach((original, i) => {
      const row = el("div", null, "episode-panel-row");
      const card = button("", () => {
        close();
        if (original.id !== item.id) play(original);
      });
      if (original.id === item.id) card.setAttribute("aria-current", "true");
      if (i === start) target = card;
      const check = mark(original, () => {
        if (!row.isConnected) return;
        draw();
        count(tab);
      });
      check.classList.add("episode-panel-mark");
      function draw() {
        const entry = state(original);
        episodeCard(card, clean(original), series, i, entry);
        check.classList.toggle("is-watched", !!entry?.completed);
      }
      draw();
      card.onpointermove = point;
      card.oncontextmenu = event => { event.preventDefault(); check.focus(); };
      row.append(card, check);
      rail.append(row);
    });
    tab.scrollIntoView({ block:"nearest", inline:"center" });
    target.scrollIntoView({ block:"nearest", inline:"center" });
  }
  for (const number of seasons.keys()) {
    const tab = button(number === "0" ? t("Spéciaux") : t("Saison %@", number), () => {
      show(tab);
      target.focus();
    });
    tab.dataset.season = number;
    tab.append(el("small"));
    count(tab);
    tab.setAttribute("aria-pressed", "false");
    tab.onfocus = () => show(tab);
    tab.onpointermove = point;
    tabs.append(tab);
  }
  tabs.hidden = seasons.size < 2;
  show([...tabs.children].find(tab => tab.dataset.season === String(item.season ?? 1)) || tabs.firstElementChild);
  target.focus({ preventScroll:true });

  for (const strip of [tabs, rail]) {
    strip.onwheel = event => {
      if (event.ctrlKey || event.deltaX || !event.deltaY || strip.scrollWidth <= strip.clientWidth) return;
      event.preventDefault();
      strip.scrollLeft += event.deltaY * (event.deltaMode ? 30 : 1);
    };
  }
  // Keep the arrows inside the two rows even when the transport bar has timed out.
  head.onkeydown = rail.onkeydown = event => {
    if (event.altKey || event.ctrlKey || event.metaKey || event.defaultPrevented) return;
    const key = event.target.closest("button");
    if (!key) return;
    const row = key.closest(".episode-panel-row");
    const cell = row || key;
    const rtl = document.documentElement.dir === "rtl";
    const onMark = key.classList.contains("episode-panel-mark");
    const next = {
      [rtl ? "ArrowRight" : "ArrowLeft"]: key === dismiss ? (tabs.hidden ? target : selected) : cell.previousElementSibling,
      [rtl ? "ArrowLeft" : "ArrowRight"]: cell.nextElementSibling || (!row && key !== dismiss ? dismiss : null),
      Home: key === dismiss ? target : cell.parentElement.firstElementChild,
      End: key === dismiss ? dismiss : cell.parentElement.lastElementChild,
      ArrowUp: row ? tabs.hidden ? dismiss : selected : null,
      ArrowDown: row ? null : target,
    };
    if (!Object.hasOwn(next, event.key)) return;
    event.preventDefault();
    event.stopPropagation();
    const dest = next[event.key];
    if (!dest) return;
    const focus = dest.matches("button") ? dest : dest.querySelector(onMark ? ".episode-panel-mark" : ".episode-card");
    focus.focus({ preventScroll:true });
    (focus.closest(".episode-panel-row") || focus).scrollIntoView({block:"nearest", inline:"nearest"});
  };
}
