import { readSections, saveSections } from "./dock-sections.mjs";
import { openStudio } from "./appearance.mjs";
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
} from "./desktop.mjs";
const pages = [
  ["Sources", "server"],
  ["Apparence", "eye"],
  ["Graphismes", "grid"],
  ["Dock", "layout"],
  ["Clavier", "keyboard"],
  ["Vidéo", "movie"],
  ["Réseau", "globe"],
  ["Audio et sous-titres", "audio"],
  ["Bibliothèque", "folder"],
  ["Diagnostic", "list"],
];
export function settings(ctx, section, change) {
  const layout = el("section", null, "workbench settings");
  const nav = el("aside", null, "sidebar glass");
  const cap = el("h2", "Réglages", "eyebrow");
  const heading = el("div", null, "side-title");
  const settingsIcon = icon("gear");
  settingsIcon.classList.add("settings-symbol");
  heading.append(screenNavigation(ctx.goBack), settingsIcon, cap);
  nav.append(heading);
  for (const [name, sym] of pages) {
    const item = button(name, () => change(name), sym, name === section ? "selected" : "");
    if (name === section) {
      item.setAttribute("aria-current", "page");
      const check = icon("check");
      check.classList.add("settings-check");
      item.append(check);
    }
    nav.append(item);
  }
  nav.append(downloadsLink(), el("small", "FLUX 0.9.27", "version"));
  const panel = el("section", null, "settings-panel glass");
  panel.append(el("h1", section));
  const { source, prefs, save } = ctx;
  let group = panel;
  const subtitles = {Sources:"Vos abonnements et vos playlists.", Apparence:"Studio, image du titre, thème, couleurs des écrans et fiches.", Graphismes:"Qualité et réglages graphiques de l’appareil.", Dock:"Emplacement, loupe, icônes, raccourcis et dossiers.", Clavier:"Navigation et touche Retour.", Vidéo:"Moteur de lecture et déplacements dans la vidéo.", Réseau:"Compromis entre zapping et stabilité.", "Audio et sous-titres":"Pistes du média en cours et volume.", Bibliothèque:"Historique de lecture et confidentialité.", Diagnostic:"État du lecteur, sans adresse ni mot de passe."};
  const intro = el("header", null, "settings-heading");
  intro.append(panel.firstChild, el("p", subtitles[section]));
  panel.append(intro);
  function card(title, description) {
    group = el("section", null, "prefs-card");
    group.append(el("h2", title), el("p", description), el("hr"));
    panel.append(group);
  }
  function toggle(label, key) {
    const row = el("label", label, "setting-row prefs-toggle");
    const input = el("input", null, "prefs-switch");
    input.type = "checkbox";
    input.setAttribute("role", "switch");
    input.checked = prefs[key] === "on";
    input.onchange = () => save(key, input.checked ? "on" : "off");
    row.append(input);
    group.append(row);
    return input;
  }
  function choice(label, key, options) {
    const row = el("fieldset", null, "prefs-choice");
    row.append(el("legend", label));
    for (const [value, title] of options) {
      const keyButton = button(title, () => {
        save(key, value);
        for (const key of row.querySelectorAll("button"))
          key.setAttribute("aria-pressed", String(key === keyButton));
      });
      keyButton.setAttribute("aria-label", label + " · " + title);
      keyButton.setAttribute("aria-pressed", String(String(prefs[key]) === value));
      row.append(keyButton);
    }
    group.append(row);
  }
  function numericChoice(label, key, values, unit) {
    choice(label, key, values.map(value => [String(value), value + " " + unit]));
  }
  function info(s) {
    group.append(el("p", s, "secondary-text"));
  }
  if (section === "Sources") {
    if (source) {
      const row = el("div", null, "source-row active-source");
      row.append(icon("file"));
      const name = el("div");
      name.append(
        el("strong", source.label),
        " ",
        badge("ACTIVE", "cyan"),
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
      row.append(
        name,
        button("Actualiser", ctx.refresh, "refresh"),
        namedButton("Déconnecter la source", ctx.disconnect, "trash"),
      );
      panel.append(row);
    }
    const add = button("", ctx.open, "plus", "source-row add-source");
    const text = el("span");
    text.append(
      el("strong", "Ajouter une source"),
      el("small", "Xtream Codes, lien M3U ou fichier M3U"),
    );
    add.append(text, icon("next"));
    panel.append(add);
    panel.append(
      el("small", "Les identifiants restent dans cet onglet.", "note"),
    );
    if (!source)
      panel.append(
        button(
          "Catalogue local de démonstration",
          ctx.demo,
          "play",
          "demo-link",
        ),
      );
  } else if (section === "Apparence") {
    panel.append(
      el("h2", "Studio d’apparence"),
      button(
        "Fonds",
        () => openStudio(prefs, save, "art"),
        "eye",
        "source-row",
      ),
      button(
        "Thème",
        () => openStudio(prefs, save, "theme"),
        "grid",
        "source-row",
      ),
    );
  } else if (section === "Graphismes") {
    card("Réglages détaillés", "Ajustez les effets du bureau.");
    toggle("Liquid Glass", "glass");
    toggle("Mouvements de la sélection", "motion");
    card("Aperçu des chaînes TV", "La chaîne sélectionnée s’anime dans son écran après un délai.");
    toggle("Aperçu TV automatique", "preview");
    numericChoice("Délai avant l’aperçu TV", "previewDelay", [1,3,5,10], "s");
  } else if (section === "Dock") {
    card("Emplacement", "Sous la colonne de navigation, le dock est compact. En bas ou en haut, il garde une bande pour lui. À gauche et à droite, il devient une colonne. Sur l’accueil, il se tient en bas, en grand.");
    const visibility = toggle("Afficher le dock sur les écrans", "dock");
    const caption = el("p", "L’accueil garde son dock pour aller partout. Quand le dock est masqué, Retour et Accueil sont en haut de la colonne.");
    const positions = el("fieldset", null, "dock-positions");
    positions.setAttribute("aria-label", "Emplacement du dock");
    function syncPositions() {
      positions.disabled = !visibility.checked;
      for (const tile of positions.children)
        tile.setAttribute("aria-pressed", String(tile.dataset.position === prefs.dockPosition));
    }
    for (const [key, title] of [["bottom","En bas"], ["corner","Sous la colonne"], ["top","En haut"], ["leading","À gauche"], ["trailing","À droite"]]) {
      const tile = button("", () => { save("dockPosition", key); syncPositions(); });
      tile.dataset.position = key;
      tile.setAttribute("aria-label", "Dock " + title.toLowerCase());
      tile.append(el("span", null, "position-screen"), el("span", title));
      positions.append(tile);
    }
    visibility.addEventListener("change", syncPositions);
    syncPositions();
    group.append(caption, positions);
    card("Loupe et sélection", "L’icône sous la télécommande, le clavier ou le pointeur grandit, et ses voisines un peu moins.");
    choice("Agrandissement", "magnify", [
      ["off", "Aucune"], ["light", "Légère"], ["normal", "Normale"],
      ["strong", "Forte"], ["maximum", "Maximale"],
    ]);
    choice("Icône sélectionnée", "focusLook", [
      ["ring", "Contour"], ["halo", "Halo"], ["lift", "Soulevé"],
    ]);
    card("Icônes", "Glissez une icône dans le dock pour la déplacer, ou utilisez les flèches.");
    const orderList = el("div");
    function showOrder() {
      orderList.replaceChildren();
      const order = dockOrder(prefs.dockOrder);
      for (const [index, id] of order.entries()) {
        const row = el("div", null, "setting-row");
        const label = el("span", null, "order-label");
        label.dataset.room = id;
        label.append(icon(rooms[id].icon), rooms[id].label);
        row.append(label);
        const actions = el("div", null, "inline");
        for (const [step, label, symbol] of [[-1, "Avancer", "up"], [1, "Reculer", "down"]]) {
          const arrow = namedButton(label + " " + rooms[id].label, () => {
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
    group.append(orderList, button("Dock par défaut", () => {
      for (const [key, value] of Object.entries({dock:"off", dockPosition:"bottom", dockOrder:[], magnify:"normal", focusLook:"halo"}))
        save(key, value);
      change("Dock");
    }));
    card("Raccourcis et dossiers", "Ajoutez une chaîne, un film ou une série depuis « Favoris, listes et dock ». Un dossier regroupe plusieurs titres sous une seule icône.");
    toggle("Afficher la vidéo en cours et les récents", "dockRecents");
    for (const section of readSections().filter(entry => entry.folder)) {
      const row = el("div", null, "setting-row");
      row.append(icon("folder"), el("span", section.name), el("small", textCount(section.keys.length, "titre", "titres")));
      group.append(row);
    }
    const form = el("form", null, "inline folder-form");
    const field = el("input");
    field.placeholder = "Nom du dossier";
    field.setAttribute("aria-label", field.placeholder);
    field.required = true;
    field.maxLength = 40;
    field.oninput = () => field.setCustomValidity("");
    const create = el("button", "Créer le dossier");
    form.append(field, create);
    form.onsubmit = event => {
      event.preventDefault();
      const sections = readSections(), name = field.value.trim();
      if (!name || name.includes("/") || sections.some(s => s.name.localeCompare(name, "fr", {sensitivity:"base"}) === 0)) {
        field.setCustomValidity("Choisissez un autre nom.");
        field.reportValidity();
        return;
      }
      sections.push({ id: crypto.randomUUID?.() ?? Array.from(crypto.getRandomValues(new Uint8Array(16)), b => b.toString(16).padStart(2,"0")).join(""), name, folder:true, keys:[] });
      saveSections(sections);
      change("Dock");
    };
    group.append(form);
  } else if (section === "Clavier") {
    info(
      "Les flèches déplacent la sélection. Entrée ouvre le titre. Échap revient en arrière et Tab parcourt les commandes.",
    );
    choice("Retour dans un écran", "back", [
      ["screen", "Quitter l’écran"],
      ["bar", "Revenir au dock"],
    ]);
  } else if (section === "Vidéo") {
    card("Lecture et décodage", "Choisissez les déplacements et la reprise dans la vidéo.");
    numericChoice("Saut avant / arrière", "skipSeconds", [5,10,15,30,60,120], "s");
    toggle("Reprendre automatiquement films et épisodes", "resume");
    choice("Lecture automatique", "autoplay", [
      ["on", "Activée"],
      ["off", "Attendre Lecture"],
    ]);
  } else if (section === "Réseau") {
    card("Profils réseau", "Durée accordée à chaque tentative de lecture.");
    numericChoice("Délai d’ouverture", "timeout", [5,10,12,15,20,30,40,60,90], "s");
    info(
      "Les connexions IPTV vont directement du navigateur au fournisseur. Les adresses HTTP et HTTPS sont acceptées. Le fournisseur doit autoriser les requêtes depuis Flux.",
    );
    if (source)
      panel.append(button("Actualiser la source", ctx.refresh, "refresh"));
  } else if (section === "Audio et sous-titres") {
    choice("Son à l’ouverture", "muted", [
      ["off", "Activé"],
      ["on", "Muet"],
    ]);
    choice("Sous-titres disponibles", "subs", [
      ["off", "Masqués"],
      ["on", "Affichés"],
    ]);
  } else if (section === "Bibliothèque") {
    info(source ? source.label : "Aucune source active.");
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
      button("Ouvrir les favoris", () => (location.hash = "favoris"), "star"),
    );
  } else {
    info("FLUX IPTV Web · interface macOS 0.9.27");
    info("Connexion sécurisée · " + (isSecureContext ? "oui" : "non"));
    info(
      "Lecture HLS · " +
        (document
          .createElement("video")
          .canPlayType("application/vnd.apple.mpegurl")
          ? "native"
          : "hls.js si disponible"),
    );
  }
  layout.append(nav, panel);
  return layout;
}
