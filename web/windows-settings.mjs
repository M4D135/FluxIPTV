// The pages of the settings on Windows, as PlaybackSettingsView.swift draws them on the Mac
// (David, 18/12: « elle devait etre 100% pixel perfect comme la version macosx »).
import { t, interfaceLanguages, interfaceLocale } from "./interface-language.mjs";
import { el, button, namedButton, icon, badge, rooms, textCount, showDialog, captionedKey, renameKey } from "./desktop.mjs";
import { spaces, themePreview, themes } from "./appearance.mjs";
import { keepsOwn, planOf, screens, themeFamilies, themeWords } from "./windows-backdrops.mjs";
import { remoteSettings } from "./remote-settings.mjs";
import { advice, engineName, findings, heading, measures, summary, tells } from "./windows-report.mjs";
import { exportReport } from "./playback-panels.mjs";
import { colourThemes, coloursOf, rgb, shades, themeScopes } from "./windows-colours.mjs";

const lilac = "#c9baff", cyan = "#3cd3fe", pale = "#add1f5";
/** Each page with its sign, its colour and its line of words; `first` opens a group of the column. */
export const deskPages = [
  { name: "Sources", sign: "stack", tint: "#54dfcb", subtitle: "Vos abonnements et vos playlists." },
  { name: "Apparence", sign: "palette", tint: lilac, subtitle: "Langue, sélection, thème, fonds, couleurs et fiches.", first: true },
  { name: "Graphismes", sign: "dial", tint: lilac, subtitle: "Qualité selon l’appareil, comme dans un jeu, et chacun de ses réglages." },
  { name: "Dock", sign: "dockbar", tint: lilac, subtitle: "Emplacement, loupe, icônes, raccourcis et dossiers." },
  { name: "Télécommande", sign: "keyboard", tint: lilac, subtitle: "Profils, touches du clavier et raccourcis." },
  { name: "Vidéo", sign: "playbox", tint: cyan, subtitle: "Moteur de lecture et déplacements dans la vidéo.", first: true },
  { name: "Réseau", sign: "wifi", tint: cyan, subtitle: "Compromis entre zapping et stabilité." },
  { name: "Audio et sous-titres", sign: "audio", tint: cyan, subtitle: "Pistes du média en cours et volume." },
  { name: "Bibliothèque", sign: "books", tint: pale, subtitle: "Historique de lecture et confidentialité.", first: true },
  { name: "Diagnostic", sign: "pulse", tint: pale, subtitle: "État du lecteur, sans adresse ni mot de passe." },
];

/** A choice of the Mac: its name, then its keys in a line that wraps. */
function chips(label, options, chosen, choose) {
  const row = el("fieldset", null, "prefs-choice");
  row.append(el("legend", label));
  for (const [value, title] of options) {
    const key = button(title, () => {
      if (choose(value) === false) return;
      for (const other of row.querySelectorAll("button")) other.setAttribute("aria-pressed", String(other === key));
    });
    key.setAttribute("aria-label", label + " · " + title);
    key.setAttribute("aria-pressed", String(value === chosen));
    row.append(key);
  }
  return row;
}

/** A choice whose line of words follows what is chosen. */
export function told(group, label, key, names, words, prefs, save, enabled = true) {
  const caption = el("p", t(words[prefs[key]] || ""), "secondary-text");
  const row = chips(t(label), Object.entries(names).map(([value, name]) => [value, t(name)]), prefs[key],
    value => { save(key, value); caption.textContent = t(words[value]); });
  row.disabled = !enabled;
  group.append(row, caption);
  return caption;
}

export function languageChips(chosen, choose) {
  const row = el("fieldset", null, "prefs-choice language-choice");
  row.setAttribute("aria-label", t("Langue"));
  for (const [code, name] of [["system", t("Langue de l’appareil")], ...interfaceLanguages]) {
    const key = button(name, () => {
      for (const other of row.children) { other.setAttribute("aria-pressed", String(other === key)); other.removeAttribute("id"); }
      key.id = "interface-language";
      choose(code);
    });
    if (code !== "system") { key.lang = code; key.dir = "auto"; }
    if (code === chosen) key.id = "interface-language";
    key.setAttribute("aria-pressed", String(code === chosen));
    key.append(icon("check"));
    row.append(key);
  }
  return row;
}

