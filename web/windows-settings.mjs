// The pages of the settings on Windows, as PlaybackSettingsView.swift draws them on the Mac
// (David, 18/12: « elle devait etre 100% pixel perfect comme la version macosx »).
import { t, interfaceLanguages, interfaceLocale } from "./interface-language.mjs";
import { el, button, namedButton, icon, badge, rooms, textCount, showDialog } from "./desktop.mjs";
import { slidesFor, spaces, themePreview, themes } from "./appearance.mjs";
import { remoteSettings } from "./remote-settings.mjs";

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

/** The subscription in use: its name, what it holds, until when, and its three keys. */
export function deskAccount(source, ctx) {
  const row = el("div", null, "source-row active-source");
  const told = el("div"), name = el("div", null, "source-name");
  name.append(el("strong", source.label), badge(t("ACTIVE"), "cyan"));
  told.append(name, el("small", [t(source.type), ...["direct", "films", "series"].map(room =>
    textCount(source.items.filter(item => item.kind === rooms[room].kind).length, rooms[room].one, rooms[room].many))].join("  ·  ")));
  const { expires, connections, trial } = source.account || {};
  const terms = [
    expires && t("Abonnement jusqu’au %@", new Date(expires).toLocaleDateString(interfaceLocale, { day: "numeric", month: "long", year: "numeric" })),
    connections && t("Écrans en même temps : %@", String(connections)),
    trial && t("Essai"),
  ].filter(Boolean);
  if (terms.length) told.append(el("small", terms.join("  ·  "), "source-terms"));
  const keys = el("div", null, "source-keys"), asking = el("div", null, "source-keys");
  const again = button(t("Actualiser"), ctx.refresh, "refresh", "action-key");
  again.dataset.refresh = "";
  const ask = namedButton(t("Déconnecter la source"), () => { keys.hidden = true; asking.hidden = false; asking.querySelector("button").focus(); }, "trash");
  ask.classList.add("action-key");
  keys.append(again, button(t("Modifier"), ctx.open, "pencil", "action-key"), ask);
  asking.append(el("strong", t("Supprimer cette source ?")),
    button(t("Annuler"), () => { asking.hidden = true; keys.hidden = false; ask.focus(); }, "close", "action-key"),
    button(t("Supprimer"), ctx.disconnect, "trash", "action-key danger"));
  asking.hidden = true;
  row.append(icon(source.type === "Xtream Codes" ? "server" : "file"), told, keys, asking);
  return row;
}

