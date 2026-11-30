import { openStudio } from "./appearance.mjs";
import {
  $,
  rooms,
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
  nav.append(cap);
  for (const [name, sym] of pages)
    nav.append(
      button(name, () => change(name), sym, name === section ? "selected" : ""),
    );
  nav.append(downloadsLink(), el("small", "FLUX 0.9.25", "version"));
  const panel = el("section", null, "settings-panel glass");
  panel.append(el("h1", section));
  const { source, prefs, save } = ctx;
  function choice(label, key, options) {
    const row = el("label", label, "setting-row");
    const sel = el("select");
    sel.setAttribute("aria-label", label);
    for (const [v, n] of options) sel.add(new Option(n, v));
    sel.value = String(prefs[key]);
    sel.onchange = () => save(key, sel.value);
    row.append(sel);
    panel.append(row);
  }
  function info(s) {
    panel.append(el("p", s, "secondary-text"));
  }
  if (section === "Sources") {
    info("Vos abonnements et vos playlists.");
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
    choice("Effets de mouvement", "motion", [
      ["on", "Activés"],
      ["off", "Réduits"],
    ]);
    choice("Liquid Glass", "glass", [
      ["on", "Activé"],
      ["off", "Désactivé"],
    ]);
  } else if (section === "Dock") {
    choice("Icône sélectionnée", "focusLook", [
      ["ring", "Contour"],
      ["halo", "Halo"],
      ["lift", "Soulevé"],
    ]);
    choice("Afficher le dock dans les écrans", "dock", [
      ["on", "Toujours"],
      ["off", "Masqué"],
    ]);
    choice("Agrandissement", "magnify", [
      ["off", "Aucune"], ["light", "Légère"], ["normal", "Normale"],
      ["strong", "Forte"], ["maximum", "Maximale"],
    ]);
  } else if (section === "Clavier") {
    info(
      "Les flèches déplacent la sélection. Entrée ouvre le titre. Échap revient en arrière et Tab parcourt les commandes.",
    );
    choice("Retour dans un écran", "back", [
      ["screen", "Quitter l’écran"],
      ["bar", "Revenir au dock"],
    ]);
  } else if (section === "Vidéo") {
    choice("Aperçu automatique des chaînes", "preview", [
      ["on", "Après une seconde"],
      ["off", "Désactivé"],
    ]);
    choice("Lecture automatique", "autoplay", [
      ["on", "Activée"],
      ["off", "Attendre Lecture"],
    ]);
  } else if (section === "Réseau") {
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
    info("FLUX IPTV Web · interface macOS 0.9.25");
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