/** The subscription as its provider told it: until when, and how many screens at once. */
const accountTerms = ({ expires, connections, trial } = {}) => [
  expires && t("Abonnement jusqu’au %@", new Date(expires).toLocaleDateString(interfaceLocale, { day: "numeric", month: "long", year: "numeric" })),
  connections && t("Écrans en même temps : %@", String(connections)),
  trial && t("Essai"),
].filter(Boolean).join("  ·  ");
/** The subscription in use: its name, what it holds, until when, and its three keys. */
export function deskAccount(source, ctx) {
  const row = el("div", null, "source-row active-source");
  const told = el("div"), name = el("div", null, "source-name");
  name.append(el("strong", source.label), badge(t("ACTIVE"), "cyan"));
  told.append(name, el("small", [t(source.type), ...["direct", "films", "series"].map(room =>
    textCount(source.items.filter(item => item.kind === rooms[room].kind).length, rooms[room].one, rooms[room].many))].join("  ·  ")));
  const terms = accountTerms(source.account);
  if (terms) told.append(el("small", terms, "source-terms"));
  if (source.xtreamRoute) told.append(el("small", t("Compte Xtream") + " · " + source.xtreamRoute, "source-terms"));
  const again = namedButton(t("Actualiser"), ctx.refresh, "refresh", "action-key");
  again.dataset.refresh = "";
  row.append(icon(source.type === "Xtream Codes" ? "server" : "file"), told, ...sourceKeys(again, () => ctx.edit("active"), ctx.disconnect));
  return row;
}
/** The keys of a source: what it is for, Modifier, Supprimer, then the question before it goes. */
function sourceKeys(first, edit, remove) {
  const keys = el("div", null, "source-keys"), asking = el("div", null, "source-keys");
  const ask = namedButton(t("Supprimer"), () => { keys.hidden = true; asking.hidden = false; asking.querySelector("button").focus(); }, "trash");
  ask.classList.add("action-key");
  keys.append(first, namedButton(t("Modifier"), edit, "pencil", "action-key"), ask);
  asking.append(el("strong", t("Supprimer cette source ?")),
    namedButton(t("Annuler"), () => { asking.hidden = true; keys.hidden = false; ask.focus(); }, "close", "action-key"),
    namedButton(t("Supprimer"), remove, "trash", "action-key danger"));
  asking.hidden = true;
  return [keys, asking];
}
/** The sources that wait under the active one, as on the Mac: a press on « Utiliser » opens another. */
export function waitingAccounts(ctx) {
  const list = el("div", null, "waiting-sources");
  const show = async () => {
    const sources = await ctx.waiting().catch(() => []);
    list.replaceChildren(...sources.map(({ id, note, config }) => {
      const row = el("div", null, "source-row"), told = el("div"), name = el("div", null, "source-name");
      name.append(el("strong", note?.label || config?.name || t("Playlist locale")));
      told.append(name, el("small", [t(note?.type || "Xtream Codes"), ...Object.values(rooms).filter(room => note?.totals?.[room.kind]).map(room =>
        textCount(note.totals[room.kind], room.one, room.many))].join("  ·  ")));
      const terms = accountTerms(note?.account);
      if (terms) told.append(el("small", terms, "source-terms"));
      const use = namedButton(t("Utiliser"), () => { use.disabled = true; void ctx.use(id); }, "checked", "action-key use");
      row.append(icon(note?.type === "Xtream Codes" ? "server" : "file"), told, ...sourceKeys(use, () => ctx.edit(id), async () => { await ctx.drop(id).catch(() => {}); await show(); }));
      return row;
    }));
    list.hidden = !sources.length;
  };
  list.hidden = true;
  void show();
  return list;
}

