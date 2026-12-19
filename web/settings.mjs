import {networkProfiles} from "./stream-policy.mjs";
import {displayPanel} from "./windows-catalog.mjs";
import {deskAccount, deskBackChoice, deskPages, deskRemote, deskThemes, deskTimer, deskTracks, deskReport, deskHistory, languageChips, waitingAccounts} from "./windows-settings.mjs";
import {remoteLooks} from "./windows-remote.mjs";
import {reserveCard} from "./windows-reserve.mjs";
import { t as uiText, interfaceLanguages, interfaceLocale } from "./interface-language.mjs";
import { readSections, saveSections, focusFolderWhenReady } from "./dock-sections.mjs";
import { automaticShelves, dockShelves } from "./windows-dock-settings.mjs";
import { openStudio, showAppearance, spaces } from "./appearance.mjs";
import { displayDefaults } from "./windows-display.mjs";
import { lookDefaults } from "./windows-colours.mjs";
// « Apparence par défaut » leaves what belongs to « Graphismes ».
const { panelGlint: _mark, backdrops: _pictures, ...looksOfScreens } = lookDefaults;
import { checkPlatformUpdate, installedRelease } from "./platform-update.mjs";
import { remoteSettings } from "./remote-settings.mjs";
import {
  $,
  rooms, dockOrder, screenNavigation,
  el,
  downloadsLink,
  button,
  namedButton,
  icon,
  badge,
  asset,
  textCount,
  notice,
  storeGet,
  storePut,
  captionedKey,
  renameKey,
} from "./desktop.mjs";
import { maskedKey, tmdbKey } from "./tmdb.mjs";
const sheetSources = "Les bandes-annonces sont cherchées dans la langue de l’application, sinon dans la version originale : d’abord celle du fournisseur, puis Wikidata, TMDB avec votre clé, KinoCheck, le magasin iTunes et Internet Archive. Le nom et l’année du titre leur sont envoyés, l’identifiant d’une vidéo à YouTube, le nom d’un acteur à TVmaze pour son portrait et le numéro public du film à KinoCheck. Le film lui-même n’est jamais lu à leur place. Ce que le fournisseur ne donne pas est complété à l’ouverture d’une fiche, jamais pour les tuiles d’une grille : le résumé de Wikipédia dans la langue de l’interface seulement — par Wikidata, et rien si l’article n’existe pas dans cette langue —, les images d’épisodes de TVmaze dans toutes les langues avec leur résumé en anglais seulement, et avec votre clé TMDB l’affiche, l’image large et le résumé. Le titre et l’année, puis le numéro IMDb pour TVmaze : rien d’autre ne sort de l’appareil.";
/** The frame of each colour, as in SelectionColor.swift and style.css. */
const selectionColors = {red: "#ff3338", orange: "#ff8f1f", yellow: "#ffd633", green: "#40e06b", blue: "#5ca8ff", violet: "#b885ff", pink: "#ff75b8", white: "#fff"};
export const pages = [
  ["Sources", "server"],
  ["Apparence", "eye"],
  ["Graphismes", "grid"],
  ["Dock", "layout"],
  ["Télécommande", "keyboard"],
  ["Vidéo", "movie"],
  ["Réseau", "globe"],
  ["Audio et sous-titres", "audio"],
  ["Bibliothèque", "folder"],
  ["Profils", "folder"],
  ["Diagnostic", "list"],
];
export function settings(ctx, section, change) {
  const desk = globalThis.dockWindows && deskPages;
  const layout = el("section", null, "workbench settings");
  const nav = el("aside", null, "sidebar glass");
  const cap = el("h2", uiText("Réglages"), "eyebrow");
  const heading = el("div", null, "side-title");
  const settingsIcon = icon("gear");
  settingsIcon.classList.add("settings-symbol");
  if (ctx.playback) {
    layout.classList.add("player-settings");
    heading.append(cap,namedButton(uiText("Fermer"),ctx.goBack,"close"));
  } else if (desk) heading.append(screenNavigation(ctx.goBack, ctx.backLabel), cap);
  else heading.append(screenNavigation(ctx.goBack, ctx.backLabel), settingsIcon, cap);
  nav.append(heading);
  for (const { name, sign, tint, first } of desk || []) {
    if (ctx.playback ? ["Sources", "Dock", "Télécommande", ...ctx.child ? ["Apparence", "Graphismes", "Bibliothèque"] : []].includes(name)
      : ctx.child) continue;
    const item = button(uiText(name), () => change(name), sign, name === section ? "selected" : "");
    item.style.setProperty("--page", tint);
    if (first && nav.children.length > 1) item.classList.add("new-group");
    if (name === section) { item.setAttribute("aria-current", "page"); item.append(icon("next")); }
    nav.append(item);
  }
  // The keyboard shows each page as it walks the column, as on the Mac.
  if (desk) nav.addEventListener("keydown", event => {
    const step = {ArrowUp: -1, ArrowDown: 1}[event.key], rows = [...nav.querySelectorAll(":scope > button")];
    const next = rows[rows.indexOf(event.target) + step];
    if (!step || !rows.includes(event.target) || !next) return;
    event.preventDefault();
    event.stopPropagation();
    next.click();
    document.querySelector(".settings .sidebar .selected")?.focus({preventScroll: true});
  });
  for (const [name, sym] of pages) {
    if (desk && !(ctx.child && !ctx.playback)) break;
    if (ctx.child && name !== "Profils") continue;
    if (ctx.playback && !["Vidéo","Réseau","Audio et sous-titres","Diagnostic"].includes(name)) continue;
    const item = button(uiText(name), () => change(name), sym, name === section ? "selected" : "");
    if (name === section) {
      item.setAttribute("aria-current", "page");
      const check = icon("check");
      check.classList.add("settings-check");
      item.append(check);
    }
    nav.append(item);
  }
  const version = el("small", "Dock IPTV", "version");
  if (desk) nav.append(version);
  else if (!ctx.playback) nav.append(downloadsLink(), version);
  const frame = el("section", null, "settings-panel glass");
  let panel = frame;
  panel.append(el("h1", uiText(section)));
  const { source, prefs, save } = ctx;
  let group = panel;
  const subtitles = {Sources:"Vos abonnements et vos playlists.", Apparence:"Studio, image du titre, thème, couleurs des écrans et fiches.", Graphismes:"Qualité et réglages graphiques de l’appareil.", Dock:"Emplacement, loupe, icônes, raccourcis et dossiers.", Télécommande:"Profils, détection et affectation des touches.", Clavier:"Navigation et touche Retour.", Vidéo:"Moteur de lecture et déplacements dans la vidéo.", Réseau:"Compromis entre zapping et stabilité.", "Audio et sous-titres":"Pistes du média en cours et volume.", Bibliothèque:"Historique de lecture et confidentialité.", Diagnostic:"État du lecteur, sans adresse ni mot de passe."};
  const intro = el("header", null, "settings-heading");
  const title=panel.firstChild;
  const page = desk?.find(({name})=>name===section);
  if (desk) intro.append(icon(page?.sign || "person"));
  intro.append(title, el("p", uiText(page?.subtitle || subtitles[section] || "Bibliothèque personnelle")));
  panel.append(intro);
  if (desk) {
    frame.style.setProperty("--page", page?.tint || "#add1f5");
    if (!ctx.playback && globalThis.dockLook) {
      const map = el("span", null, "settings-map");
      map.append(...globalThis.dockLook.zones(prefs.dock === "on" ? ["column", "content", "dock"] : ["column", "content"]));
      map.querySelector("[data-part=content]").classList.add("lit");
      intro.append(map);
    }
    panel = el("div", null, "settings-body");
    frame.append(panel);
  }
  function card(title, description) {
    group = el("section", null, "prefs-card");
    group.append(el("h2", uiText(title)), el("p", uiText(description)), el("hr"));
    panel.append(group);
  }
  function toggle(label, key) {
    const row = el("label", uiText(label), "setting-row prefs-toggle");
    const input = el("input", null, "prefs-switch");
    input.type = "checkbox";
    input.setAttribute("role", "switch");
    input.dataset.pref = key;
    input.checked = prefs[key] === "on";
    input.onchange = () => save(key, input.checked ? "on" : "off");
    row.append(input);
    group.append(row);
    return input;
  }
  function choice(label, key, options) {
    const row = el("fieldset", null, "prefs-choice");
    row.append(el("legend", uiText(label)));
    for (const [value, title] of options) {
      const keyButton = button(uiText(title), () => {
        save(key, value);
        for (const key of row.querySelectorAll("button"))
          key.setAttribute("aria-pressed", String(key === keyButton));
      });
      keyButton.setAttribute("aria-label", uiText(label) + " · " + uiText(title));
      keyButton.setAttribute("aria-pressed", String(String(prefs[key]) === String(value)));
      row.append(keyButton);
    }
    group.append(row);
    return row;
  }
  function numericChoice(label, key, values, unit) {
    return choice(label, key, values.map(value => [String(value), value + " " + unit]));
  }
  function info(s) {
    group.append(el("p", s, "secondary-text"));
  }
  /** A key of the Mac application, on a line of its own. */
  function deskKey(label, run, sign, cls = "") {
    const key = captionedKey(uiText(label), run, sign, "desk-key " + cls);
    group.append(key);
    return key;
  }
  if (desk && section === "Apparence") {
    card("Langue", "La langue des menus et des messages.");
    group.append(languageChips(prefs.interfaceLanguage || "system", code => save("interfaceLanguage", code)));
  } else if (section === "Apparence") {
    const label = el("label", uiText("Langue de l’interface"), "setting-row");
    const language = el("select");
    language.id = "interface-language";
    language.add(new Option(uiText("Langue de l’appareil"), "system"));
    for (const [code, nativeName] of interfaceLanguages) {
      const option = new Option(nativeName, code);
      option.lang = code;
      option.dir = "auto";
      language.add(option);
    }
    language.value = prefs.interfaceLanguage || "system";
    language.onchange = () => save("interfaceLanguage", language.value);
    label.append(language);
    panel.append(label);
  }
  if (section === "Profils") {
    panel.append(captionedKey(uiText("Gérer les profils"), ctx.profiles, "folder", "accent"));
  } else if (section === "Sources") {
    if (desk && source) {
      panel.append(deskAccount(source, ctx));
    } else if (source) {
      const row = el("div", null, "source-row active-source");
      row.append(icon("file"));
      const name = el("div");
      name.append(
        el("strong", source.label),
        " ",
        badge(uiText("ACTIVE"), "cyan"),
        el(
          "small",
          source.type +
            " · " +
            ["direct", "films", "series"]
              .map((k) =>
                textCount(
                  source.items.filter((i) => i.kind === rooms[k].kind).length,
                  rooms[k].one,
                  rooms[k].many,
                ),
              )
              .join(" · "),
        ),
      );
      // The subscription as its provider told it at sign-in: until when, and how many screens.
      const account = source.account || {};
      const terms = [
        account.expires ? uiText("Abonnement jusqu’au %@", new Date(account.expires).toLocaleDateString(interfaceLocale, { day: "numeric", month: "long", year: "numeric" })) : "",
        account.connections ? uiText("Écrans en même temps : %@", String(account.connections)) : "",
        account.trial ? uiText("Essai") : "",
      ].filter(Boolean);
      if (terms.length) name.append(el("small", terms.join(" · "), "source-terms"));
      const again = captionedKey(uiText("Actualiser"), ctx.refresh, "refresh");
      again.key.dataset.refresh = "";
      row.append(
        name,
        again,
        namedButton(uiText("Déconnecter la source"), ctx.disconnect, "trash"),
      );
      panel.append(row);
    }
    if (desk) panel.append(waitingAccounts(ctx));
    if (source) {
      // "mise à jour playlist on doit pouvoir choisir fréquence, 1j 3j manuel" (David, 2/12).
      // The guide has no setting any more (David, 7/12): it is always read. A source whose list
      // is not kept shows no card.
      if (ctx.listDate) {
        card("Mise à jour de la liste", "La liste reste sur l’appareil et s’ouvre sans attendre. Dock IPTV la relit chez le fournisseur à son ouverture, quand ce délai est passé, ou avec Actualiser.");
        choice("Fréquence", "listRefresh", [["launch", "À chaque démarrage"], ["1", "1 jour"], ["3", "3 jours"], ["manual", "Manuelle"]]);
        info(uiText("Dernière mise à jour : %@.", ctx.listDate));
        // « même chemin que Actualiser » (David, 7/12) : the list of the source on screen is
        // asked again at its provider, whatever is kept of it on the device.
        group.append(captionedKey(uiText("Mettre à jour maintenant"), ctx.refresh, "down", desk ? "action-key" : ""));
      }
      group = panel;
    } else if (desk) panel.append(el("p", uiText("Aucune source pour l’instant. Ajoutez votre abonnement ou votre playlist pour retrouver vos chaînes, films et séries."), "settings-empty"));
    const add = button("", ctx.open, "plus", "source-row add-source");
    const text = el("span");
    text.append(
      el("strong", uiText("Ajouter une source")),
      el("small", uiText("Xtream Codes, lien M3U ou fichier M3U")),
    );
    add.append(text, icon("next"));
    panel.append(add);
    const kept = el("small", uiText("Les identifiants restent sur cet appareil, dans le stockage choisi pour chaque source."), "note");
    if (desk) kept.prepend(icon("shield"));
    panel.append(kept);
    if (!source)
      panel.append(
        captionedKey(
          uiText("Catalogue local de démonstration"),
          ctx.demo,
          "play",
          "demo-link",
        ),
      );
  } else if (section === "Apparence") {
    if (!desk) panel.append(
      el("h2", uiText("Studio d’apparence")),
      button(
        uiText("Fonds"),
        () => openStudio(prefs, save, "art"),
        "eye",
        "source-row",
      ),
      button(
        uiText("Thème"),
        () => openStudio(prefs, save, "theme"),
        "grid",
        "source-row",
      ),
    );
    card("Couleur de la sélection", "Le cadre de la chaîne, de la jaquette ou du bouton sélectionnés, sur tous les écrans.");
    const colors = el("fieldset", null, "prefs-choice selection-colors");
    colors.setAttribute("aria-label", uiText("Couleur de la sélection"));
    for (const [value, title] of [["red", "Rouge"], ["orange", "Orange"], ["yellow", "Jaune"], ["green", "Vert"],
      ["blue", "Bleu"], ["violet", "Violet"], ["pink", "Rose"], ["white", "Blanc"]]) {
      const key = button("", () => {
        save("selectionColor", value);
        for (const other of colors.children) other.setAttribute("aria-pressed", String(other === key));
      });
      const swatch = el("span", null, "selection-swatch");
      swatch.style.setProperty("--selection", selectionColors[value]);
      const name = el("span", uiText(title));
      const check = icon("check");
      check.classList.add("check");
      name.append(" ", check);
      key.append(swatch, name);
      key.setAttribute("aria-label", uiText("Couleur de la sélection") + " · " + uiText(title));
      key.setAttribute("aria-pressed", String((prefs.selectionColor || "red") === value));
      colors.append(key);
    }
    group.append(colors);
    if (desk) deskThemes({card, group: () => group, deskKey, info, prefs, save, studio: shelf =>
      openStudio(prefs, save, shelf).addEventListener("close", () => {
        change(section);
        document.querySelector(shelf === "art" ? ".settings .backdrop-line button" : ".settings .theme-studio")?.focus();
      }, {once: true}), playing: Boolean(ctx.playback), change: () => change(section)});
    if (desk) card("Fiches et jaquettes", "La fiche des films et séries présente la description, la boîte du titre, la lecture et les favoris.");
    else card("Fiches", sheetSources);
    if (desk) toggle("Afficher les jaquettes", "sleeves").addEventListener("change", () => change(section));
    toggle("Chercher les bandes-annonces en ligne", "trailers");
    toggle("Compléter les fiches avec des sources extérieures", "ficheFacts");
    if (desk) info(uiText(sheetSources));
    // The free key of TMDB (« pour la clé tmdb, on doit pouvoir la saisir dans options au pire »,
    // David, 10/12): typed with the keyboard of the television or pasted, kept on the device, never
    // shown again but its last four digits.
    const keyRow = el("div", null, "setting-row tmdb-key");
    const keyLabel = el("span");
    const field = el("input");
    Object.assign(field, { type: "text", autocomplete: "off", spellcheck: false, maxLength: 64, placeholder: uiText("Clé de l’API TMDB (32 caractères)") });
    field.setAttribute("autocapitalize", "off");
    field.setAttribute("aria-label", uiText("Clé TMDB"));
    const keyNote = el("small", null, "secondary-text");
    const saveKey = (desk ? namedButton : button)(uiText("Enregistrer"), () => {
      const key = tmdbKey(field.value);
      if (!key) { keyNote.textContent = uiText("Une clé TMDB fait 32 caractères, chiffres et lettres de a à f."); field.focus(); return; }
      storePut("tmdb-key", key);
      field.value = "";
      showKey();
      keyNote.textContent = uiText("Clé enregistrée sur cet appareil.");
    }, "check");
    const forgetKey = (desk ? namedButton : button)(uiText("Retirer la clé"), () => { storePut("tmdb-key", ""); showKey(); keyNote.textContent = ""; field.focus(); }, "trash");
    function showKey() {
      const kept = tmdbKey(storeGet("tmdb-key", ""));
      keyLabel.textContent = uiText("Clé TMDB") + " · " + (kept ? maskedKey(kept) : uiText("aucune"));
      forgetKey.hidden = !kept;
    }
    showKey();
    keyRow.append(keyLabel, field, saveKey, forgetKey);
    group.append(keyRow, keyNote);
    info(uiText("Facultative et gratuite, sur themoviedb.org : elle ajoute les bandes-annonces de TMDB. Sans elle, les autres sources suffisent le plus souvent."));
    if (desk) {
      displayPanel(group, prefs, save, {only: ["catalogLook", "sleeveNames", "catalogDensity", "catalogSpacing"]});
      card("Télécommande à l’écran", "La télécommande dessinée sur le catalogue, et son allure.");
      if (!ctx.playback) {
        const shown = toggle("Afficher la télécommande virtuelle", "remotePad");
        shown.checked = ctx.desk.pad.shown();
        shown.onchange = () => ctx.desk.pad.show(shown.checked);
      }
      choice("Télécommande virtuelle", "remoteLook", remoteLooks);
      card("Apparence par défaut", "Réinitialiser l’apparence de tous les écrans.");
      deskKey("Apparence par défaut", () => {
        for (const space of Object.keys(spaces)) {
          save("theme_" + space, space === "all" ? "glass" : "follow");
          save("art_" + space, space === "all" ? "default" : "follow");
        }
        for (const [key, value] of Object.entries({...looksOfScreens, selectionColor: "red", trailers: "on", ficheFacts: "on", catalogLook: displayDefaults.catalogLook,
          catalogSpacing: displayDefaults.catalogSpacing, sleeveNames: displayDefaults.sleeveNames, catalogDensity: displayDefaults.catalogDensity})) save(key, value);
        showAppearance(prefs, "reglages");
        change(section);
      }, "restart");
    }
  } else if (section === "Graphismes") {
    // The presets of the Apple application, with its names and its texts (David, 10/12 : « on a
    // plusieurs modes de rapide à qualité donc rapide doit etre vraiment rapide »).
    card("Qualité graphique", "Comme dans un jeu : un préréglage règle d’un coup le verre, les mouvements, le repère du panneau actif, les fonds et l’aperçu des chaînes. Automatique suit l’appareil.");
    if (desk) {
      const device = el("p", null, "device-line");
      const { automatic } = ctx.quality();
      device.append(icon("live"), uiText("Appareil détecté : %@. Conseillé : %@.", uiText("PC Windows"),
        uiText({fluid: "Fluide", balanced: "Équilibré", quality: "Qualité"}[automatic])));
      group.append(device);
    }
    const names = {auto: "Automatique", fluid: "Fluide", balanced: "Équilibré", quality: "Qualité"};
    const symbols = {auto: "wand", fluid: desk ? "hare" : "bolt", balanced: desk ? "knob" : "dial", quality: "sparkle"};
    const texts = {
      fluid: ctx.television ? "Ni verre, ni mouvement, ni reflet : le plus léger. Un fond fixe par écran, sans aperçu automatique des chaînes."
        : "Ni verre, ni mouvement, ni reflet : le plus léger. Les fonds et l’aperçu des chaînes restent.",
      balanced: "Tout, sauf le reflet qui traverse un panneau quand la télécommande y entre.",
      quality: "Tout : verre, mouvements et inclinaison de la sélection, reflet du panneau, fonds et aperçus.",
    };
    const presets = el("div", null, "quality-presets");
    const custom = el("p", uiText("Personnalisé : les réglages plus bas ne suivent aucun préréglage."), "secondary-text");
    const switches = [];
    let marks;
    function sync() {
      const state = ctx.quality();
      for (const tile of presets.children)
        tile.setAttribute("aria-pressed", String(!state.custom && tile.dataset.qualityChoice === state.chosen));
      custom.hidden = !state.custom;
      for (const input of switches) input.checked = prefs[input.dataset.pref] === "on";
      for (const [n, value] of ["off", "edge", "glint"].entries()) marks?.querySelectorAll("button")[n].setAttribute("aria-pressed", String(prefs.panelGlint === value));
    }
    const automatic = ctx.quality().automatic;
    for (const id of ["auto", "fluid", "balanced", "quality"]) {
      const tile = button("", () => { save("quality", id); sync(); }, symbols[id], "quality-preset");
      tile.dataset.qualityChoice = id;
      tile.append(el("strong", uiText(names[id])),
        el("small", id === "auto" ? uiText("Suit l’appareil : %@ sur celui-ci.", uiText(names[automatic])) : uiText(texts[id])));
      if (id === automatic) tile.append(el("span", uiText("CONSEILLÉ"), "quality-badge"));
      if (desk) tile.append(icon("checkedfull"));
      tile.setAttribute("aria-label", uiText("Qualité graphique") + " · " + uiText(names[id]));
      presets.append(tile);
    }
    group.append(presets, custom);
    card("Réglages détaillés", "Chacun se change à part ; en changer un quitte Automatique.");
    const follow = (label, key) => {
      const input = toggle(label, key);
      input.addEventListener("change", sync);
      switches.push(input);
      return input;
    };
    follow("Liquid Glass", "glass");
    if (desk) info(uiText("Des panneaux de verre, avec le flou de ce qui est derrière. Coupé : des surfaces sombres, plus légères à afficher."));
    follow("Mouvements de la sélection", "motion");
    if (desk) {
      choice("Repère du panneau actif", "panelGlint", [["off", "Aucun"], ["edge", "Liseré"], ["glint", "Liseré et reflet"]]);
      marks = group.lastElementChild;
      marks.addEventListener("click", sync);
      info(uiText("Le panneau qui a le clavier s’éclaire d’un liseré discret ; avec le reflet, une lueur le traverse quand on y entre."));
      follow("Afficher les fonds", "backdrops");
      info(uiText("Les images dessinées derrière les écrans, choisies dans le studio. Elles disparaissent pendant la lecture plein écran."));
    }
    card("Aperçu des chaînes TV", "La chaîne sélectionnée s’anime dans son écran après un délai.");
    const preview = follow("Aperçu TV automatique", "preview");
    numericChoice("Délai avant l’aperçu TV", "previewDelay", [1,3,5,10], "s");
    if (desk) {
      const delay = group.lastElementChild;
      preview.addEventListener("change", () => { delay.disabled = !preview.checked; });
      delay.disabled = !preview.checked;
      info(uiText("Un seul aperçu à la fois, muet au départ. Le bouton Son active son audio ; Regarder ouvre la chaîne. Changer de chaîne, de catégorie ou d’espace arrête l’aperçu précédent."));
    }
    if (desk) deskKey("Graphismes par défaut", () => { save("quality", "auto"); save("previewDelay", "1"); change(section); }, "restart");
    sync();
  } else if (section === "Dock") {
    card(uiText("Emplacement"), uiText(desk ? "Au-dessus ou en dessous de la colonne de navigation, le dock affiche ses raccourcis et laisse toute la hauteur au catalogue. Vous pouvez aussi le placer sur un bord de l’écran. Sur l’accueil, il reste en bas."
      : "Sous la colonne de navigation, le dock est compact. En bas ou en haut, il garde une bande pour lui. À gauche et à droite, il devient une colonne. Sur l’accueil, il se tient en bas, en grand."));
    const visibility = toggle(uiText("Afficher le dock sur les écrans"), "dock");
    const caption = el("p", desk ? "" : uiText("L’accueil garde son dock pour aller partout. Quand le dock est masqué, Retour et Accueil sont en haut de la colonne."));
    const positions = el("fieldset", null, "dock-positions");
    positions.setAttribute("aria-label", uiText("Emplacement du dock"));
    function syncPositions() {
      positions.disabled = !visibility.checked;
      if (desk) caption.textContent = uiText(visibility.checked
        ? "Masqué, il laisse toute la fenêtre aux écrans : Retour et Accueil passent en haut de leur colonne, et l’accueil garde son dock pour aller partout."
        : "Les écrans prennent toute la fenêtre ; Retour et Accueil sont en haut de leur colonne. L’accueil garde son dock pour aller partout.");
      for (const tile of positions.children)
        tile.setAttribute("aria-pressed", String(tile.dataset.position === prefs.dockPosition));
    }
    for (const [key, title] of [["bottom",uiText("En bas")], ["top",uiText("En haut")], ["leading",uiText("À gauche")], ["trailing",uiText("À droite")]]) {
      const tile = button("", () => { save("dockPosition", key); syncPositions(); });
      tile.dataset.position = key;
      tile.setAttribute("aria-label", uiText("Dock · %@", title));
      tile.append(el("span", null, "position-screen"), el("span", title));
      positions.append(tile);
    }
    visibility.addEventListener("change", syncPositions);
    syncPositions();
    if (desk) caption.className = "secondary-text";
    group.append(caption, positions);
    card(uiText("Loupe et sélection"), uiText("L’icône sous la télécommande, le clavier ou le pointeur grandit, et ses voisines un peu moins."));
    choice(uiText("Agrandissement"), "magnify", [
      ["off", uiText("Aucune")], ["light", uiText("Légère")], ["normal", uiText("Normale")],
      ["strong", uiText("Forte")], ["maximum", uiText("Maximale")],
    ]);
    choice(uiText("Icône sélectionnée"), "focusLook", [
      ["ring", uiText("Contour")], ["halo", uiText("Halo")], ["lift", uiText("Soulevé")],
    ]);
    if (desk) {
      const look = el("p", null, "secondary-text"), row = group.lastChild;
      const tell = () => { look.textContent = uiText({ring: "Un contour blanc, comme la sélection de l’Apple TV.", halo: "Un halo de la couleur de l’icône, sans contour.",
        lift: "L’icône se soulève au-dessus de son ombre, sans contour."}[prefs.focusLook] || ""); };
      row.addEventListener("click", tell);
      tell();
      group.append(look);
    }
    card(uiText("Icônes"), uiText("Glissez une icône dans le dock pour la déplacer, ou utilisez les flèches."));
    const orderList = el("div", null, desk ? "order-list" : null);
    function showOrder() {
      orderList.replaceChildren();
      const order = dockOrder(prefs.dockOrder);
      for (const [index, id] of order.entries()) {
        const row = el("div", null, "setting-row");
        const label = el("span", null, "order-label");
        label.dataset.room = id;
        label.append(icon(rooms[id].icon), uiText(rooms[id].label));
        row.append(label);
        const actions = el("div", null, "inline");
        for (const [step, label, symbol] of [[-1, uiText("Avancer"), "up"], [1, uiText("Reculer"), "down"]]) {
          const arrow = namedButton(label + " " + uiText(rooms[id].label), () => {
            [order[index], order[index + step]] = [order[index + step], order[index]];
            save("dockOrder", order);
            showOrder();
            orderList.querySelector(`[data-id="${id}"]:not(:disabled)`)?.focus();
          }, symbol);
          arrow.dataset.id = id;
          arrow.disabled = index + step < 0 || index + step >= order.length;
          actions.append(arrow);
        }
        row.append(actions);
        orderList.append(row);
      }
    }
    showOrder();
    group.append(orderList, captionedKey(uiText("Dock par défaut"), () => {
      for (const [key, value] of Object.entries({dock:globalThis.dockWindows ? "on" : "off", dockPosition:"bottom", dockOrder:[], magnify:"normal", focusLook:"halo"}))
        save(key, value);
      change("Dock");
    }, "restart", desk ? "desk-key" : ""));
    card(uiText("Raccourcis et dossiers"), uiText(desk ? "Une chaîne, un film ou une série se gardent dans le dock depuis « Favoris, listes et dock » : l’étoile d’un titre, ou un clic droit sur lui. Une section s’y tient à part, entre deux séparateurs. Un dossier y est une seule icône, qui s’ouvre en éventail ; il peut en contenir d’autres, et porter l’icône de votre choix. Une liste de favoris y devient aussi un dossier, depuis son écran."
      : "Ajoutez une chaîne, un film ou une série depuis « Favoris, listes et dock ». Un dossier regroupe plusieurs titres sous une seule icône."));
    toggle(uiText("Afficher la vidéo en cours"), "dockResume");
    choice(uiText("Derniers titres regardés"), "dockRecentCount", [["0", uiText("Aucun")], ...["3", "5", "8", "12"].map(n => [n, n])]);
    if (desk) {
      dockShelves(group, ctx.desk.shelves);
      card("Bibliothèques automatiques", "Les listes des derniers visionnages et des titres à reprendre figurent dans les catalogues et dans Favoris. Vous pouvez les ajouter au dock.");
      automaticShelves({choice, deskKey, prefs, save, change});
    } else dockFolders(group, change);
  } else if (section === "Télécommande" || section === "Clavier") {
    if (ctx.remoteControls) panel.append(desk ? deskRemote(ctx.remoteControls) : remoteSettings(ctx.remoteControls));
    if (desk) card("Touche Retour", "Ce que fait Retour dans un écran de films, de séries ou de chaînes.");
    else card("Navigation", "Navigation et touche Retour.");
    if (!desk) info(
      uiText("Les flèches déplacent la sélection. Entrée ouvre le titre. Échap revient en arrière et Tab parcourt les commandes."),
    );
    if (desk) deskBackChoice({choice, info, deskKey, prefs, save, change: () => change(section)});
    else choice("Retour dans un écran", "back", [
      ["screen", "Quitter l’écran"],
      ["bar", "Revenir au dock"],
    ]);
  } else if (section === "Vidéo") {
    if (ctx.playback) {
      card("Minuterie","La durée continue en pause. L’arrêt par épisodes suit la série en cours.");
      deskTimer(group, ctx.playback);
    }
    card("Lecture et décodage", "Choisissez les déplacements et la reprise dans la vidéo.");
    numericChoice("Saut avant / arrière", "skipSeconds", [5,10,15,30,60,120], "s");
    choice("Tampon du direct", "liveBufferMinutes", [
      [15, "15 min"], [0, "Illimité"],
    ]);
    info(uiText("La durée disponible dépend du flux et de l’espace disponible sur l’appareil."));
    toggle("Proposer de reprendre les films et les épisodes", "resume");
    toggle("Enchaîner les épisodes", "nextEpisode");
    choice("Lecture automatique", "autoplay", [
      ["on", "Activée"],
      ["off", "Attendre Lecture"],
    ]);
    if (ctx.playback) group.append(ctx.playback.row);
    if (desk) info(uiText("Le format et les codecs du fournisseur déterminent les possibilités de lecture."));
    // Where the application has players of its own under the page (Android): which one reads
    // the streams, as the Apple applications let their user choose between theirs.
    if (ctx.devicePlayers?.length) {
      const vlc = ctx.devicePlayers.includes("vlc");
      choice("Moteur de lecture", "devicePlayer", [
        ["on", vlc ? "Automatique" : "Lecteur de l’appareil"],
        ...(vlc ? [["vlc", "VLC"], ["device", "Lecteur de l’appareil"]] : []),
        ["off", "Lecteur de Dock IPTV"],
      ]);
      info(uiText(vlc ? "Automatique essaie VLC, puis le lecteur de l’appareil, puis celui de Dock IPTV. Choisissez-en un seul si un flux se lit mieux avec lui."
        : "Le lecteur de l’appareil lit aussi ce que le navigateur ne décode pas. Revenez au lecteur de Dock IPTV seulement si l’image n’apparaît pas."));
    }
  } else if (section === "Réseau") {
    card("Profils réseau", desk ? "Ajustez le compromis entre zapping et stabilité." : "Durée accordée à chaque tentative de lecture.");
    if (globalThis.dockWindows) {
      const presets=el("div",null,"inline network-profiles");
      for (const [id,label] of [["fast","Zapping rapide"],["balanced","Équilibré"],["stable","Connexion instable"]]) {
        const profile=networkProfiles[id];
        const control=button(uiText(label),()=>{
          for (const [key,value] of Object.entries(profile)) save(key,value);
          change(section);
          document.querySelector(".settings .network-profiles [aria-pressed=true]")?.focus();
        }, "sliders", "desk-key");
        control.setAttribute("aria-pressed",String(Object.entries(profile).every(([k,v])=>Number(prefs[k])===v)));
        presets.append(control);
      }
      group.append(presets);
      group.addEventListener("click",event=>{
        if(!event.target.closest(".prefs-choice")) return;
        Object.values(networkProfiles).forEach((profile,index)=>{
          const selected=Object.entries(profile).every(([key,value])=>Number(prefs[key])===value);
          presets.children[index].setAttribute("aria-pressed",String(selected));
        });
      });
      numericChoice("Cache réseau","cacheMS",[250,500,700,1000,1500,2500,5000,10000,15000],"ms");
    }
    numericChoice("Délai d’ouverture", "timeout", [5,10,12,15,20,30,40,60,90], "s");
    if (globalThis.dockWindows) {
      const again=[toggle("Reconnexion du direct","reconnectLive"),toggle("Reconnexion des films et épisodes","reconnectOnDemand")];
      // As on the Mac, these two wait for a reconnection that is on.
      const rest=[numericChoice("Détection d’interruption","stallTimeout",[5,10,12,15,20,30,60,90],"s"),
        choice("Tentatives","retries",[0,1,2,3,4,5].map(n=>[n,String(n)]))];
      const follow=()=>{for(const row of rest) row.disabled=!again.some(input=>input.checked);};
      for(const input of again) input.addEventListener("change",follow);
      follow();
      choice("Débit maximal (HLS)","bitrateMbps",[[0,"Automatique"],...[1,2,4,8,15,25,50,100].map(n=>[n,n+" Mbit/s"])]);
    }
    if (!desk) info(
      uiText("Les connexions IPTV vont directement du navigateur au fournisseur. Les adresses HTTP et HTTPS sont acceptées. Le fournisseur doit autoriser les requêtes depuis Dock IPTV."),
    );
    if (source && !ctx.playback && !desk)
      panel.append(captionedKey(uiText("Actualiser la source"), ctx.refresh, "refresh"));
  } else if (desk && section === "Audio et sous-titres") {
    deskTracks({card, group: () => group, ctx, change: () => change(section)});
    choice("Son à l’ouverture", "muted", [["off", "Activé"], ["on", "Muet"]]);
    choice("Sous-titres disponibles", "subs", [["off", "Masqués"], ["on", "Affichés"]]);
  } else if (section === "Audio et sous-titres") {
    if (ctx.playback) {
      const {video}=ctx.playback;
      const row=el("label",uiText("Volume"),"setting-row");
      const slider=el("input");
      slider.type="range";slider.min="0";slider.max="100";slider.value=String(Math.round(video.volume*100));
      slider.oninput=()=>{video.volume=slider.valueAsNumber/100;video.muted=false;};
      row.append(slider);
      panel.append(row);
    }
    panel.append(captionedKey(uiText("Préférences de pistes du profil"),ctx.audioPreferences,"audio"));
    choice("Son à l’ouverture", "muted", [
      ["off", "Activé"],
      ["on", "Muet"],
    ]);
    choice("Sous-titres disponibles", "subs", [
      ["off", "Masqués"],
      ["on", "Affichés"],
    ]);
    // The sound as it is, to an amplifier or a sound bar on HDMI that decodes Dolby and DTS: VLC
    // sends it when the output says it can (« dolby atmos etc tout exploiter à fond », David, 10/12).
    if ((ctx.devicePlayers || []).includes("vlc")) {
      toggle("Son numérique vers l’ampli (passthrough)", "passthrough");
      info(uiText("Pour un ampli ou une barre de son en HDMI qui décode le Dolby et le DTS. S’applique au prochain démarrage de Dock IPTV ; à couper si le son disparaît."));
    }
  } else if (desk && section === "Bibliothèque") {
    if (!ctx.child) panel.append(captionedKey(uiText("Ma bibliothèque"), ctx.profiles, "person", "action-key"));
    card("Défilement du catalogue", "Choisissez le sens de la grille continue. Le titre sélectionné reste visible.");
    choice("Défilement du catalogue", "catalogScrollAxis", [["vertical", "Vertical"], ["horizontal", "Horizontal"]]);
    card("Catégories de la colonne", "Celles du fournisseur, ou les films et les séries rassemblés par lettre, année, genre, note ou date d’ajout. Un titre sans cette information attend dans un groupe à part.");
    displayPanel(group, prefs, save, {only: ["catalogGrouping", "catalogGroupOrder"]});
    card("Ordre des titres", "La liste du fournisseur, les titres de A à Z, les plus récents d’abord quand le fournisseur les date, les dernières années ou les mieux notés d’abord.");
    displayPanel(group, prefs, save, {only: ["catalogOrder"]});
    if (ctx.desk.reserve) {
      card("Jaquettes et résumés gardés", "Ils s’affichent sans attendre, même quand le fournisseur ne répond pas, et suivent la liste à chaque mise à jour.");
      reserveCard(group, {reserve: ctx.desk.reserve, choice, prefs, save});
    }
    card("Historique et confidentialité", "Les listes et les positions restent sur votre appareil.");
    const told = el("p");
    group.append(told);
    toggle("Reprise automatique", "resume");
    deskHistory(group, told, ctx.desk);
  } else if (section === "Bibliothèque") {
    choice("Défilement du catalogue", "catalogScrollAxis", [["vertical", "Vertical"], ["horizontal", "Horizontal"]]);
    info(source ? source.label : uiText("Aucune source active."));
    for (const [k, r] of Object.entries(rooms).filter(([, r]) => r.kind))
      panel.append(
        el(
          "p",
          r.title +
            " · " +
            (source?.items.filter((i) => i.kind === r.kind).length || 0),
        ),
      );
    panel.append(
      captionedKey(uiText("Ouvrir les favoris"), () => (location.hash = "favoris"), "star"),
    );
  } else if (desk) {
    deskReport({card, group: () => group, info, ctx, deskKey, change, update: !ctx.playback && checkPlatformUpdate});
  } else if (!ctx.playback) {
    const status = el("p");
    status.setAttribute("role", "status");
    const check = captionedKey(uiText("Rechercher une mise à jour…"), async () => {
      if (check.key.getAttribute("aria-disabled") === "true") return;
      check.key.setAttribute("aria-disabled", "true");
      status.textContent = uiText("Vérification…");
      try { status.textContent = await checkPlatformUpdate({ manual: true }) || ""; }
      catch { status.textContent = uiText("Vérification interrompue. Vous pouvez réessayer."); }
      finally { check.key.removeAttribute("aria-disabled"); }
    }, "refresh");
    panel.append(check, status);
    // « android il m'a oublié la liste !!!!! » (David, 5/12) : la cause de la dernière reprise
    // ratée se voit ici, sans adresse ni mot de passe.
    info(ctx.restoreCause ? uiText("Dernière reprise ratée : %@.", ctx.restoreCause)
                          : uiText("La source gardée s’ouvre normalement."));
    info(uiText("Connexion sécurisée · %@", isSecureContext ? uiText("oui") : uiText("non")));
    info(
      uiText("Lecture HLS · %@", document
          .createElement("video")
          .canPlayType("application/vnd.apple.mpegurl")
          ? uiText("native")
          : uiText("hls.js si disponible")),
    );
    if (ctx.vlcGuarded) {
      card("État du lecteur", "Aucune adresse de flux ni aucun mot de passe ne sont affichés ici.");
      info(uiText("Session VLC précédente non terminée : lecteur de l’appareil uniquement"));
      group.append(captionedKey(uiText("Effacer le marqueur de récupération"), ctx.trustVlc, "refresh"));
    }
    if (ctx.devicePlayers?.includes("vlc") || ctx.vlcGuarded) {
      card("Licences", "Les composants libres que contient l’application, et l’adresse de leur code.");
      info("libVLC · " + uiText("LGPL 2.1 · lecture des flux") + " · code.videolan.org/videolan/libvlcjni");
      info(uiText("libVLC est un composant séparé que sa licence permet de remplacer. Il est construit pour Dock IPTV sans ses parties sous GPL : la recette est publiée avec le code de l’application, les notices de ses composants sont dans le paquet."));
    }
  }
  installedRelease().then(release => {
    version.textContent = "Dock IPTV " + release.version + (desk ? "" : " (" + release.build + ")");
  }).catch(() => {});
  layout.append(nav, frame);
  if(section==="Diagnostic" && !desk) panel.append(captionedKey(uiText("Diagnostic de lecture"),ctx.diagnostic,"list"));
  return layout;
}
/** The folders of the dock, for the televisions and Linux: their names, and a new one. */
function dockFolders(group, change) {
  for (const folder of readSections().filter(entry => entry.folder)) {
    const row = el("div", null, "setting-row dock-folder-row");
    const name = el("span", folder.name);
    const rename = namedButton(uiText("Renommer"), () => {
      const editor = el("form", null, "inline");
      const input = el("input");
      input.value = name.textContent;
      input.maxLength = 40;
      input.required = true;
      input.setAttribute("aria-label", uiText("Nom du dossier"));
      input.oninput = () => input.setCustomValidity("");
      const done = () => {
        editor.remove();
        rename.hidden = false;
        rename.focus();
      };
      editor.append(input, renameKey(el("button", null, "action-confirm sign-key"), uiText("Enregistrer"), "check"), namedButton(uiText("Annuler"), done, "close", "action-cancel"));
      editor.onsubmit = event => {
        event.preventDefault();
        const next = input.value.trim(), sections = readSections();
        const entry = sections.find(entry => entry.id === folder.id);
        if (!entry) { change("Dock"); return; }
        if (!next || next.includes("/") || sections.some(other => other.id !== folder.id && other.name.localeCompare(next, "fr", { sensitivity: "base" }) === 0)) {
          input.setCustomValidity(uiText("Choisissez un autre nom."));
          input.reportValidity();
          return;
        }
        entry.name = next;
        saveSections(sections);
        change("Dock");
        [...document.querySelectorAll("[data-rename-folder]")]
          .find(b => b.dataset.renameFolder === folder.id)?.focus();
      };
      editor.onkeydown = event => {
        if (event.key === "Escape") { event.preventDefault(); event.stopPropagation(); done(); }
      };
      rename.hidden = true;
      row.append(editor);
      input.focus();
      input.select();
    }, "pencil");
    rename.dataset.renameFolder = folder.id;
    rename.setAttribute("aria-label", uiText("Renommer %@", folder.name));
    row.append(icon("folder"), name, el("small", textCount(folder.keys.length, "titre", "titres")), rename);
    group.append(row);
    focusFolderWhenReady(folder.id, rename);
  }
  const form = el("form", null, "inline folder-form");
  const field = el("input");
  field.placeholder = uiText("Nom du dossier");
  field.setAttribute("aria-label", field.placeholder);
  field.required = true;
  field.maxLength = 40;
  field.oninput = () => field.setCustomValidity("");
  const create = renameKey(el("button", null, "sign-key"), uiText("Créer le dossier"), "plus");
  form.append(field, create);
  form.onsubmit = event => {
    event.preventDefault();
    const sections = readSections(), name = field.value.trim();
    if (!name || name.includes("/") || sections.some(s => s.name.localeCompare(name, "fr", {sensitivity:"base"}) === 0)) {
      field.setCustomValidity(uiText("Choisissez un autre nom."));
      field.reportValidity();
      return;
    }
    sections.push({ id: crypto.randomUUID?.() ?? Array.from(crypto.getRandomValues(new Uint8Array(16)), b => b.toString(16).padStart(2,"0")).join(""), name, folder:true, keys:[] });
    saveSections(sections);
    change("Dock");
  };
  group.append(form);
  group.addEventListener("keydown", event => {
    if (!event.target.matches("[data-rename-folder]") || !["ArrowUp", "ArrowDown"].includes(event.key)) return;
    const controls = [...group.querySelectorAll('input,[data-rename-folder]')];
    const next = controls[controls.indexOf(event.target) + (event.key === "ArrowUp" ? -1 : 1)];
    if (next) { event.preventDefault(); next.focus(); }
  });
}