const families = [
  ["Flux", ["glass", "vivid", "smoked", "neon", "floating"]],
  ["Téléphones et bureaux d’aujourd’hui", ["tactile", "pebbles", "frost"]],
  ["Années 2000", ["gel", "hills"]],
  ["Rétro", ["bevel", "eightColor", "fourColor", "greenDesk", "phosphor"]],
  ["Illustrés", ["neon90", "nightGlass", "artDeco", "amber", "ceramic"]],
];
const themeWords = {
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
const own = (prefs, type) => Object.keys(spaces).filter(space => space !== "all" && prefs[type + "_" + space] && prefs[type + "_" + space] !== "follow");

/** The theme of the dock and of the windows, then the pictures behind the screens. */
export function deskThemes({ card, group, deskKey, info, prefs, save, studio, playing }) {
  if (!playing) {
    card("Thème", "L’apparence du dock et des fenêtres, sur tous les écrans ou écran par écran.");
    deskKey("Essayer en plein écran", () => studio("theme"), "expand", "main");
    const apart = own(prefs, "theme");
    if (apart.length) info(t("Gardent leur propre thème :") + " " +
      apart.map(space => t(spaces[space]) + " (" + t(themes[prefs["theme_" + space]] || "") + ")").join(", ") + ".");
    const tiles = [];
    for (const [title, names] of families) {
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
  const line = el("div", null, "backdrop-line"), chosen = prefs.art_all || "default", apart = own(prefs, "art").length;
  const album = slidesFor(prefs, "all").length;
  const all = chosen === "default" ? t("Automatique") : chosen === "none" ? t("Fond uni")
    : chosen === "slides" ? t("Diaporama") + " (" + album + ")" : t("Image fixe");
  line.append(el("span", all + " · " + (apart ? t("Écran par écran") + " (" + apart + ")" : t("Tous les écrans"))),
    button(t("Essayer en plein écran"), () => studio("art"), "expand", "desk-key main"));
  group().append(line);
}

let minutes = 30, episodes = 1;
export function deskTimer(group, { timer, item, timed }) {
  const told = el("p"), stop = button(t("Annuler la minuterie"), () => { timer.cancel(); timed(); tell(); }, null, "desk-key");
  function tell() {
    const { deadline, count } = timer.state;
    told.textContent = deadline ? t("Arrêt à %@", new Date(deadline).toLocaleTimeString(interfaceLocale, { hour: "2-digit", minute: "2-digit" }))
      : count ? t("%@ épisodes", count) : "";
    told.hidden = stop.hidden = !told.textContent;
  }
  const start = (label, run) => button(t(label), () => { if (run()) { timed(); tell(); } }, null, "desk-key");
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
  const languages = [["auto", t("Automatique")], ["fr", "Français"], ["en", "English"], ["de", "Deutsch"], ["es", "Español"], ["it", "Italiano"], ["pt", "Português"]];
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
  const mute = button("", () => { video.muted = !video.muted; tell(); }, null, "desk-key");
  function tell() {
    slider.value = String(Math.round(video.volume * 100));
    slider.style.setProperty("--at", slider.value + "%");
    mute.textContent = t(video.muted ? "Rétablir le son" : "Sourdine");
  }
  slider.oninput = () => { video.volume = slider.valueAsNumber / 100; video.muted = false; tell(); };
  tell();
  row.append(el("span", t("Volume")), slider, mute);
  group().append(row);
}

/** How many positions are kept, and the key that forgets them. */
export function deskHistory(group, told, desk) {
  const tell = () => { told.textContent = t("%lld positions enregistrées").replace("%lld", desk.positions()); };
  const clear = button(t("Effacer l’historique"), () => {
    const box = el("dialog", null, "glass desk-decision"), keys = el("div", null, "inline");
    const title = el("h2", t("Effacer les positions de reprise ?"));
    title.id = "desk-decision-title";
    box.setAttribute("aria-labelledby", title.id);
    const cancel = button(t("Annuler"), () => box.close(), null, "desk-key");
    keys.append(button(t("Effacer"), () => { desk.clear(); tell(); box.close(); }, null, "desk-key danger"), cancel);
    box.append(title, keys);
    box.addEventListener("close", () => { box.remove(); clear.focus(); }, { once: true });
    document.body.append(box);
    showDialog(box);
    cancel.focus();
  }, null, "desk-key danger");
  tell();
  group.append(clear, el("p", t("Les identifiants restent dans le stockage choisi pour chaque source. Les sources et les favoris ne sont pas supprimés par cette action."), "secondary-text"));
}

/** The state of the player and its measures, read again every two seconds while the page stands. */
export function deskReport({ card, group, info, ctx, deskKey, update }) {
  const states = { opening: "Chargement…", reconnecting: "Reconnexion…", playing: "Lecture", paused: "Pause", ended: "Terminé", failed: "Échec" };
  const engines = { native: "HTML vidéo", hls: "HLS.js", ts: "MPEG-TS" };
  const line = (sign, text) => { const row = el("p", null, "state-line"); if (sign) row.append(icon(sign)); row.append(text); return row; };
  card("État du lecteur", "Aucune adresse de flux ni aucun mot de passe ne sont affichés ici.");
  const state = el("div", null, "state-lines");
  group().append(state);
  if (ctx.restoreCause) info(t("Dernière reprise ratée : %@.", ctx.restoreCause));
  if (update) {
    const told = el("p", null, "secondary-text");
    told.setAttribute("role", "status");
    const check = deskKey("Rechercher une mise à jour…", async () => {
      if (check.getAttribute("aria-disabled") === "true") return;
      check.setAttribute("aria-disabled", "true");
      told.textContent = t("Vérification…");
      try { told.textContent = await update({ manual: true }) || ""; }
      catch { told.textContent = t("Vérification interrompue. Vous pouvez réessayer."); }
      finally { check.removeAttribute("aria-disabled"); }
    });
    group().append(told);
  }
  card("Mesures de lecture", "La lecture en cours, ou la dernière.");
  const measures = el("div", null, "state-lines player-measures");
  group().append(measures);
  const decimal = (value, digits = 1) => value.toLocaleString(interfaceLocale, { maximumFractionDigits: digits });
  let shown = "";
  function tell() {
    const report = ctx.desk.report(), key = JSON.stringify(report);
    if (key === shown) return;
    shown = key;
    state.replaceChildren(line("playbox", t("Moteur : %@", engines[report?.engine] || t("Automatique"))),
      line(null, t("Reconnexions : %lld").replace("%lld", report?.reconnections || 0)),
      line(null, report ? t(states[report.state] || "Indisponible") : t("Aucun flux en cours")),
      line("checked", t("Mode normal")));
    if (!report) { measures.replaceChildren(line(null, t("Lisez une chaîne ou un film : ses mesures s’affichent ici."))); return; }
    measures.replaceChildren(...[
      ["Première image", report.firstFrameMs != null && decimal(report.firstFrameMs / 1000) + " s"],
      ["Résolution", report.width && report.width + " × " + report.height],
      ["Débit observé", report.bitrateKbps && decimal(report.bitrateKbps / 1000) + " Mbit/s"],
      ["Tampon disponible", report.bufferSeconds != null && decimal(report.bufferSeconds) + " s"],
      ["Interruptions", report.interruptions != null && String(report.interruptions)],
      ["Images perdues", report.droppedFrames != null && decimal(report.droppedFrames, 0)],
    ].filter(([, value]) => value).map(([name, value]) => line(null, t(name) + " · " + value)));
  }
  tell();
  const timer = setInterval(() => { if (measures.isConnected) tell(); else clearInterval(timer); }, 2000);
  card("Licences", "Les composants libres que contient l’application, et l’adresse de leur code.");
  for (const [name, detail, address] of [
    ["TVmaze", "Données de l’API · CC BY-SA 4.0", "www.tvmaze.com/api#licensing"],
    ["Internet Archive", "Bandes-annonces de sa collection de films", "archive.org/details/movie_trailers"],
    ["iTunes Store", "Extraits de films de sa boutique en ligne", "itunes.apple.com"],
    ["Wikidata", "Titre original et langue des films, CC0", "wikidata.org"],
    ["hls.js", "Apache 2.0", "github.com/video-dev/hls.js"],
    ["Electron", "MIT", "github.com/electron/electron"],
    ["Inter", "SIL Open Font License 1.1", "github.com/rsms/inter"],
  ]) {
    const row = el("div", null, "licence-row"), head = el("p");
    head.append(el("strong", name), " ", el("span", t(detail)));
    row.append(head, el("small", address));
    group().append(row);
  }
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