const own = (prefs, type) => screens.filter(room => keepsOwn(prefs, type, room));

/** The theme of the dock and of the windows, then the pictures behind the screens. */
export function deskThemes({ card, group, deskKey, info, prefs, save, studio, playing, change }) {
  if (!playing) {
    card("Thème", "L’apparence du dock et des fenêtres, sur tous les écrans ou écran par écran.");
    const keys = el("div", null, "desk-keys"), apart = own(prefs, "theme");
    keys.append(captionedKey(t("Essayer en plein écran"), () => studio("theme"), "expand", "desk-key main theme-studio"));
    group().append(keys);
    if (apart.length) {
      keys.append(captionedKey(t("Le même thème sur tous les écrans"), () => { for (const space of apart) save("theme_" + space, "follow"); change(); }, "globe", "desk-key"));
      info(t("Gardent leur propre thème :") + " " +
        apart.map(space => t(spaces[space]) + " (" + t(themes[prefs["theme_" + space]] || "") + ")").join(", ") + ".");
    }
    told(group(), "Le thème habille", "themeScope", themeScopes, {
      everywhere: "Verre et Sans fond laissent aux fenêtres le verre de l’application.",
      dock: "Les fenêtres gardent le verre de l’application.",
      windows: "Le dock garde le verre de l’application ; Verre et Sans fond y laissent aussi les fenêtres.",
    }, prefs, save);
    const tiles = [];
    for (const [title, names] of themeFamilies) {
      const grid = el("div", null, "theme-tiles");
      for (const name of names) {
        const tile = button("", () => {
          save("theme_all", name);
          for (const other of tiles) other.setAttribute("aria-pressed", String(other === tile));
        });
        tile.append(themePreview(name), icon("checkedfull"), el("strong", t(themes[name])), el("small", t(themeWords[name])));
        tile.setAttribute("aria-label", t("Thème") + " · " + t(themes[name]));
        tile.setAttribute("aria-pressed", String((prefs.theme_all || "glass") === name));
        tiles.push(tile);
        grid.append(tile);
      }
      group().append(el("h3", t(title)), grid);
    }
  }
  card("Fonds d’écran", "Les images derrière chaque écran, seules ou en diaporama.");
  const line = el("div", null, "backdrop-line"), { mode, shown: album } = planOf(prefs, "all"), apart = own(prefs, "art").length;
  const all = mode === "automatic" ? t("Automatique") : mode === "plain" ? t("Fond uni")
    : album.length > 1 ? t("Diaporama") + " (" + album.length + ")" : t("Image fixe");
  line.append(el("span", all + " · " + (apart ? t("Écran par écran") + " (" + apart + ")" : t("Tous les écrans"))),
    captionedKey(t("Essayer en plein écran"), () => studio("art"), "expand", "desk-key main"));
  group().append(line);
  card("Couleurs des écrans", "La couleur des repères de chaque écran (titres, barres, touches) et celle de son fond quand il n’a pas d’image.");
  for (const [kind, title] of [["movie", "Films"], ["series", "Séries"], ["live", "TV"]]) {
    const grid = el("div", null, "colour-tiles");
    for (const [name, { title: label, subtitle }] of Object.entries(colourThemes)) {
      const tile = button("", () => {
        save("colours_" + kind, name);
        for (const other of grid.children) other.setAttribute("aria-pressed", String(other === tile));
      }), dots = el("span", null, "colour-dots"), palette = coloursOf({ ["colours_" + kind]: name }, kind);
      for (const colour of palette) dots.append(el("i")), dots.lastChild.style.background = rgb(colour);
      dots.append(icon("checkedfull"));
      tile.style.setProperty("--accent", rgb(palette[2]));
      tile.append(dots, el("strong", t(label)), el("small", t(subtitle)));
      tile.setAttribute("aria-label", t(title) + " · " + t(label));
      tile.setAttribute("aria-pressed", String((prefs["colours_" + kind] || "neo90") === name));
      grid.append(tile);
    }
    group().append(el("h3", t(title)), grid);
  }
  card("Image du titre", "Derrière le film ou la série sélectionnés, leur image remplit l’écran. Elle est assombrie là où se lisent la fiche, le haut de l’écran et les titres, davantage sur une image claire.");
  const shown = prefs.sleeves !== "off";
  const caption = told(group(), "Assombrissement", "shade", shades, {
    none: "Dans le catalogue, chaque lettre devient noire ou blanche selon la couleur du fond.",
    light: "Un voile léger sous le texte, plus dense sur une image claire.",
    medium: "Un voile plus dense renforce le contraste sous le texte.",
    strong: "Le plus sombre, comme jusqu’à la 0.9.15.",
  }, prefs, save, shown);
  if (!shown) caption.textContent = t("Les jaquettes sont masquées (Fiches et jaquettes) : les écrans gardent leur fond.");
}

