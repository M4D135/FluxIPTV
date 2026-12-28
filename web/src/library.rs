//! Profile management, parental access, portable backups and user preferences.
use super::*;
use render::SECTIONS;
use vault::uid;
const LANGUAGES: [(&str, &str); 16] = [
    ("auto", "Automatique"),
    ("original", "Version originale"),
    ("fr", "Français"),
    ("en", "English"),
    ("de", "Deutsch"),
    ("es", "Español"),
    ("it", "Italiano"),
    ("pt", "Português"),
    ("nl", "Nederlands"),
    ("pl", "Polski"),
    ("tr", "Türkçe"),
    ("ar", "العربية"),
    ("ru", "Русский"),
    ("ja", "日本語"),
    ("zh", "中文"),
    ("ko", "한국어"),
];
fn panel(root: &Element, label: &str) -> HtmlElement {
    let panel = append(root, "section", "");
    panel.set_class_name("rust-panel");
    append(&panel, "h2", &tr(label));
    panel
}
fn caption(root: &Element, id: &str, glyph: &str, label: &str) -> HtmlElement {
    let key = styled(root, "span", "captioned-key", "");
    let button = sign(&key, id, glyph, label);
    attr(
        &styled(&key, "span", "key-caption", &tr(label)),
        "aria-hidden",
        "true",
    );
    button
}
fn info(root: &Element, text: &str) {
    styled(root, "p", "secondary-text", &tr(text));
}
fn optional(id: &str) -> Option<String> {
    let s = val(id).trim().to_owned();
    (!s.is_empty()).then_some(s)
}
fn file_button(parent: &Element, id: &str, label: &str, accept: &str) {
    let el = field(parent, id, label, "file", "");
    attr(&el, "accept", accept);
}
fn ask_name(title: &str, v: &str) -> Option<String> {
    let s = ask(title, v)?;
    if name(&s) {
        Some(s)
    } else {
        status("Saisissez un nom simple de 1 à 60 caractères.");
        None
    }
}
fn make_pin(root: &Element, id: &str, label: &str) {
    let el = field(root, id, label, "password", "");
    attr(&el, "inputmode", "numeric");
    attr(&el, "maxlength", "12");
}
pub fn download(raw: &str, filename: &str) -> Result<(), JsValue> {
    let data = js_sys::Array::of1(&raw.into());
    let options = web_sys::BlobPropertyBag::new();
    options.set_type("application/json");
    let blob = web_sys::Blob::new_with_str_sequence_and_options(&data, &options)?;
    let url = web_sys::Url::create_object_url_with_blob(&blob)?;
    let link: web_sys::HtmlAnchorElement = doc().create_element("a")?.dyn_into()?;
    link.set_href(&url);
    link.set_download(filename);
    doc().body().unwrap().append_child(&link)?;
    link.click();
    link.remove();
    let task = Closure::once_into_js(move || {
        let _ = web_sys::Url::revoke_object_url(&url);
    });
    window().set_timeout_with_callback_and_timeout_and_arguments_0(task.unchecked_ref(), 30000)?;
    Ok(())
}
impl App {
    pub fn settings(&self) {
        let root = element("preferences");
        let advanced = format!("more-{}", self.settings_tab);
        let expanded = doc()
            .get_element_by_id(&advanced)
            .is_some_and(|node| node.has_attribute("open"));
        root.set_text_content(None);
        let pref = self.pref();
        let user = self.me();
        let access = &user.preferences;
        let tabs = [
            ("Sources", "stack", "Vos abonnements et vos playlists."),
            (
                "Apparence",
                "wand",
                "Studio, image du titre, thème, couleurs des écrans et fiches.",
            ),
            (
                "Graphismes",
                "dial",
                "Qualité et réglages graphiques de l’appareil.",
            ),
            (
                "Dock",
                "layout",
                "Emplacement, loupe, icônes, raccourcis et dossiers.",
            ),
            (
                "Télécommande",
                "remote",
                "Profils, détection et affectation des touches.",
            ),
            (
                "Vidéo",
                "playbox",
                "Moteur de lecture et déplacements dans la vidéo.",
            ),
            ("Réseau", "globe", "Compromis entre zapping et stabilité."),
            (
                "Audio et sous-titres",
                "audio",
                "Pistes du média en cours et volume.",
            ),
            (
                "Bibliothèque",
                "folder",
                "Historique de lecture et confidentialité.",
            ),
            ("Profils", "folder", "Bibliothèque personnelle"),
            (
                "Diagnostic",
                "list",
                "État du lecteur, sans adresse ni mot de passe.",
            ),
        ];
        let nav = element("settings-side");
        nav.set_text_content(None);
        let title = styled(&nav, "div", "side-title", "");
        let buttons = styled(&title, "div", "screen-navigation", "");
        sign(&buttons, "settings-back", "back", "Retour");
        sign(&buttons, "settings-home", "home", "Accueil");
        styled(&title, "h2", "eyebrow", &tr("Réglages"));
        let pages = with_id(&nav, "nav", "settings-pages", "");
        attr(&pages, "aria-label", &tr("Réglages"));
        for (i, (name, sym, _)) in tabs.iter().enumerate() {
            if self.me().is_child && i != 9 {
                continue;
            }
            let b = button(&pages, &format!("page-{i}"), "");
            icon(&b, sym);
            let _ = b.append_child(&doc().create_text_node(&tr(name)));
            if i == self.settings_tab {
                b.set_class_name("selected");
                attr(&b, "aria-current", "page");
                let check = icon(&b, "next");
                toggle_class(&check, "settings-check", true)
            }
        }
        let link = styled(&nav, "a", "downloads-link", &tr("Télécharger Dock Player"));
        attr(&link, "href", "https://flux.estrasse.fr/applications.html");
        attr(&link, "target", "_blank");
        attr(&link, "rel", "noopener noreferrer");
        styled(
            &nav,
            "small",
            "version",
            &format!("Dock Player {}", release::label()),
        );
        // A newly selected row gains its chevron and grows. Keep the whole row
        // visible after replacing the navigation nodes, including on touch.
        if let Some(active) = doc().get_element_by_id(&format!("page-{}", self.settings_tab)) {
            let frame = pages.get_bounding_client_rect();
            let rect = active.get_bounding_client_rect();
            if rect.left() < frame.left() + 4. || rect.right() > frame.right() - 4. {
                let delta = (rect.left() + rect.right() - frame.left() - frame.right()) * 0.5;
                pages.set_scroll_left(pages.scroll_left() + delta.round() as i32);
            }
            if rect.top() < frame.top() + 4. || rect.bottom() > frame.bottom() - 4. {
                let delta = (rect.top() + rect.bottom() - frame.top() - frame.bottom()) * 0.5;
                pages.set_scroll_top(pages.scroll_top() + delta.round() as i32);
            }
        }
        let (name, symbol, subtitle) = tabs[self.settings_tab];
        let header = styled(&root, "header", "settings-heading", "");
        attr(&header, "data-page", &self.settings_tab.to_string());
        icon(&header, symbol);
        let title = append(&header, "h1", &tr(name));
        // Keep the original groups in their order. The extra decoder,
        // reconnection and library controls remain reachable from the heading.
        let options = if matches!(self.settings_tab, 5 | 6 | 8) {
            let disclosure = with_id(&header, "details", &advanced, "");
            disclosure.set_class_name("advanced-settings");
            if expanded {
                attr(&disclosure, "open", "");
            }
            let summary = append(&disclosure, "summary", "");
            let label = format!("{} · {}", tr(name), tr("Options avancées"));
            attr(&summary, "title", &label);
            attr(&summary, "aria-label", &label);
            let _ = summary.append_child(&title);
            disclosure
        } else {
            header.clone()
        };
        if !subtitle.is_empty() {
            append(&header, "p", &tr(subtitle));
        }
        match self.settings_tab {
            0 => {
                if let Some(head) = &self.head {
                    let source = styled(&root, "div", "source-row active-source", "");
                    icon(&source, "file");
                    let name = append(&source, "div", "");
                    append(&name, "strong", self.source_name());
                    let _ = name.append_child(&doc().create_text_node(" "));
                    styled(&name, "span", "badge cyan", &tr("ACTIVE"));
                    let mut line = vec![if self.remote_source() {
                        if self
                            .head
                            .as_ref()
                            .is_some_and(|h| matches!(h.source, Source::Xtream { .. }))
                        {
                            "Xtream Codes".to_owned()
                        } else {
                            "Lien vidéo ou M3U".to_owned()
                        }
                    } else {
                        "Vidéo ou M3U".to_owned()
                    }];
                    for (k, label) in [
                        (Kind::Live, "chaîne"),
                        (Kind::Movie, "film"),
                        (Kind::Series, "série"),
                    ] {
                        let count = self.list.items.iter().filter(|it| it.kind == k).count();
                        if count > 0 {
                            line.push(format!(
                                "{count} {}",
                                tr(&format!("{label}{}", if count == 1 { "" } else { "s" }))
                            ))
                        }
                    }
                    append(&name, "small", &line.join(" · "));
                    let key = styled(&source, "span", "captioned-key", "");
                    sign(&key, "manual-refresh", "refresh", "Actualiser");
                    styled(&key, "span", "key-caption", &tr("Actualiser"));
                    sign(&source, "disconnect", "trash", "Déconnecter");
                    if self.remote_source() && !self.demo() && self.admin() {
                        let group = cards::card(
                            &root,
                            "Mise à jour de la liste",
                            "Les listes mémorisées restent disponibles hors ligne.",
                        );
                        cards::choice(
                            &group,
                            "frequency",
                            "Fréquence",
                            &[
                                ("launch", "À chaque démarrage"),
                                ("1", "1 jour"),
                                ("3", "3 jours"),
                                ("manual", "Manuelle"),
                            ],
                            &pref.frequency,
                        );
                        let date = (head.saved_at / 1000.) as i64;
                        let stamp =
                            format!("{} · {}", local_time(date, true), local_time(date, false));
                        styled(
                            &group,
                            "small",
                            "secondary-text",
                            &tr("Dernière mise à jour : %@.").replace("%@", &stamp),
                        );
                        let update = button(&group, "list-now", "Mettre à jour maintenant");
                        icon(&update, "refresh");
                    }
                } else {
                    info(&root,"Aucune source pour l’instant. Ajoutez votre abonnement ou votre playlist pour retrouver vos chaînes, films et séries.");
                }
                let b = button(&root, "sources", "");
                b.set_class_name("source-row add-source");
                icon(&b, "plus");
                let t = append(&b, "span", "");
                append(&t, "strong", &tr("Ajouter une source"));
                append(&t, "small", &tr("Xtream Codes, lien M3U ou fichier M3U"));
                icon(&b, "next");
                styled(&root,"small","note",&tr("Les identifiants restent sur cet appareil, dans le stockage choisi pour chaque source."));
                if self.head.is_none() {
                    let line = styled(&root, "span", "captioned-key", "");
                    let demo = sign(&line, "demo", "play", "Catalogue local de démonstration");
                    toggle_class(&demo, "accent", true);
                    styled(
                        &line,
                        "span",
                        "key-caption",
                        &tr("Catalogue local de démonstration"),
                    );
                }
            }
            1 => {
                self.appearance_controls(&root, &pref);
                if self.admin() {
                    let ext=cards::card(&root,"Fiches","Les bandes-annonces sont cherchées dans la langue de l’application, sinon dans la version originale : d’abord celle du fournisseur, puis Wikidata, TMDB avec votre clé, KinoCheck, le magasin iTunes et Internet Archive. Le nom et l’année du titre leur sont envoyés, l’identifiant d’une vidéo à YouTube, le nom d’un acteur à TVmaze pour son portrait et le numéro public du film à KinoCheck. Le film lui-même n’est jamais lu à leur place. Ce que le fournisseur ne donne pas est complété à l’ouverture d’une fiche, jamais pour les tuiles d’une grille : le résumé de Wikipédia dans la langue de l’interface seulement — par Wikidata, et rien si l’article n’existe pas dans cette langue —, les images d’épisodes de TVmaze dans toutes les langues avec leur résumé en anglais seulement, et avec votre clé TMDB l’affiche, l’image large et le résumé. Le titre et l’année, puis le numéro IMDb pour TVmaze : rien d’autre ne sort de l’appareil.");
                    cards::switch(
                        &ext,
                        "opt-online-clips",
                        "trailers",
                        "Chercher les bandes-annonces en ligne",
                        pref.online_clips,
                    );
                    cards::switch(
                        &ext,
                        "opt-online-facts",
                        "ficheFacts",
                        "Compléter les fiches avec des sources extérieures",
                        pref.online_facts,
                    );
                    let row = styled(&ext, "div", "setting-row tmdb-key", "");
                    let key = tr("Clé TMDB");
                    let state = tr(if self.tmdb_session.is_empty() {
                        "aucune"
                    } else {
                        "active pour cette session"
                    });
                    append(&row, "span", &format!("{key} · {state}"));
                    let field = with_id(&row, "input", "tmdb-session", "");
                    for (key, value) in [
                        ("type", "password"),
                        ("autocomplete", "off"),
                        ("autocapitalize", "off"),
                        ("spellcheck", "false"),
                        ("maxlength", "64"),
                        ("aria-describedby", "tmdb-help tmdb-note"),
                    ] {
                        attr(&field, key, value)
                    }
                    attr(&field, "aria-label", &key);
                    attr(
                        &field,
                        "placeholder",
                        &tr("Clé de l’API TMDB (32 caractères)"),
                    );
                    for (id, label, image) in [
                        ("set-tmdb", "Enregistrer", "check"),
                        ("clear-tmdb", "Retirer la clé", "trash"),
                    ] {
                        let action = button(&row, id, "");
                        icon(&action, image);
                        append(&action, "span", &tr(label));
                        action.set_hidden(id == "clear-tmdb" && self.tmdb_session.is_empty());
                    }
                    let note = styled(&ext, "small", "secondary-text", "");
                    note.set_id("tmdb-note");
                    attr(&note, "role", "status");
                    styled(&ext,"p","secondary-text",&tr("Cette clé facultative ajoute les bandes-annonces de TMDB. Elle reste en mémoire pour cette session. Sans elle, les autres sources suffisent le plus souvent.")).set_id("tmdb-help");
                }
                let screen = panel(&root, "Affichage");
                dropdown(
                    &screen,
                    "opt-layout",
                    "Catalogue",
                    &[("grid", "Grille"), ("list", "Liste")],
                    &pref.layout,
                );
                dropdown(
                    &screen,
                    "opt-size",
                    "Taille du texte",
                    &[
                        ("1", "100 %"),
                        ("1.15", "115 %"),
                        ("1.3", "130 %"),
                        ("1.45", "145 %"),
                        ("1.6", "160 %"),
                    ],
                    &access.text_scale.to_string(),
                );
                checkbox(
                    &screen,
                    "opt-contrast",
                    "Contraste renforcé",
                    access.high_contrast,
                );
                checkbox(
                    &screen,
                    "opt-motion",
                    "Réduire les animations",
                    access.reduce_motion,
                );
                checkbox(
                    &screen,
                    "opt-spoilers",
                    "Masquer les résumés et les titres d’épisodes",
                    access.hide_spoilers,
                );
                checkbox(
                    &screen,
                    "opt-remote",
                    "Navigation à la télécommande",
                    pref.remote,
                );
                let home = panel(&root, "Accueil");
                let duration = field(
                    &home,
                    "opt-time",
                    "Temps disponible en minutes, 0 sans limite",
                    "number",
                    &access.available_minutes.to_string(),
                );
                attr(&duration, "min", "0");
                attr(&duration, "max", "1440");
                button(&home, "home-edit", "Choisir et ordonner les rubriques");
                checkbox(
                    &screen,
                    "opt-logos",
                    "Charger les affiches et logos distants",
                    pref.logos,
                );
            }
            2 => self.graphics_panel(&root, &pref),
            3 => self.dock_panel(&root, &pref),
            4 => {
                self.remote_panel(&root, &pref);
                let help = panel(&root, "Raccourcis");
                for s in [
                    "⌘ / Ctrl + F · Rechercher",
                    "Flèches · Naviguer entre les commandes",
                    "Entrée · Choisir ou lancer",
                    "Espace · Lecture ou pause",
                    "← / → · Reculer ou avancer selon le saut configuré",
                    "↑ / ↓ · Régler le volume",
                    "Page ↑ / ↓ · Chaîne ou épisode",
                    "F · Plein écran     M · Muet",
                    "J / L · Reculer ou avancer de 10 s",
                    "K · Lecture ou pause",
                    "0 à 9 · Atteindre 0 à 90 % du film",
                    "C · Rechercher une chaîne pendant le direct",
                    "Début / Fin · Origine de la réserve ou retour au direct",
                    "Suppr · Modifier le raccourci du Dock",
                    "Échap · Retour",
                ] {
                    append(&help, "p", &tr(s));
                }
            }
            5 => {
                let play = cards::card(
                    &root,
                    "Lecture et décodage",
                    "Choisissez les déplacements et la reprise dans la vidéo.",
                );
                cards::seconds(
                    &play,
                    "step",
                    "Saut avant / arrière",
                    &[5, 10, 15, 30, 60, 120],
                    pref.step,
                );
                cards::choice(
                    &play,
                    "retention",
                    "Tampon du direct",
                    &[("15", "15 min"), ("0", "Illimité")],
                    &pref.connection.live_minutes.to_string(),
                );
                info(
                    &play,
                    "La durée disponible dépend du flux et de l’espace disponible sur l’appareil.",
                );
                cards::switch(
                    &play,
                    "opt-resume",
                    "resume",
                    "Proposer de reprendre les films et les épisodes",
                    pref.resume,
                );
                cards::switch(
                    &play,
                    "opt-next",
                    "nextEpisode",
                    "Enchaîner les épisodes",
                    pref.auto_next,
                );
                cards::choice(
                    &play,
                    "start",
                    "Lecture automatique",
                    &[("on", "Activée"), ("off", "Attendre Lecture")],
                    if pref.wait_play { "off" } else { "on" },
                );
                let play = panel(&options, "Lecture et qualité");
                dropdown(
                    &play,
                    "opt-engine",
                    "Lecteur",
                    &[
                        ("auto", "Automatique"),
                        ("native", "HTML5 natif"),
                        ("hls", "HLS en priorité"),
                        ("ts", "MPEG-TS en priorité"),
                    ],
                    &pref.engine,
                );
                dropdown(
                    &play,
                    "opt-cache",
                    "Réserve HLS",
                    &[
                        ("6", "Rapide · 6 s"),
                        ("18", "Équilibrée · 18 s"),
                        ("40", "Stable · 40 s"),
                        ("90", "Grande · 90 s"),
                    ],
                    &pref.cache.to_string(),
                );
                dropdown(
                    &play,
                    "opt-quality",
                    "Résolution HLS maximale",
                    &[
                        ("auto", "Automatique"),
                        ("480", "480p"),
                        ("720", "720p"),
                        ("1080", "1080p"),
                        ("2160", "4K"),
                    ],
                    &pref.quality,
                );
                dropdown(&play, "opt-effect", "Filtre vidéo", &EFFECTS, &pref.effect);
                dropdown(
                    &play,
                    "opt-fit",
                    "Format de l’image",
                    &FIT,
                    &pref.resolution,
                );
                dropdown(
                    &play,
                    "opt-live-buffer",
                    "Tampon du direct",
                    &[
                        ("5", "5 min"),
                        ("15", "15 min"),
                        ("0", "Sans limite logicielle"),
                    ],
                    &pref.connection.live_minutes.to_string(),
                );
                append(&play,"small",&tr("Le format et les pistes disponibles dépendent du flux et du navigateur. Les filtres sont suspendus si trop d’images se perdent."));
            }
            7 => {
                caption(
                    &root,
                    "audio-preferences",
                    "audio",
                    "Préférences de pistes du profil",
                );
                cards::choice(
                    &root,
                    "muted",
                    "Son à l’ouverture",
                    &[("off", "Activé"), ("on", "Muet")],
                    if pref.muted { "on" } else { "off" },
                );
                cards::choice(
                    &root,
                    "captions",
                    "Sous-titres disponibles",
                    &[("off", "Masqués"), ("on", "Affichés")],
                    if pref.subtitles == "on" { "on" } else { "off" },
                );
            }
            6 => {
                let net = &pref.connection;
                let group = cards::card(
                    &root,
                    "Profils réseau",
                    "Durée accordée à chaque tentative de lecture.",
                );
                cards::seconds(
                    &group,
                    "timeout",
                    "Délai d’ouverture",
                    &[5, 10, 12, 15, 20, 30, 40, 60, 90],
                    net.timeout,
                );
                info(&group,"Les connexions IPTV vont directement du navigateur au fournisseur. Les adresses HTTP et HTTPS sont acceptées. Le fournisseur doit autoriser les requêtes depuis Dock Player.");
                if self.head.is_some() && self.admin() {
                    caption(&root, "manual-refresh", "refresh", "Actualiser la source");
                }
                let network = panel(&options, "Profils réseau");
                let line = row(&network);
                for (id, label) in [
                    ("fast", "Zapping rapide"),
                    ("standard", "Équilibré"),
                    ("stable", "Connexion instable"),
                ] {
                    button(&line, &format!("network-{id}"), label);
                }
                let times = [
                    ("5", "5 s"),
                    ("10", "10 s"),
                    ("12", "12 s"),
                    ("15", "15 s"),
                    ("20", "20 s"),
                    ("30", "30 s"),
                    ("40", "40 s"),
                    ("60", "60 s"),
                    ("90", "90 s"),
                ];
                dropdown(
                    &network,
                    "opt-timeout",
                    "Délai d’ouverture",
                    &times,
                    &net.timeout.to_string(),
                );
                dropdown(
                    &network,
                    "opt-stall",
                    "Détection d’interruption",
                    &times,
                    &net.stall.to_string(),
                );
                checkbox(
                    &network,
                    "opt-live-retry",
                    "Reconnexion du direct",
                    net.live,
                );
                checkbox(
                    &network,
                    "opt-vod-retry",
                    "Reconnexion des films et épisodes",
                    net.vod,
                );
                dropdown(
                    &network,
                    "opt-attempts",
                    "Tentatives à la demande",
                    &[
                        ("0", "0"),
                        ("1", "1"),
                        ("2", "2"),
                        ("3", "3"),
                        ("4", "4"),
                        ("5", "5"),
                        ("6", "6"),
                    ],
                    &net.attempts.to_string(),
                );
                dropdown(
                    &network,
                    "opt-bitrate",
                    "Débit maximal HLS",
                    &[
                        ("0", "Automatique"),
                        ("1", "1 Mbit/s"),
                        ("2", "2 Mbit/s"),
                        ("4", "4 Mbit/s"),
                        ("8", "8 Mbit/s"),
                        ("15", "15 Mbit/s"),
                        ("25", "25 Mbit/s"),
                        ("50", "50 Mbit/s"),
                        ("100", "100 Mbit/s"),
                    ],
                    &net.bitrate.to_string(),
                );
                let account = panel(&options, "Liste et sources");
                if let Some(h) = &self.head {
                    let stamp = (h.saved_at / 1000.) as i64;
                    append(
                        &account,
                        "p",
                        &format!(
                            "{} {} · {} {} {}",
                            self.ids.len(),
                            tr("titres"),
                            local_time(stamp, true),
                            tr("à"),
                            local_time(stamp, false)
                        ),
                    );
                }
                if self.admin() {
                    let line = row(&account);
                    button(&line, "sources", "Gérer les sources");
                    if self.head.is_some() {
                        button(&line, "guide", "Guide XMLTV");
                    }
                    dropdown(
                        &account,
                        "opt-frequency",
                        "Actualisation",
                        &[
                            ("manual", "Manuelle"),
                            ("launch", "À l’ouverture"),
                            ("1", "Tous les jours"),
                            ("3", "Tous les trois jours"),
                        ],
                        &pref.frequency,
                    );
                    checkbox(
                        &account,
                        "opt-open",
                        "Rouvrir la dernière source mémorisée",
                        pref.auto_open,
                    );
                }
                checkbox(
                    &account,
                    "opt-autoplay",
                    "Lire la dernière chaîne à l’ouverture",
                    pref.autoplay,
                );
                if self.admin() {
                    checkbox(
                        &account,
                        "opt-online-logos",
                        "Chercher les logos manquants sur tv-logos",
                        pref.online_logos,
                    );
                    append(&account,"small",&tr("Seuls les noms publics des chaînes affichées et leur pays sont transmis à GitHub."));
                }
                checkbox(
                    &account,
                    "opt-logos",
                    "Charger les affiches et logos distants",
                    pref.logos,
                );
            }
            8 => {
                cards::choice(
                    &root,
                    "axis",
                    "Défilement du catalogue",
                    &[("vertical", "Vertical"), ("horizontal", "Horizontal")],
                    if pref.horizontal {
                        "horizontal"
                    } else {
                        "vertical"
                    },
                );
                info(
                    &root,
                    if self.head.is_some() {
                        self.source_name()
                    } else {
                        "Aucune source active."
                    },
                );
                for (kind, title) in [
                    (Kind::Live, "Télévision"),
                    (Kind::Movie, "Films"),
                    (Kind::Series, "Séries"),
                ] {
                    let n = self.list.items.iter().filter(|it| it.kind == kind).count();
                    append(&root, "p", &format!("{} · {n}", tr(title)));
                }
                caption(&root, "library-stars", "star", "Ouvrir les favoris");
                let tools = panel(&options, "Historique de lecture");
                let count = user.portable_state.history.len();
                append(
                    &tools,
                    "p",
                    &format!("{count} {} {}", tr("lectures enregistrées pour"), user.name),
                );
                let line = row(&tools);
                for (id, name) in [
                    ("recent", "Historique"),
                    ("continue", "À reprendre"),
                    ("followed", "Séries suivies"),
                    ("favorites", "Favoris"),
                ] {
                    button(&line, &format!("library-{id}"), name);
                }
                button(&tools, "lists", "Mes listes");
                button(&tools, "clear-history", "Effacer l’historique").set_class_name("danger");
                if self.admin() {
                    let backup = panel(&options, "Sauvegarde personnelle");
                    button(&backup, "backup", "Exporter les profils");
                    file_button(
                        &backup,
                        "import",
                        "Importer une sauvegarde",
                        ".json,application/json",
                    );
                    button(&backup, "visibility", "Contenus masqués");
                }
            }
            9 => {
                let key = caption(&root, "profiles", "folder", "Gérer les profils");
                toggle_class(&key, "accent", true);
            }
            _ => {
                if self.admin() {
                    caption(
                        &root,
                        "versions-check",
                        "refresh",
                        "Rechercher une mise à jour…",
                    );
                    let state = with_id(&root, "p", "versions-status", "");
                    attr(&state, "role", "status");
                    attr(
                        &state,
                        "title",
                        &format!("{} · {}", tr("Version Web"), release::label()),
                    );
                    if let Some(reason) = self.restore_problem {
                        info(
                            &root,
                            &tr("Dernière reprise ratée : %@.")
                                .replace("%@", tr(reason).trim_end_matches('.')),
                        );
                    } else {
                        info(&root, "La source gardée s’ouvre normalement.");
                    }
                    let secure = js_sys::Reflect::get(window().as_ref(), &"isSecureContext".into())
                        .ok()
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    info(
                        &root,
                        &tr("Connexion sécurisée · %@")
                            .replace("%@", &tr(if secure { "oui" } else { "non" })),
                    );
                    let support = video().can_play_type("application/vnd.apple.mpegurl");
                    info(
                        &root,
                        &tr("Lecture HLS · %@").replace(
                            "%@",
                            &tr(if support.is_empty() {
                                "hls.js si disponible"
                            } else {
                                "native"
                            }),
                        ),
                    );
                }
                caption(&root, "diagnostic", "list", "Diagnostic de lecture");
            }
        }
    }
    fn audio_preferences(&self) {
        let play = dialog("Préférences de pistes du profil");
        let user = self.me();
        let pref = self.pref();
        let level = field(
            &play,
            "opt-volume",
            "Volume initial (%)",
            "range",
            &pref.volume.to_string(),
        );
        attr(&level, "min", "0");
        attr(&level, "max", "100");
        let langs = &user.portable_state.audio_preferences;
        dropdown(
            &play,
            "opt-audio",
            "Langue audio",
            &LANGUAGES,
            &langs.audio_language,
        );
        dropdown(
            &play,
            "opt-sub",
            "Sous-titres",
            &LANGUAGES,
            &langs.subtitle_language,
        );
        dropdown(
            &play,
            "opt-submode",
            "Affichage des sous-titres",
            &[
                ("auto", "Automatique"),
                ("always", "Toujours"),
                ("forced", "Forcés seulement"),
                ("off", "Jamais"),
            ],
            &langs.subtitle_mode,
        );
        append(&play,"small",&tr("Ces préférences sont appliquées aux pistes que le navigateur ou le décodeur expose."));
    }
    pub fn preference(&mut self, id: &str) {
        let s = val(id);
        let checked = checked(id);
        let admin = self.admin();
        let pref = self.family.options();
        match id {
            "opt-timeout" => pref.connection.timeout = s.parse().unwrap_or(20),
            "opt-stall" => pref.connection.stall = s.parse().unwrap_or(20),
            "opt-live-retry" => pref.connection.live = checked,
            "opt-vod-retry" => pref.connection.vod = checked,
            "opt-attempts" => pref.connection.attempts = s.parse().unwrap_or(6),
            "opt-bitrate" => pref.connection.bitrate = s.parse().unwrap_or(0),
            "opt-live-buffer" => pref.connection.live_minutes = s.parse().unwrap_or(15),
            "opt-muted" => pref.muted = checked,
            "opt-resume" => pref.resume = checked,
            "opt-wait" => pref.wait_play = checked,
            "opt-back" => pref.back_dock = s == "bar",
            "opt-preview" => pref.delay = if checked { pref.preview_delay() } else { 0 },
            "opt-movement" => {
                if checked && device::name(pref) == "fluid" {
                    pref.fluid = false;
                    pref.graphics = "balanced".into();
                }
                self.family.me_mut().preferences.reduce_motion = !checked;
            }
            "opt-online-logos" if admin => pref.online_logos = checked,
            "opt-online-facts" if admin => pref.online_facts = checked,
            "opt-online-clips" if admin => pref.online_clips = checked,
            "opt-volume" => pref.volume = s.parse::<u8>().unwrap_or(80).min(100),
            "opt-device" => pref.device = s,
            "opt-graphics" => {
                let fluid = device::apply(pref, &s);
                self.family.me_mut().preferences.reduce_motion = fluid;
            }
            "opt-glass" => {
                if checked && device::name(pref) == "fluid" {
                    pref.fluid = false;
                    pref.graphics = "balanced".into();
                }
                pref.glass = checked;
            }
            "opt-dock" => pref.dock_visible = checked,
            "opt-frequency" if admin => pref.frequency = s,
            "opt-open" if admin => pref.auto_open = checked,
            "opt-autoplay" => pref.autoplay = checked,
            "opt-logos" => pref.logos = checked,
            "opt-lang" => pref.lang = s,
            "opt-layout" => pref.layout = s,
            "opt-remote" => pref.remote = checked,
            "opt-step" => pref.step = s.parse().unwrap_or(15),
            "opt-engine" => pref.engine = s,
            "opt-cache" => pref.cache = s.parse().unwrap_or(18),
            "opt-quality" => pref.quality = s,
            "opt-effect" => pref.effect = s,
            "opt-fit" => pref.resolution = s,
            "opt-next" => pref.auto_next = checked,
            "opt-position" => pref.position = s,
            "opt-zoom" => pref.zoom = s,
            "opt-look" => pref.look = s,
            "opt-recent" => pref.show_recent = checked,
            "opt-recent-count" => pref.recent_count = s.parse::<usize>().unwrap_or(1).clamp(1, 16),
            "opt-size" => {
                self.family.me_mut().preferences.text_scale =
                    s.parse::<f32>().unwrap_or(1.).clamp(1., 1.6)
            }
            "opt-contrast" => self.family.me_mut().preferences.high_contrast = checked,
            "opt-motion" => {
                if !checked && device::name(pref) == "fluid" {
                    pref.fluid = false;
                    pref.graphics = "balanced".into();
                }
                self.family.me_mut().preferences.reduce_motion = checked;
            }
            "opt-spoilers" => self.family.me_mut().preferences.hide_spoilers = checked,
            "opt-time" => {
                self.family.me_mut().preferences.available_minutes =
                    s.parse::<u16>().unwrap_or_default().min(1440)
            }
            "opt-audio" => {
                self.family
                    .me_mut()
                    .portable_state
                    .audio_preferences
                    .audio_language = s
            }
            "opt-sub" => {
                self.family
                    .me_mut()
                    .portable_state
                    .audio_preferences
                    .subtitle_language = s
            }
            "opt-submode" => {
                self.family
                    .me_mut()
                    .portable_state
                    .audio_preferences
                    .subtitle_mode = s
            }
            _ => return,
        }
        if matches!(
            id,
            "opt-online-facts" | "opt-online-clips" | "opt-lang" | "opt-logos"
        ) {
            self.reset_public()
        }
        self.save();
        self.apply_style();
        if matches!(
            id,
            "opt-movement"
                | "opt-dock"
                | "opt-lang"
                | "opt-device"
                | "opt-glass"
                | "opt-motion"
                | "opt-graphics"
                | "opt-live-buffer"
                | "opt-timeout"
        ) {
            self.settings()
        }
        self.draw_detail()
    }
    pub fn profiles(&self) {
        let root = dialog("Profils");
        for (i, p) in self.family.profiles.iter().enumerate() {
            let line = row(&root);
            let b = button(
                &line,
                &format!("profile-{i}"),
                &format!("{}{}", p.name, if p.is_child { " · Enfant" } else { "" }),
            );
            b.set_class_name("grow");
            pressed(&b.id(), i == self.family.active);
            if self.admin() {
                button(&line, &format!("rename-profile-{i}"), "Renommer");
                if i != self.family.active {
                    button(&line, &format!("delete-profile-{i}"), "Supprimer")
                        .set_class_name("danger");
                }
            }
        }
        self.undo_button(&root);
        if self.admin() && self.family.profiles.len() < MAX_PROFILES {
            let line = row(&root);
            button(&line, "new-profile", "+ Adulte");
            button(&line, "new-child", "+ Enfant");
        }
        // Personal actions belong to the profile manager. Library settings
        // already contain these actions under the advanced disclosure.
        if doc().get_element_by_id("lists").is_none() {
            let line = row(&root);
            button(&line, "lists", "Mes listes");
            if self.admin() {
                let line = row(&root);
                button(
                    &line,
                    "pin",
                    if self.pin.is_some() {
                        "Modifier le code parental"
                    } else {
                        "Créer un code parental"
                    },
                );
                button(&line, "visibility", "Contenus masqués");
                let line = row(&root);
                button(&line, "backup", "Exporter les profils");
                file_button(
                    &root,
                    "import",
                    "Importer une sauvegarde",
                    ".json,application/json",
                );
                append(&root,"small",&tr("Sauvegarde personnelle v1. Aucune source, clé ou donnée de verrouillage n’est exportée."));
            }
            let line = row(&root);
            button(&line, "clear-history", "Effacer l’historique").set_class_name("danger");
        }
    }
    fn pin_dialog(&self, unlock: Option<usize>) {
        let root = dialog("Code parental");
        if self.pin.is_some() {
            make_pin(&root, "current-code", "Code actuel")
        }
        if let Some(i) = unlock {
            button(&root, &format!("unlock-{i}"), "Déverrouiller").set_class_name("primary");
        } else {
            make_pin(&root, "next-code", "Nouveau code de 4 à 12 chiffres");
            make_pin(&root, "confirm-code", "Confirmer le code");
            button(&root, "save-code", "Enregistrer").set_class_name("primary");
            if self.pin.is_some() && !self.family.profiles.iter().any(|p| p.is_child) {
                button(&root, "remove-code", "Retirer le code");
            }
        }
        with_id(&root, "p", "auth-error", "");
    }
    fn validate_code(&mut self, unlock: Option<usize>, remove: bool) {
        if self.auth_busy || unlock.is_none() && !self.admin() {
            return;
        }
        let mut pin = self.pin.clone();
        let existing = if pin.is_some() {
            val("current-code")
        } else {
            String::new()
        };
        let next = if unlock.is_none() && !remove {
            if val("next-code") != val("confirm-code") {
                text("auth-error", "Les codes diffèrent.");
                return;
            }
            Some(val("next-code"))
        } else {
            None
        };
        self.auth_busy = true;
        let active = self.family.me().id.clone();
        let lock = read(LOCK);
        spawn_local(async move {
            let passed = if let Some(p) = &mut pin {
                p.check(&existing, now()).await
            } else {
                unlock.is_none()
            };
            let next_pin = if let Some(code) = next.filter(|_| passed) {
                Pin::make(&code).await.ok()
            } else {
                None
            };
            update(|a| {
                a.auth_busy = false;
                if a.me().id != active || read(LOCK) != lock {
                    return;
                }
                let notify = |s: &str| {
                    if doc().get_element_by_id("auth-error").is_some() {
                        text("auth-error", s)
                    } else {
                        status(s)
                    }
                };
                if !passed {
                    if let Some(p) = &pin {
                        write(LOCK, &serde_json::to_string(p).unwrap());
                        notify(if p.blocked_until > now() {
                            "Trop de tentatives. Patientez 30 secondes."
                        } else {
                            "Code incorrect."
                        })
                    }
                    a.pin = pin;
                    return;
                }
                if !modal().open() || doc().get_element_by_id("auth-error").is_none() {
                    return;
                }
                if let Some(i) = unlock {
                    a.pin = pin;
                    if let Some(p) = &a.pin {
                        write(LOCK, &serde_json::to_string(p).unwrap());
                    }
                    a.activate(i);
                    return;
                }
                if remove {
                    forget(LOCK);
                    if read(LOCK).is_some() {
                        notify(vault::UNAVAILABLE);
                        return;
                    }
                    a.pin = None
                } else if let Some(p) = next_pin {
                    if !write(LOCK, &serde_json::to_string(&p).unwrap()) {
                        notify(vault::UNAVAILABLE);
                        return;
                    }
                    a.pin = Some(p);
                } else {
                    notify("Choisissez entre 4 et 12 chiffres. Le stockage sécurisé est requis.");
                    return;
                }
                close();
                status("Verrou parental mis à jour.");
                if a.mode == "settings" {
                    a.settings()
                }
            });
        });
    }
    fn activate(&mut self, i: usize) {
        if i >= self.family.profiles.len() {
            return;
        }
        self.stop();
        self.abort_load();
        cancel(&mut self.guide_task);
        self.clear_selection();
        self.pending = None;
        close();
        self.tmdb_session.clear();
        self.reset_public();
        let previous = self.family.active;
        self.family.active = i;
        if !self.save() {
            self.family.active = previous;
            return;
        }
        self.family.previous = None;
        self.collection_draft = None;
        self.home_room.clear();
        self.category.clear();
        self.active_episode = 0;
        self.back_stack.clear();
        self.apply_style();
        self.navigate("home");
        if self.me().is_child {
            status("Profil enfant · Seuls les titres autorisés sont visibles.")
        } else {
            status("")
        }
    }
    fn profile_action(&mut self, action: &str, n: usize) {
        let Some(p) = self.family.profiles.get(n) else {
            return;
        };
        match action {
            "profile" => {
                if n == self.family.active {
                    close();
                    return;
                }
                if p.is_child && self.pin.is_none() {
                    status("Créez un code parental avant d’ouvrir le profil enfant.");
                    if self.admin() {
                        self.pin_dialog(None)
                    }
                    return;
                }
                if self.me().is_child {
                    self.pin_dialog(Some(n))
                } else {
                    self.activate(n)
                }
            }
            "unlock" => self.validate_code(Some(n), false),
            "rename-profile" if self.admin() => {
                if let Some(name) = ask_name("Nom du profil", &p.name) {
                    self.family.previous = None;
                    self.family.profiles[n].name = name;
                    self.save();
                    self.profiles();
                    self.apply_style()
                }
            }
            "delete-profile"
                if self.admin()
                    && n != self.family.active
                    && confirm("Effacer ce profil et son historique ?") =>
            {
                self.family.previous = None;
                let p = self.family.profiles.remove(n);
                self.family.options.remove(&p.id);
                if self.family.active > n {
                    self.family.active -= 1
                }
                self.save();
                self.profiles();
            }
            "allow" if self.admin() && p.is_child => {
                if let Some(i) = self.selected {
                    self.family.previous = None;
                    toggle(&mut self.family.profiles[n].allowed, &self.ids[i]);
                    self.save();
                    self.organize()
                }
            }
            _ => (),
        }
    }
    pub fn import_file(&mut self) {
        if !self.admin() {
            return;
        }
        let Some(f) = selected_file("import") else {
            return;
        };
        set("import", "");
        let user = self.me().id.clone();
        spawn_local(async move {
            let result = provider::file(f, MAX_BACKUP)
                .await
                .and_then(|data| {
                    String::from_utf8(data)
                        .map_err(|_| "Le fichier n’est pas un JSON en UTF-8.".to_owned())
                })
                .and_then(|s| Family::restore(&s).map_err(String::from));
            let mut stored = Vec::new();
            if result.is_ok() {
                for slot in ["1", "2", "3", "4"] {
                    if let Some(alias) = vault::saved_alias(slot).await {
                        stored.push((slot, alias));
                    }
                }
            }
            update(|a| {
                if a.admin() && a.me().id == user {
                    match result {
                        Ok(group) => a.preview(group, stored),
                        Err(e) => status(&e),
                    }
                }
            });
        })
    }
    pub fn preview(&mut self, group: Family, stored: Vec<(&str, String)>) {
        let root = dialog("Aperçu de la sauvegarde");
        let children = group.profiles.iter().filter(|p| p.is_child).count();
        let total = group
            .profiles
            .iter()
            .map(|p| p.portable_state.history.len())
            .sum::<usize>();
        append(
            &root,
            "p",
            &format!(
                "{} {} · {children} {} · {total} {}",
                group.profiles.len(),
                tr(if group.profiles.len() > 1 {
                    "profils"
                } else {
                    "profil"
                }),
                tr(if children == 1 { "enfant" } else { "enfants" }),
                tr(if total == 1 { "lecture" } else { "lectures" })
            ),
        );
        append(
            &root,
            "p",
            &tr("Le remplacement efface les profils actuels. Le code parental local reste inchangé."),
        );
        self.pending_sources.clear();
        let aliases = group.aliases();
        let active = self.alias().to_owned();
        for (slot, source) in std::iter::once(("", active)).chain(stored) {
            if source.is_empty() || self.pending_sources.contains(&source) {
                continue;
            }
            let label = if slot.is_empty() {
                tr("Rattacher au catalogue ouvert")
            } else {
                format!("{} {slot}", tr("Rattacher à la source"))
            };
            let id = association_id(self.pending_sources.len());
            dropdown(&root, &id, &label, &[("", "Ne rien rattacher")], "");
            for a in &aliases {
                add_option(&id, a, a);
            }
            self.pending_sources.push(source);
        }
        with_id(
            &root,
            "p",
            "association-info",
            &tr("Chaque source non associée reste détachée de son catalogue local."),
        );
        button(&root, "replace", "Remplacer les profils").set_class_name("danger");
        self.pending = Some(group)
    }
    fn import_profiles(&mut self) {
        if !self.admin()
            || !confirm("Remplacer tous les profils et leurs préférences par cette sauvegarde ?")
        {
            return;
        }
        let Some(group) = self.pending.clone() else {
            return;
        };
        let bindings = self
            .pending_sources
            .iter()
            .enumerate()
            .map(|(i, s)| (s.clone(), val(&association_id(i))))
            .collect::<Vec<_>>();
        match group.associate(&bindings) {
            Ok(next) => {
                self.stop();
                self.clear_selection();
                let old = std::mem::replace(&mut self.family, next);
                if self.save() {
                    cancel(&mut self.follow_task);
                    self.pending = None;
                    self.pending_sources.clear();
                    self.collection_draft = None;
                    self.tmdb_session.clear();
                    self.reset_public();
                    self.home_room.clear();
                    self.category.clear();
                    self.active_episode = 0;
                    self.back_stack.clear();
                    close();
                    self.apply_style();
                    self.navigate("home");
                    status("Profils restaurés.")
                } else {
                    self.family = old;
                    close()
                }
            }
            Err(e) => text("association-info", e),
        }
    }
    pub fn guide_dialog(&self) {
        if !self.admin() {
            return;
        }
        let root = dialog("Guide TV");
        file_button(
            &root,
            "guide-file",
            "Fichier XMLTV ou XMLTV.gz",
            ".xml,.xmltv,.gz",
        );
        field(&root, "guide-url", "Adresse XMLTV", "password", "");
        button(&root, "guide-load", "Charger le guide").set_class_name("primary");
        if self.head.as_ref().is_some_and(|h| h.guide.is_some()) {
            button(&root, "guide-refresh", "Actualiser le guide associé");
        }
    }
    fn edit(&self) {
        let Some(i) = self.selected.filter(|_| self.admin()) else {
            return;
        };
        let c = self.correction(i);
        let root = dialog("Corriger la fiche");
        field(
            &root,
            "rename",
            "Titre",
            "text",
            c.and_then(|o| o.title.as_deref()).unwrap_or(""),
        );
        field(
            &root,
            "synopsis",
            "Résumé",
            "textarea",
            c.and_then(|o| o.synopsis.as_deref()).unwrap_or(""),
        );
        field(
            &root,
            "artwork",
            "Adresse publique de l’affiche",
            "url",
            c.and_then(|o| o.artwork.as_deref()).unwrap_or(""),
        );
        if self.list.items[i].kind != Kind::Live {
            let id = c
                .and_then(|o| o.tmdb.clone())
                .or_else(|| {
                    self.details
                        .get(&i)
                        .and_then(|d| d.tmdb_id)
                        .map(|id| id.to_string())
                })
                .unwrap_or_default();
            field(&root, "tmdb-id", "Identifiant TMDB", "number", &id);
            let detail = append(&root, "details", "");
            append(&detail, "summary", "Compléter avec TMDB");
            field(
                &detail,
                "api-key",
                "Clé TMDB v3 pour cette requête",
                "password",
                "",
            );
            button(detail.as_ref(), "tmdb", "Chercher la fiche");
        }
        let line = row(&root);
        button(&line, "save-details", "Enregistrer").set_class_name("primary");
        button(&line, "reset-details", "Effacer la correction");
        with_id(&root, "p", "invalid-entry", "");
    }
    fn save_details(&mut self, reset: bool) {
        let Some(i) = self.selected.filter(|_| self.admin()) else {
            return;
        };
        let id = self.ids[i].clone();
        let c = Correction {
            id: id.clone(),
            title: optional("rename"),
            synopsis: optional("synopsis"),
            artwork: optional("artwork"),
            tmdb: if self.list.items[i].kind == Kind::Live {
                None
            } else {
                optional("tmdb-id")
            },
        };
        let mut p = self.me().clone();
        p.overrides.retain(|r| r.id != id);
        if !reset {
            p.overrides.push(c)
        }
        if !p.validate() {
            text(
                "invalid-entry",
                "Vérifiez le texte, l’identifiant et l’image publique sans paramètres.",
            );
            return;
        }
        self.family.edit(p);
        self.save();
        close();
        self.filter();
        self.draw_detail()
    }
    fn tmdb(&mut self) {
        let Some(i) = self.selected.filter(|_| self.admin()) else {
            return;
        };
        let Some(id) = val("tmdb-id").parse::<u64>().ok().filter(|n| *n > 0) else {
            text("invalid-entry", "Identifiant TMDB invalide.");
            return;
        };
        let key = val("api-key");
        set("api-key", "");
        let lang = self.language();
        let is_series = self.list.items[i].kind == Kind::Series;
        cancel(&mut self.detail_task);
        let c = ctrl();
        self.detail_task = Some(c.clone());
        text("invalid-entry", "Recherche…");
        spawn_local(async move {
            let result = provider::tmdb(id, is_series, &key, lang, &c).await;
            update(|a| {
                if a.detail_task.as_ref() != Some(&c) || a.selected != Some(i) {
                    return;
                }
                let editing = doc().get_element_by_id("invalid-entry").is_some();
                match result {
                    Ok(info) => {
                        if editing {
                            if val("synopsis").is_empty() {
                                set("synopsis", &info.description)
                            }
                            text(
                                "invalid-entry",
                                "Fiche disponible. Enregistrez pour conserver le résumé.",
                            )
                        }
                        a.set_details(i, info);
                        a.draw_detail()
                    }
                    Err(e) => {
                        if editing {
                            text("invalid-entry", &e)
                        } else {
                            status(&e)
                        }
                    }
                }
            });
        });
    }
    fn visibility(&self) {
        if !self.admin() {
            return;
        }
        let root = dialog("Contenus masqués");
        let p = self.me();
        for (n, g) in p.hidden_groups.iter().enumerate() {
            button(
                &root,
                &format!("show-group-{n}"),
                &format!("{} · {}", tr("Afficher"), self.group_label(&g.name)),
            );
        }
        for (i, _) in self
            .list
            .items
            .iter()
            .enumerate()
            .filter(|(i, _)| p.hidden.contains(&self.ids[*i]))
            .take(500)
        {
            button(
                &root,
                &format!("unhide-{i}"),
                &format!("{} · {}", tr("Afficher"), self.title(i)),
            );
        }
        if p.hidden.is_empty() && p.hidden_groups.is_empty() {
            append(&root, "p", &tr("Aucun titre masqué."));
        } else {
            button(&root, "show-all", "Tout afficher");
        }
    }
    fn organize(&self) {
        let Some(i) = self.selected else { return };
        let root = dialog("Ranger ce titre");
        let p = self.me();
        let id = &self.ids[i];
        append(&root, "p", self.title(i));
        if shown("play-dialog") {
            let b = button(&root, "player-default-favorite", "Favoris");
            icon(&b, if p.fav(id) { "check" } else { "star" });
            b.set_class_name("assign-row");
            pressed(&b.id(), p.fav(id));
            let _ = b.focus();
        }
        let pinned = p
            .portable_state
            .dock_sections
            .iter()
            .any(|l| l.id == "shortcuts" && l.ids.contains(id));
        button(
            &root,
            "pin-shortcut",
            if pinned {
                "Retirer le raccourci du Dock"
            } else {
                "Ajouter un raccourci au Dock"
            },
        );
        pressed("pin-shortcut", pinned);
        for (k, lists) in [
            ("c", &p.collections),
            ("d", &p.portable_state.dock_sections),
            ("f", &p.portable_state.favorite_lists),
        ] {
            for (n, l) in lists.iter().enumerate().filter(|(_, l)| {
                l.is_default != Some(true)
                    && !(k == "d" && l.id == "shortcuts")
                    && l.kind
                        .as_deref()
                        .is_none_or(|v| v == kind(self.list.items[i].kind))
            }) {
                let b = button(
                    &root,
                    &format!("add-{k}-{n}"),
                    &format!(
                        "{} {}",
                        match k {
                            "c" => "＋",
                            "d" => "▱",
                            _ => "★",
                        },
                        l.name
                    ),
                );
                pressed(&b.id(), l.ids.contains(id));
            }
        }
        let line = row(&root);
        button(&line, "new-collection", "+ Collection");
        button(&line, "new-folder", "+ Dock");
        button(&line, "new-favorites", "+ Favoris");
        if self.admin() {
            for (n, child) in self
                .family
                .profiles
                .iter()
                .enumerate()
                .filter(|(_, p)| p.is_child)
            {
                let b = button(
                    &root,
                    &format!("allow-{n}"),
                    &format!("{} {}", tr("Autoriser pour"), child.name),
                );
                pressed(&b.id(), child.allowed.contains(id))
            }
            let line = row(&root);
            button(&line, "hide", "Masquer le titre");
            button(&line, "hide-group", "Masquer la catégorie");
        }
    }
    fn undo_button(&self, root: &Element) {
        if self.admin() && self.family.can_undo() {
            button(root, "undo-last", "Annuler la dernière modification");
        }
    }
    fn undo_last(&mut self) {
        if !self.admin() || !self.family.undo() {
            return;
        }
        self.save();
        if self.selected.is_some_and(|i| !self.visible(i)) {
            self.stop();
            self.clear_selection();
        }
        self.filters();
        self.render_dock();
        self.draw_detail();
        if doc().get_element_by_id("profile-0").is_some() {
            self.profiles();
        } else {
            self.manage();
        }
    }
    fn manage(&self) {
        let root = dialog("Mes listes");
        self.undo_button(&root);
        let p = self.me();
        let line = row(&root);
        button(&line, "new-collection", "+ Collection");
        button(&line, "new-folder", "+ Dock");
        for (k, lists) in [
            ("c", &p.collections),
            ("d", &p.portable_state.dock_sections),
            ("f", &p.portable_state.favorite_lists),
        ] {
            for (n, l) in lists
                .iter()
                .enumerate()
                .filter(|(_, l)| l.is_default != Some(true))
            {
                let line = row(&root);
                let prefix = match k {
                    "c" => "+",
                    "d" => "▱",
                    _ => "★",
                };
                button(
                    &line,
                    &format!("view-{k}-{n}"),
                    &format!("{prefix} {} ({})", l.name, l.ids.len()),
                )
                .set_class_name("grow");
                button(&line, &format!("rename-{k}-{n}"), "Renommer");
                if k == "c" && self.admin() {
                    button(&line, &format!("organize-list-{n}"), "Organiser");
                }
                if k == "d" {
                    if l.id != "shortcuts" {
                        button(&line, &format!("parent-d-{n}"), "Dossier parent");
                    }
                    button(&line, &format!("arrange-{n}"), "Ordre des titres");
                    if n > 0 {
                        button(&line, &format!("raise-d-{n}"), "↑");
                    }
                }
                button(&line, &format!("remove-{k}-{n}"), "×");
            }
        }
        for (n, s) in p.smart_shelves.iter().enumerate() {
            let line = row(&root);
            button(&line, &format!("view-s-{n}"), &format!("⌕ {}", s.name)).set_class_name("grow");
            if !self.admin() {
                continue;
            }
            button(&line, &format!("edit-rule-{n}"), "Modifier");
            button(
                &line,
                &format!("toggle-s-{n}"),
                if s.enabled == Some(false) {
                    "Activer"
                } else {
                    "Suspendre"
                },
            );
            button(&line, &format!("remove-s-{n}"), "×");
        }
    }
    fn new_list(&mut self, k: &str) {
        let Some(name) = ask_name("Nom de la liste", "") else {
            return;
        };
        let organize = doc().get_element_by_id("new-favorites").is_some();
        let item = self.selected.filter(|_| organize);
        let id = uid();
        let mut list = List {
            id,
            name,
            ..Default::default()
        };
        if let Some(i) = item {
            list.ids.insert(self.ids[i].clone());
        }
        let mut p = self.me().clone();
        match k {
            "new-folder" => {
                list.symbol = Some("folder".into());
                p.portable_state.dock_sections.push(list)
            }
            "new-favorites" => {
                list.kind = Some(
                    item.map(|i| kind(self.list.items[i].kind))
                        .unwrap_or_else(|| match self.active_kind() {
                            "live" => "live",
                            "series" => "series",
                            _ => "movie",
                        })
                        .into(),
                );
                list.is_default = Some(false);
                p.portable_state.favorite_lists.push(list)
            }
            _ => p.collections.push(list),
        }
        if !p.validate() {
            status("Limite de listes atteinte.");
            return;
        }
        self.family.edit(p);
        self.save();
        self.filters();
        self.render_dock();
        if organize {
            self.organize()
        } else if shown("modal") {
            self.manage()
        }
    }
    fn list_action(&mut self, op: &str, n: usize) {
        let Some((action, k)) = op.rsplit_once('-') else {
            return;
        };
        if action == "view" {
            close();
            self.category.clear();
            self.navigate("all");
            set("shelf", &format!("{k}{n}"));
            self.filter();
            return;
        }
        let mut p = self.me().clone();
        let mut organize = false;
        if k == "s" {
            if n >= p.smart_shelves.len() {
                return;
            }
            if action == "toggle" {
                let s = &mut p.smart_shelves[n];
                s.enabled = Some(s.enabled == Some(false))
            } else if action == "remove" && confirm("Supprimer cette recherche ?") {
                p.smart_shelves.remove(n);
            }
        } else {
            let lists = match k {
                "c" => &mut p.collections,
                "d" => &mut p.portable_state.dock_sections,
                "f" => &mut p.portable_state.favorite_lists,
                _ => return,
            };
            if n >= lists.len() {
                return;
            }
            match action {
                "add" => {
                    if let Some(i) = self.selected {
                        lists[n].ids.toggle(&self.ids[i]);
                        organize = true
                    }
                }
                "parent" => {
                    let root = dialog("Choisir un dossier parent");
                    button(
                        &root,
                        &format!("nest-{n}-{}", lists.len()),
                        "Racine du Dock",
                    );
                    for (j, l) in lists
                        .iter()
                        .enumerate()
                        .filter(|(j, l)| *j != n && l.id != "shortcuts")
                    {
                        button(&root, &format!("nest-{n}-{j}"), &l.name);
                    }
                    return;
                }
                "rename" => {
                    if let Some(v) = ask_name("Nom de la liste", &lists[n].name) {
                        lists[n].name = v
                    }
                }
                "raise" if n > 0 => lists.swap(n - 1, n),
                "remove" if confirm("Supprimer cette liste sans effacer les titres ?") => {
                    let removed = lists.remove(n);
                    for l in lists
                        .iter_mut()
                        .filter(|l| l.parent.as_ref() == Some(&removed.id))
                    {
                        l.parent = removed.parent.clone()
                    }
                }
                _ => return,
            }
        }
        if !p.validate() {
            status("Modification de liste invalide.");
            return;
        }
        self.family.edit(p);
        self.save();
        self.filters();
        self.render_dock();
        if organize {
            self.organize()
        } else if shown("modal") {
            self.manage()
        }
    }
    fn nest(&mut self, n: usize, parent: usize) {
        let mut p = self.me().clone();
        let lists = &mut p.portable_state.dock_sections;
        if n >= lists.len() {
            return;
        }
        lists[n].parent = lists.get(parent).map(|d| d.id.clone());
        if p.validate() {
            self.family.edit(p);
            self.save();
            self.render_dock()
        } else {
            status("Ce dossier créerait une boucle ou dépasserait quatre niveaux.")
        }
        self.manage()
    }
    fn smart(&mut self) {
        let Some(name) = ask_name("Nom de la recherche", "") else {
            return;
        };
        let codes = val("locale")
            .split(',')
            .filter(|v| !v.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>();
        let filter = Shelf {
            id: uid(),
            name,
            kind: match self.active_kind() {
                "live" => "live",
                "series" => "series",
                _ => "movie",
            }
            .into(),
            query: self.query(),
            order: val("sort"),
            source: Some(self.alias().into()),
            language_codes: (!codes.is_empty()).then_some(codes),
            enabled: Some(true),
        };
        let mut p = self.me().clone();
        p.smart_shelves.push(filter);
        if !p.validate() {
            status("Vérifiez les critères et les bornes.");
            return;
        }
        self.family.edit(p);
        self.save();
        shut("filters");
        self.filters();
        status("Recherche enregistrée dans Mes listes.")
    }
    fn order(&self, home: bool) {
        let root = dialog(if home {
            "Rubriques de l’accueil"
        } else {
            "Ordre du Dock"
        });
        let pref = self.pref();
        let keys = if home {
            &self.me().preferences.home_sections
        } else {
            &pref.order
        };
        for (i, k) in keys.iter().enumerate() {
            let line = row(&root);
            let title = if home {
                SECTIONS
                    .iter()
                    .find(|r| r.0 == k)
                    .map(|r| r.1)
                    .unwrap_or("")
            } else {
                pref.labels.get(k).map(String::as_str).unwrap_or(label(k))
            };
            append(&line, "b", &tr(title)).set_class_name("grow");
            let prefix = if home { "home" } else { "dock" };
            if i > 0 {
                button(&line, &format!("{prefix}-up-{i}"), "↑");
            }
            if i + 1 < keys.len() {
                button(&line, &format!("{prefix}-down-{i}"), "↓");
            }
            if home {
                button(&line, &format!("home-remove-{i}"), "×");
            } else {
                button(&line, &format!("dock-label-{i}"), "Renommer");
            }
        }
        if home {
            for (i, (k, title)) in SECTIONS.iter().enumerate() {
                if !keys.iter().any(|v| v == k) {
                    button(&root, &format!("home-add-{i}"), &format!("+ {title}"));
                }
            }
        }
    }
    fn reorder(&mut self, op: &str, n: usize) {
        let home = op.starts_with("home-");
        let keys = if home {
            &mut self.family.me_mut().preferences.home_sections
        } else {
            &mut self.family.options().order
        };
        match op {
            "home-add" => {
                if let Some((k, _)) = SECTIONS.get(n) {
                    keys.push((*k).into())
                }
            }
            _ if n >= keys.len() => return,
            "home-remove" => {
                keys.remove(n);
            }
            "dock-up" | "home-up" if n > 0 => keys.swap(n, n - 1),
            "dock-down" | "home-down" if n + 1 < keys.len() => keys.swap(n, n + 1),
            "dock-label" => {
                let k = keys[n].clone();
                if let Some(s) = ask_name("Libellé", label(&k)) {
                    self.family.options().labels.insert(k, s);
                }
            }
            _ => return,
        }
        self.save();
        self.render_dock();
        if home || shown("modal") {
            self.order(home)
        } else {
            self.settings()
        }
    }
    fn follow(&mut self) {
        let Some(i) = self.selected else { return };
        let id = self.ids[i].clone();
        let mut p = self.me().clone();
        if let Some(n) = p.followed_series.iter().position(|f| f.id == id) {
            p.followed_series.remove(n);
        } else {
            let title = self.title(i);
            let name = if readable(title, 256) {
                title.to_owned()
            } else {
                "Série".into()
            };
            let episodes = self
                .episodes
                .iter()
                .map(|e| reference(self.alias(), e))
                .collect();
            p.followed_series.push(Follow {
                id,
                source: self.alias().to_owned(),
                name,
                episodes,
                initialized: !self.episodes.is_empty(),
                observed: Some(stamp(now())),
                ..Default::default()
            })
        }
        if p.validate() {
            self.family.edit(p);
            self.save();
            self.draw_detail();
            self.filter()
        }
    }
    pub fn library_action(&mut self, id: &str) {
        match id {
            "network-fast" | "network-standard" | "network-stable" => {
                let (timeout, stall, cache) = match id {
                    "network-fast" => (5, 10, 6),
                    "network-stable" => (40, 30, 40),
                    _ => (20, 20, 18),
                };
                let p = self.family.options();
                p.connection.timeout = timeout;
                p.connection.stall = stall;
                p.cache = cache;
                self.save();
                self.settings()
            }
            "library-stars" => self.click("stars"),
            "audio-preferences" => self.audio_preferences(),
            _ if id.starts_with("library-") => {
                if self.head.is_none() {
                    self.source_dialog("all");
                    return;
                }
                self.category.clear();
                self.navigate("all");
                set("shelf", &id[8..]);
                self.filter()
            }
            "profile" | "profiles" => self.profiles(),
            "pin" if self.admin() => self.pin_dialog(None),
            "save-code" | "remove-code" => self.validate_code(None, id == "remove-code"),
            "new-profile" | "new-child"
                if self.admin() && self.family.profiles.len() < MAX_PROFILES =>
            {
                if let Some(name) = ask_name("Nom du profil", "") {
                    self.family.previous = None;
                    self.family.profiles.push(Profile {
                        id: uid(),
                        name,
                        is_child: id == "new-child",
                        ..Default::default()
                    });
                    self.save();
                    self.profiles()
                }
            }
            "backup" if self.admin() => match self.family.backup(now()) {
                Ok(data) => {
                    if download(&data, "Dock-IPTV-bibliotheque.json").is_err() {
                        status("Export impossible.")
                    }
                }
                Err(e) => status(e),
            },
            "replace" => self.import_profiles(),
            "guide" => self.guide_dialog(),
            "guide-load" | "guide-refresh" if self.admin() => {
                let url = if id == "guide-refresh" {
                    self.head.as_ref().and_then(|h| h.guide.clone())
                } else {
                    optional("guide-url")
                };
                let file = selected_file("guide-file");
                close();
                self.load_guide(url, file)
            }
            "edit" => self.edit(),
            "save-details" | "reset-details" => self.save_details(id == "reset-details"),
            "set-tmdb" | "clear-tmdb" if self.admin() => {
                let clear = id == "clear-tmdb";
                let key = if clear {
                    String::new()
                } else {
                    val("tmdb-session").trim().to_ascii_lowercase()
                };
                set("tmdb-session", "");
                if clear || key.len() == 32 && key.bytes().all(|b| b.is_ascii_hexdigit()) {
                    self.tmdb_session = key;
                    self.reset_public();
                    self.settings();
                    text(
                        "tmdb-note",
                        &tr(if clear {
                            "Clé retirée."
                        } else {
                            "Clé activée pour cette session."
                        }),
                    );
                } else {
                    text(
                        "tmdb-note",
                        &tr("Une clé TMDB fait 32 caractères, chiffres et lettres de a à f."),
                    );
                }
                let _ = element("tmdb-session").focus();
            }
            "tmdb" => self.tmdb(),
            "visibility" => self.visibility(),
            _ if id.starts_with("order-") && self.admin() => self.collection_action(&id[6..]),
            "undo-last" => self.undo_last(),
            "show-all" if self.admin() => {
                let mut p = self.me().clone();
                p.hidden.clear();
                p.hidden_groups.clear();
                self.family.edit(p);
                self.save();
                self.visibility();
                self.filters()
            }
            "organize" => self.organize(),
            "manage" | "lists" => self.manage(),
            "new-collection" | "new-folder" | "new-favorites" => self.new_list(id),
            "smart" if self.admin() => self.smart(),
            "home-edit" | "dock-edit" => self.order(id == "home-edit"),
            "clear-history" if confirm("Effacer l’historique et les reprises de ce profil ?") => {
                self.stop();
                self.family.me_mut().portable_state.history.clear();
                self.family.options().searches.clear();
                self.save();
                self.render_dock();
                self.draw_detail()
            }
            "hide" | "hide-group" if self.admin() => {
                if let Some(i) = self.selected {
                    let group = &self.list.items[i].group;
                    if id == "hide-group" && !readable(group, 256) {
                        return;
                    }
                    let scope = self.alias().to_owned();
                    let mut p = self.me().clone();
                    if id == "hide" {
                        p.hidden.insert(self.ids[i].clone());
                    } else {
                        p.hidden_groups.push(Group {
                            source: scope,
                            name: group.clone(),
                        })
                    }
                    close();
                    self.stop();
                    self.clear_selection();
                    self.family.edit(p);
                    self.save();
                    self.filters();
                    self.render_dock()
                }
            }
            "star" | "mark" => {
                if let Some(i) = self.selected {
                    let key = &self.ids[i];
                    let p = self.family.me_mut();
                    if id == "star" {
                        p.favorite(kind(self.list.items[i].kind), key)
                    } else {
                        p.mark(key, now())
                    }
                    self.save();
                    self.filter();
                    self.draw_detail()
                }
            }
            "follow" => self.follow(),
            "read-episodes" => {
                if let Some(i) = self.selected {
                    if let Some(f) = self
                        .family
                        .me_mut()
                        .followed_series
                        .iter_mut()
                        .find(|f| f.id == self.ids[i])
                    {
                        f.new.clear();
                        self.save();
                        self.render();
                        self.draw_detail()
                    }
                }
            }
            _ => {
                let Some((name, n)) = id.rsplit_once('-') else {
                    return;
                };
                let Ok(n) = n.parse::<usize>() else { return };
                match name {
                    "edit-rule" if self.admin() => self.edit_rule(n),
                    "save-rule" if self.admin() => self.save_rule(n),
                    "organize-list" if self.admin() => self.edit_collection(n),
                    "profile" | "rename-profile" | "delete-profile" | "unlock" | "allow" => {
                        self.profile_action(name, n)
                    }
                    "unhide" if self.admin() && n < self.ids.len() => {
                        let mut p = self.me().clone();
                        p.hidden.remove(&self.ids[n]);
                        self.family.edit(p);
                        self.save();
                        self.visibility();
                        self.filters()
                    }
                    "show-group" if self.admin() && n < self.me().hidden_groups.len() => {
                        let mut p = self.me().clone();
                        p.hidden_groups.remove(n);
                        self.family.edit(p);
                        self.save();
                        self.visibility();
                        self.filters()
                    }
                    "watched" => {
                        if let Some(e) = self.episodes.get(n) {
                            let key = reference(self.alias(), e);
                            self.family.me_mut().mark(&key, now());
                            self.save();
                            self.draw_detail();
                            self.render()
                        }
                    }
                    _ if name.starts_with("nest-") => {
                        if let Ok(k) = name[5..].parse() {
                            self.nest(k, n)
                        }
                    }
                    _ if name.starts_with("home-") || name.starts_with("dock-") => {
                        self.reorder(name, n)
                    }
                    _ => self.list_action(name, n),
                }
            }
        }
    }
}
fn association_id(n: usize) -> String {
    if n == 0 {
        "associate".into()
    } else {
        format!("associate-{n}")
    }
}