let minutes = 30, episodes = 1;
export function deskTimer(group, { timer, item, timed }) {
  const told = el("p"), stop = captionedKey(t("Annuler la minuterie"), () => { timer.cancel(); timed(); tell(); }, "close", "desk-key");
  function tell() {
    const { deadline, count } = timer.state;
    told.textContent = deadline ? t("Arrêt à %@", new Date(deadline).toLocaleTimeString(interfaceLocale, { hour: "2-digit", minute: "2-digit" }))
      : count ? t("%@ épisodes", count) : "";
    told.hidden = stop.hidden = !told.textContent;
  }
  const start = (label, run) => captionedKey(t(label), () => { if (run()) { timed(); tell(); } }, "clock", "desk-key");
  group.append(told, chips(t("Durée"), [5, 10, 15, 20, 30, 45, 60, 90, 120, 180].map(n => [n, n + " min"]), minutes, n => { minutes = n; }),
    start("Arrêter après cette durée", () => timer.minutes(minutes)));
  if (item?.kind === "episode" && item.seriesKey) group.append(
    chips(t("Épisodes"), Array.from({ length: 20 }, (_, n) => [n + 1, String(n + 1)]), episodes, n => { episodes = n; }),
    start("Arrêter après ces épisodes", () => timer.episodes(episodes, item.seriesKey)));
  group.append(stop);
  tell();
}

/** The languages of the profile, then the tracks and the sound of what plays. */
export function deskTracks({ card, group, ctx, change }) {
  const { desk, playback } = ctx, chosen = { audioLanguage: "auto", subtitleLanguage: "auto", subtitleMode: "auto", ...desk.preferences() };
  const prefer = key => value => desk.prefer({ ...chosen, [key]: value }) && (chosen[key] = value, undefined);
  const languages = [["auto", t("Automatique")], ["fr", "Français"], ["en", "English"], ["de", "Deutsch"], ["es", "Español"], ["it", "Italiano"], ["pt", "Português"], ["ja", "日本語"]];
  card("Préférences de pistes", "Les choix effectués dans le lecteur sont prioritaires.");
  group().append(
    chips(t("Langue audio"), languages, chosen.audioLanguage || "auto", prefer("audioLanguage")),
    chips(t("Sous-titres"), [["auto", t("Automatique")], ["off", t("Désactivés")], ["always", t("Langue préférée")], ["forced", t("Sous-titres forcés")]],
      chosen.subtitleMode || "auto", prefer("subtitleMode")),
    chips(t("Langue des sous-titres"), languages, chosen.subtitleLanguage || "auto", prefer("subtitleLanguage")));
  card("Pistes du flux", "Ces choix s’appliquent tout de suite au média en cours, quel que soit le moteur.");
  if (!playback) group().append(el("p", t("Lancez une vidéo pour choisir ses pistes.")));
  else {
    const tracks = desk.tracks();
    for (const [kind, title, none] of [["audio", "Audio", "Ce flux n’annonce pas ses pistes audio."], ["subtitles", "Sous-titres", "Ce flux n’annonce aucun sous-titre."]]) {
      const list = el("div", null, "track-list");
      list.append(el("h4", t(title)));
      if (!tracks[kind].length) list.append(el("p", t(none)));
      for (const track of tracks[kind]) {
        const key = button(track.id === -1 ? t("Désactivés") : track.label, () => { desk.select(kind, track.id); setTimeout(change, 150); },
          track.selected ? "checkedfull" : "circle");
        key.setAttribute("aria-pressed", String(track.selected));
        list.append(key);
      }
      group().append(list);
    }
  }
  const { video } = desk, row = el("div", null, "volume-line"), slider = el("input");
  Object.assign(slider, { type: "range", min: "0", max: "100" });
  slider.setAttribute("aria-label", t("Volume"));
  const mute = namedButton(t("Sourdine"), () => { video.muted = !video.muted; tell(); }, "audio", "desk-key");
  function tell() {
    slider.value = String(Math.round(video.volume * 100));
    slider.style.setProperty("--at", slider.value + "%");
    renameKey(mute, t(video.muted ? "Rétablir le son" : "Sourdine"), video.muted ? "mute" : "audio");
  }
  slider.oninput = () => { video.volume = slider.valueAsNumber / 100; video.muted = false; tell(); };
  tell();
  row.append(el("span", t("Volume")), slider, mute);
  group().append(row);
}

/** How many positions are kept, and the key that forgets them. */
export function deskHistory(group, told, desk) {
  const tell = () => { told.textContent = t("%lld positions enregistrées").replace("%lld", desk.positions()); };
  const clear = captionedKey(t("Effacer l’historique"), () => {
    const box = el("dialog", null, "glass desk-decision"), keys = el("div", null, "inline");
    const title = el("h2", t("Effacer les positions de reprise ?"));
    title.id = "desk-decision-title";
    box.setAttribute("aria-labelledby", title.id);
    const cancel = namedButton(t("Annuler"), () => box.close(), "close", "desk-key");
    keys.append(namedButton(t("Effacer"), () => { desk.clear(); tell(); box.close(); }, "trash", "desk-key danger"), cancel);
    box.append(title, keys);
    box.addEventListener("close", () => { box.remove(); clear.key.focus(); }, { once: true });
    document.body.append(box);
    showDialog(box);
    cancel.focus();
  }, "trash", "desk-key danger");
  tell();
  group.append(clear, el("p", t("Les identifiants restent dans le stockage choisi pour chaque source. Les sources et les favoris ne sont pas supprimés par cette action."), "secondary-text"));
  if (globalThis.dockWindows?.openLink) {
    const policy = captionedKey(t("Politique de confidentialité"), () => void privacyWindow(policy.key), "globe", "desk-key");
    group.append(policy);
  }
}
/** The policy that comes with the application (docs/CONFIDENTIALITE-WINDOWS.md), and its page in line. */
export async function privacyWindow(from) {
  const told = await fetch("./confidentialite.md").then(answer => answer.ok ? answer.text() : "").catch(() => "");
  const box = el("dialog", null, "glass desk-policy"), head = el("header"), body = el("div", null, "policy-text"), title = el("h2", t("Politique de confidentialité"));
  title.id = "desk-policy-title";
  box.setAttribute("aria-labelledby", title.id);
  const close = namedButton(t("Fermer"), () => box.close(), "close", "desk-key");
  head.append(title, close);
  body.tabIndex = 0;
  for (const part of told.trim().replace(/\r\n?/g, "\n").replace(/ (?=[:;?!»›])|(?<=«) /g, "\u00a0").split("\n\n").filter(part => !part.startsWith("# "))) {
    if (part.startsWith("## ")) { body.append(el("h3", part.slice(3))); continue; }
    const text = el("p");
    part.split(/\[([^\]]+)\]\((https:[^)\s]+)\)/).forEach((piece, at, all) => {
      if (at % 3 === 0) text.append(piece); else if (at % 3 === 1) text.append(linkKey(piece, all[at + 1]));
    });
    body.append(text);
  }
  body.append(linkKey(t("Version en ligne"), "https://github.com/M4D135/FluxIPTV/blob/main/docs/CONFIDENTIALITE-WINDOWS.md"));
  box.append(head, body);
  box.addEventListener("close", () => { box.remove(); from?.focus(); }, { once: true });
  document.body.append(box);
  showDialog(box);
  body.focus();
}

/** An address that opens in the browser of the computer; its process only opens those it knows. */
function linkKey(name, address) {
  const key = button(name, () => globalThis.dockWindows.openLink?.(address), null, "outer-link");
  key.setAttribute("role", "link");
  return key;
}
/** The state of the player and its measures, read again every two seconds while the page stands. */
export function deskReport({ card, group, info, ctx, deskKey, update }) {
  const states = { opening: "Chargement…", reconnecting: "Reconnexion…", playing: "Lecture", paused: "Pause", ended: "Terminé", failed: "Échec" };
  const line = (sign, text) => { const row = el("p", null, "state-line"); if (sign) row.append(icon(sign)); row.append(text); return row; };
  card("État du lecteur", "Aucune adresse de flux ni aucun mot de passe ne sont affichés ici.");
  const state = el("div", null, "state-lines");
  group().append(state);
  // What failed may play in another version of the same title.
  if (ctx.playback && ctx.desk.report()?.state === "failed")
    for (const other of ctx.desk.others()) deskKey(t("Essayer %@", other.title), () => { ctx.goBack(); ctx.desk.play(other); }, "play");
  if (ctx.playback) deskKey("Réessayer le flux", () => { ctx.desk.retry(); ctx.goBack(); }, "refresh");
  if (ctx.restoreCause) info(t("Dernière reprise ratée : %@.", ctx.restoreCause));
  if (update) {
    const told = el("p", null, "secondary-text");
    told.setAttribute("role", "status");
    const check = deskKey("Rechercher une mise à jour…", async () => {
      if (check.key.getAttribute("aria-disabled") === "true") return;
      check.key.setAttribute("aria-disabled", "true");
      told.textContent = t("Vérification…");
      try { told.textContent = await update({ manual: true }) || ""; }
      catch { told.textContent = t("Vérification interrompue. Vous pouvez réessayer."); }
      finally { check.key.removeAttribute("aria-disabled"); }
    }, "refresh");
    group().append(told);
  }
  card("Mesures de lecture", "La lecture en cours, ou la dernière.");
  const measured = el("div", null, "state-lines player-measures");
  group().append(measured);
  const warned = (sign, text) => { const row = line(sign, text); row.classList.add("warned"); return row; };
  let shown = "";
  function tell() {
    const report = ctx.desk.report(), key = JSON.stringify(report);
    if (key === shown) return;
    shown = key;
    // Without a stream the chosen setting is told; the engine of the player, only for a stream in course.
    const playing = ctx.playback && report;
    state.replaceChildren(line("playbox", playing ? t("Moteur : %@", engineName(report)) : t("Moteur choisi : %@", t("Automatique"))),
      line(null, t("Reconnexions : %lld").replace("%lld", playing ? report.reconnections : 0)),
      line(null, playing ? t(states[report.state] || "Indisponible") : t("Aucun flux en cours")),
      line("checked", t("Mode normal")));
    if (!report) { measured.replaceChildren(line(null, t("Lisez une chaîne ou un film : ses mesures s’affichent ici."))); return; }
    const found = findings(report);
    measured.replaceChildren(...found.map(one => warned("warning", t(advice[one]))),
      ...(!found.length && tells(report) && report.state !== "failed" ? [line("checked", t("Lecture régulière."))] : []),
      ...measures(report).map(text => line(null, text)));
  }
  tell();
  const timer = setInterval(() => { if (measured.isConnected) tell(); else clearInterval(timer); }, 2000);
  deskKey("Exporter le diagnostic", () => exportReport(ctx.desk.report() || { schemaVersion: 1 }), "share");
  const shownAt = ctx.desk.report()?.openedAt, before = ctx.desk.journal().filter(report => report.openedAt !== shownAt);
  if (before.length) {
    card("Lectures précédentes", "Les dernières sur cet appareil, sans titre ni adresse.");
    for (const report of before) {
      const row = el("div", null, "earlier-report" + (findings(report).length ? " warned" : ""));
      row.append(el("p", heading(report)), el("small", summary(report)));
      group().append(row);
    }
  }
  card("Licences", "Les composants libres que contient l’application, et l’adresse de leur code.");
  for (const [name, detail, address] of [
    ["TVmaze", "Données de l’API · CC BY-SA 4.0", "www.tvmaze.com/api#licensing"],
    ["Internet Archive", "Bandes-annonces de sa collection de films", "archive.org/details/movie_trailers"],
    ["iTunes Store", "Extraits de films de sa boutique en ligne", "itunes.apple.com"],
    ["Wikidata", "Titre original et langue des films, CC0", "wikidata.org"],
    ["hls.js", "Apache 2.0", "github.com/video-dev/hls.js"],
    ["mpegts.js", "Apache 2.0", "github.com/xqq/mpegts.js"],
    ["Electron", "MIT", "github.com/electron/electron"],
    ["Inter", "SIL Open Font License 1.1", "github.com/rsms/inter"],
  ]) {
    const row = el("div", null, "licence-row"), head = el("p");
    head.append(el("strong", name), " ", el("span", t(detail)));
    row.append(head, linkKey(address, "https://" + address));
    group().append(row);
  }
  info(t("Les icônes, les fonds et les thèmes sont dessinés pour l’application."));
}

const backWords = {
  bar: "Depuis une grille ou une liste, Retour mène d’abord au bouton Retour de la barre du haut, d’où l’accueil et le dock sont à portée. Un second Retour quitte l’écran.",
  screen: "Retour revient tout de suite à l’écran précédent, comme avant la 0.9.4.",
  plan: "Retour encadre le haut, la colonne, le contenu, l’aperçu et le dock, et montre où mène chaque flèche : une flèche entre dans la partie voisine, OK referme, un second Retour quitte l’écran.",
};
/** What Back does in a catalogue, said under the choice, and the key that gives the keyboard back. */
export function deskBackChoice({ choice, info, deskKey, prefs, save, change }) {
  const row = choice("Retour dans un écran", "back", [["bar", "Remonter à la barre"], ["screen", "Quitter l’écran"], ["plan", "Montrer le plan"]]);
  info(t(backWords[prefs.back] || backWords.bar));
  const told = row.nextElementSibling;
  row.addEventListener("click", () => { told.textContent = t(backWords[prefs.back] || backWords.bar); });
  deskKey("Clavier par défaut", () => { save("back", "bar"); change(); }, "restart");
}

/** The keys of the keyboard, in one card: the profile, the actions, then what to do with them. */
export function deskRemote(remote) {
  const panel = remoteSettings(remote), [profileCard, status, actions, tools] = panel.children;
  panel.classList.add("prefs-card");
  const profiles = profileCard.querySelector(".remote-profiles");
  const caption = text => el("p", t(text), "secondary-text"), choice = el("fieldset", null, "prefs-choice");
  choice.append(el("legend", t("Profil de télécommande")), profiles);
  tools.querySelector("p").remove();
  for (const key of tools.children) key.classList.add("desk-key");
  panel.replaceChildren(el("h3", t("Configuration des touches")), caption("Choisissez une action, puis appuyez sur la touche à lui affecter."),
    choice, caption("Les affectations sont conservées séparément pour chaque profil. Seules les touches transmises par le système peuvent être détectées."),
    actions, tools, caption("Dans ce menu, les flèches, OK et Retour d’origine restent disponibles. Échap ou Retour/Menu annule la détection. Les raccourcis système et la saisie de texte sont conservés."), status);
  return panel;
}
