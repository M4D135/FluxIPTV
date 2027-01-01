//! TV (non-Windows) sections of the original web/settings.mjs. The same
//! markup is used while browsing the sidebar and while editing its controls.
use super::icon;
use crate::house::Settings;
use std::fmt::Write;
pub(super) fn cards(
    out: &mut String,
    section: &str,
    s: &Settings,
    selected: Option<usize>,
) -> bool {
    let focus = |i| if selected == Some(i) { "tv-focus" } else { "" };
    let checkbox = |label: &str, checked: bool, n| {
        format!("<label class='setting-row prefs-toggle {}'>{label}<input class='prefs-switch' type='checkbox' role='switch' {}></label>",focus(n),if checked{"checked"}else{""})
    };
    let choice = |label: &str, list: &[&str], at: usize, n| {
        let mut row = format!(
            "<fieldset class='prefs-choice {}'><legend>{label}</legend>",
            focus(n)
        );
        for (i, key) in list.iter().enumerate() {
            let _ = write!(row, "<button aria-pressed='{}'>{key}</button>", at == i);
        }
        row.push_str("</fieldset>");
        row
    };
    match section {
        "Dock" if selected.is_some_and(|n| n >= 4) => {
            out.push_str("<section class='prefs-card'><h2>Icônes et raccourcis</h2><hr>");
            let _ = write!(
                out,
                "<button class='source-row {}'>{}Icônes et raccourcis</button>",
                focus(4),
                icon("layout")
            );
            out.push_str(&checkbox("Afficher la vidéo en cours", s.dock_resume, 5));
            out.push_str(&choice(
                "Derniers titres regardés",
                &["Aucun", "3", "5", "8", "12"],
                [0, 3, 5, 8, 12]
                    .iter()
                    .position(|v| *v == s.dock_recent)
                    .unwrap_or_default(),
                6,
            ));
            if selected.is_some_and(|n| n >= 7) {
                out.clear();
                out.push_str("<section class='prefs-card'><h2>Icônes et raccourcis</h2><hr>");
            }
            let _=write!(out,"<button class='source-row {}'>{}Dossiers du Dock</button><button class='source-row {}'>{}Dock par défaut</button></section>",focus(7),icon("folder"),focus(8),icon("refresh"));
        }
        "Dock" => {
            out.push_str("<section class='prefs-card'><h2>Emplacement</h2><p>Sous la colonne de navigation, le dock est compact. En bas ou en haut, il garde une bande pour lui. À gauche et à droite, il devient une colonne. Sur l’accueil, il se tient en bas, en grand.</p><hr>");
            out.push_str(&checkbox(
                "Afficher le dock sur les écrans",
                s.dock_visible,
                0,
            ));
            let _=write!(out,"<p>L’accueil garde son dock pour aller partout. Quand le dock est masqué, Retour et Accueil sont en haut de la colonne.</p><fieldset class='dock-positions {}' aria-label='Emplacement du dock' {}>",focus(1),if s.dock_visible{""}else{"disabled"});
            let position = s.position();
            for (key, label) in [
                ("bottom", "En bas"),
                ("top", "En haut"),
                ("leading", "À gauche"),
                ("trailing", "À droite"),
            ] {
                let _=write!(out,"<button data-position='{key}' aria-pressed='{}'><span class='position-screen'></span><span>{label}</span></button>",position==key);
            }
            out.push_str("</fieldset></section>");
            if selected.is_some_and(|n| n >= 2) {
                out.clear();
            }
            out.push_str("<section class='prefs-card'><h2>Loupe et sélection</h2><p>L’icône sous la télécommande, le clavier ou le pointeur grandit, et ses voisines un peu moins.</p><hr>");
            out.push_str(&choice(
                "Agrandissement",
                &["Aucune", "Légère", "Normale", "Forte", "Maximale"],
                s.magnify as usize,
                2,
            ));
            out.push_str(&choice(
                "Icône sélectionnée",
                &["Contour", "Halo", "Soulevé"],
                [1, 0, 2][s.dock_look.min(2) as usize],
                3,
            ));
            out.push_str("</section>");
        }
        "Apparence" => {
            let _=write!(out,"<label class='setting-row {}'>Langue de l’interface<select id='interface-language'>",focus(0));
            for (n, title) in ["Langue de l’appareil", "English", "Français"]
                .iter()
                .enumerate()
            {
                let _ = write!(
                    out,
                    "<option {}>{title}</option>",
                    if s.language as usize == n {
                        "selected"
                    } else {
                        ""
                    }
                );
            }
            out.push_str(
                "</select></label><h2>Studio d’apparence</h2><div class='appearance-actions'>",
            );
            for (i, title, glyph) in [(1, "Fonds", "eye"), (2, "Thème", "grid")] {
                let _ = write!(
                    out,
                    "<button class='source-row {}'>{}{title}</button>",
                    focus(i),
                    icon(glyph)
                );
            }
            let _=write!(out,"</div><section class='prefs-card'><h2>Couleur de la sélection</h2><p>Le cadre de la chaîne, de la jaquette ou du bouton sélectionnés, sur tous les écrans.</p><hr><fieldset class='prefs-choice selection-colors {}' aria-label='Couleur de la sélection'>",focus(3));
            for (n, (label, c)) in [
                ("Rouge", "#ff3338"),
                ("Orange", "#ff8f1f"),
                ("Jaune", "#ffd633"),
                ("Vert", "#40e06b"),
                ("Bleu", "#5ca8ff"),
                ("Violet", "#b885ff"),
                ("Rose", "#ff75b8"),
                ("Blanc", "#fff"),
            ]
            .iter()
            .enumerate()
            {
                let name =
                    super::escape(crate::locale::label(s.language, "Couleur de la sélection"));
                let localized = super::escape(crate::locale::label(s.language, label));
                let _=write!(out,"<button aria-label='{name} · {localized}' aria-pressed='{}'><span class='selection-swatch' style='--selection:{c}'></span><span>{label} {}</span></button>",n==s.selection as usize,icon("check").replace("class='symbol'","class='symbol check'"));
            }
            out.push_str("</fieldset></section>");
            if selected.is_some_and(|n| n >= 4) {
                out.clear();
            } else {
                return true;
            }
            out.push_str("<section class='prefs-card'><h2>Fiches</h2><p>Les bandes-annonces sont cherchées dans la langue de l’application, sinon dans la version originale : d’abord celle du fournisseur, puis Wikidata, TMDB avec votre clé, KinoCheck, le magasin iTunes et Internet Archive. Le nom et l’année du titre leur sont envoyés, l’identifiant d’une vidéo à YouTube, le nom d’un acteur à TVmaze pour son portrait et le numéro public du film à KinoCheck. Le film lui-même n’est jamais lu à leur place. À votre demande, ces recherches complètent les données du fournisseur. Wikipédia peut fournir un résumé dans la langue de l’interface via Wikidata. TVmaze reçoit le titre de la série pour retrouver les images et les résumés des épisodes. Avec votre clé TMDB, vous pouvez également retrouver l’affiche, le fond et le résumé.</p><hr>");
            out.push_str(&checkbox(
                "Chercher les bandes-annonces en ligne",
                s.trailers,
                4,
            ));
            out.push_str(&checkbox(
                "Compléter les fiches avec des sources extérieures",
                s.film_facts,
                5,
            ));
            let _=write!(out,"<button class='source-row {}'>{}Clé TMDB</button><p>Facultative, enregistrée sur cet appareil.</p>",focus(6),icon("lock"));
            out.push_str("</section>");
        }
        "Graphismes" => {
            let _=write!(out,"<section class='prefs-card'><h2>Qualité graphique</h2><p>Comme dans un jeu : un préréglage règle d’un coup le verre, les mouvements, le repère du panneau actif, les fonds et l’aperçu des chaînes. Automatique suit l’appareil.</p><hr><div class='quality-presets {}'>",focus(0));
            let recommended = crate::quality::automatic();
            let custom = s.custom_graphics();
            let auto = format!(
                "Suit l’appareil : {} sur celui-ci.",
                ["Qualité", "Équilibré", "Fluide"][recommended as usize]
            );
            for (code,glyph,n,label,detail) in [
                ("auto","wand",3,"Automatique",auto.as_str()),
                ("fluid","bolt",2,"Fluide","Ni verre, ni mouvement, ni reflet : le plus léger. Un fond fixe par écran, sans aperçu automatique des chaînes."),
                ("balanced","dial",1,"Équilibré","Tout, sauf le reflet qui traverse un panneau quand la télécommande y entre."),
                ("quality","sparkle",0,"Qualité","Tout : verre, mouvements et inclinaison de la sélection, reflet du panneau, fonds et aperçus.") ] {
                let _=write!(out,"<button class='quality-preset' data-quality-choice='{code}' aria-pressed='{}'>{}<strong>{label}</strong><small>{detail}</small>{}</button>",!custom && s.quality==n,icon(glyph),if n==recommended{"<span class='quality-badge'>CONSEILLÉ</span>"}else{""});
            }
            out.push_str("</div>");
            if custom {
                out.push_str("<p class='secondary-text'>Personnalisé : les réglages plus bas ne suivent aucun préréglage.</p>");
            }
            if selected.is_some_and(|n| n >= 2) {
                out.clear();
            } else {
                out.push_str("</section>");
            }
            out.push_str("<section class='prefs-card'><h2>Réglages détaillés</h2><p>Chacun se change à part ; en changer un quitte Automatique.</p><hr>");
            out.push_str(&checkbox("Liquid Glass", s.glass, 1));
            out.push_str(&checkbox("Mouvements de la sélection", !s.no_motion, 2));
            if selected.is_some_and(|n| n >= 3) {
                out.clear();
            } else {
                out.push_str("</section>");
            }
            out.push_str("<section class='prefs-card'><h2>Aperçu des chaînes TV</h2><p>La chaîne sélectionnée s’anime dans son écran après un délai.</p><hr>");
            out.push_str(&checkbox("Aperçu TV automatique", s.preview_delay != 0, 3));
            out.push_str(&choice(
                "Délai avant l’aperçu TV",
                &["1 s", "3 s", "5 s", "10 s"],
                [1, 3, 5, 10]
                    .iter()
                    .position(|&n| n == s.interval())
                    .unwrap_or_default(),
                4,
            ));
            out.push_str("</section><section class='prefs-card'>");
            out.push_str(&checkbox("Affiches et logos du fournisseur", s.visuals, 5));
            out.push_str("</section>");
        }
        "Vidéo" => {
            out.push_str("<section class='prefs-card'><h2>Lecture et décodage</h2><p>Choisissez les déplacements et la reprise dans la vidéo.</p><hr>");
            out.push_str(&choice(
                "Saut avant / arrière",
                &["5 s", "10 s", "15 s", "30 s", "60 s", "120 s"],
                [5, 10, 15, 30, 60, 120]
                    .iter()
                    .position(|&n| n == s.skip)
                    .unwrap_or(2),
                0,
            ));
            out.push_str(&choice(
                "Tampon du direct",
                &["15 min", "Illimité"],
                s.unlimited_live as usize,
                1,
            ));
            out.push_str("<p class='secondary-text'>La durée disponible dépend du flux et de l’espace disponible sur l’appareil.</p>");
            out.push_str(&checkbox(
                "Proposer de reprendre les films et les épisodes",
                s.offer_resume,
                2,
            ));
            out.push_str(&checkbox("Enchaîner les épisodes", s.autoplay, 3));
            out.push_str(&choice(
                "Lecture automatique",
                &["Activée", "Attendre Lecture"],
                (!s.start_playing) as usize,
                4,
            ));
            out.push_str("</section>");
        }
        "Télécommande" => {
            out.push_str("<section class='prefs-card'><h2>Profil</h2><hr>");
            let _ = write!(
                out,
                "<label class='setting-row {}'>Télécommande<select aria-label='Profil'>",
                focus(0)
            );
            for (i, key) in crate::remote::PROFILES.iter().enumerate() {
                let _ = write!(
                    out,
                    "<option {}>{key}</option>",
                    if s.remote.profile as usize == i {
                        "selected"
                    } else {
                        ""
                    }
                );
            }
            out.push_str("</select></label>");
            out.push_str(&choice(
                "Touche rouge",
                &["Favoris", "Recherche", "Guide TV", "Accueil"],
                s.red.min(3) as usize,
                1,
            ));
            out.push_str(&choice(
                "Défilement du catalogue",
                &["Vertical", "Horizontal"],
                s.horizontal as usize,
                2,
            ));
            out.push_str(&choice(
                "Saut de lecture",
                &["5 s", "10 s", "15 s", "30 s", "60 s", "120 s"],
                [5, 10, 15, 30, 60, 120]
                    .iter()
                    .position(|v| *v == s.skip)
                    .unwrap_or(2),
                3,
            ));
            let _ = write!(
                out,
                "<button class='source-row {}'>{}Toutes les touches</button></section>",
                focus(4),
                icon("keyboard")
            );
            // The profile can override these defaults. Display the action
            // that a press will actually dispatch, including custom mappings.
            out.push_str("<section class='prefs-card keyboard-map'><h2>Clavier</h2><dl>");
            for (letter, code) in [
                ('D', 32),
                ('Z', 54),
                ('H', 36),
                ('T', 48),
                ('F', 34),
                ('S', 47),
            ] {
                let action = s.remote.map(code);
                if let Some((name, _)) = crate::remote::ACTIONS.iter().find(|(_, id)| *id == action)
                {
                    let _ = write!(
                        out,
                        "<div><dt>{letter}</dt><dd>{}</dd></div>",
                        super::escape(crate::locale::label(s.language, name))
                    );
                }
            }
            out.push_str("</dl></section>");
        }
        "Audio et sous-titres" if selected.is_some() => {
            out.push_str(
                "<section class='prefs-card'><h2>Préférences de pistes du profil</h2><hr>",
            );
            out.push_str(&choice(
                "Son à l’ouverture (VLC)",
                &["Activé", "Muet"],
                s.muted as usize,
                0,
            ));
            for (label, code, n) in [
                ("Langue audio", &s.audio, 1),
                ("Langue des sous-titres", &s.sub, 2),
            ] {
                let _ = write!(
                    out,
                    "<label class='setting-row {}'>{label}<select aria-label='{label}'>",
                    focus(n)
                );
                for key in crate::house::choices::LANGUAGES {
                    let name = if key == "auto" {
                        "Automatique"
                    } else {
                        dock_core::language_name(key)
                    };
                    let _ = write!(
                        out,
                        "<option {}>{}</option>",
                        if key == code { "selected" } else { "" },
                        super::escape(name)
                    );
                }
                out.push_str("</select></label>");
            }
            out.push_str(&choice(
                "Sous-titres",
                &["Automatiques", "Masqués", "Forcés", "Toujours"],
                ["auto", "off", "forced", "always"]
                    .iter()
                    .position(|v| *v == s.sub_mode)
                    .unwrap_or_default(),
                3,
            ));
            out.push_str(&checkbox(
                "Son numérique vers l’ampli (passthrough)",
                s.spdif,
                4,
            ));
            out.push_str("</section>");
        }
        "Audio et sous-titres" => {
            let _=write!(out,"<span class='captioned-key'><button class='sign-key'>{}</button><span class='key-caption'>Préférences de pistes du profil</span></span>",icon("audio"));
            out.push_str(&choice(
                "Son à l’ouverture (VLC)",
                &["Activé", "Muet"],
                s.muted as usize,
                0,
            ));
            out.push_str(&choice(
                "Sous-titres disponibles",
                &["Masqués", "Affichés"],
                (s.sub_mode != "off") as usize,
                3,
            ));
            out.push_str(&checkbox(
                "Son numérique vers l’ampli (passthrough)",
                s.spdif,
                4,
            ));
            out.push_str("<p class='secondary-text'>Pour un ampli ou une barre de son en HDMI qui décode le Dolby et le DTS. S’applique au prochain démarrage de Vibe Player. À couper si le son disparaît.</p>");
        }
        "Réseau" if selected.is_some_and(|n| n > 0) => {
            out.push_str("<section class='prefs-card'><h2>Profils réseau</h2><hr>");
            out.push_str(&choice(
                "Mémoire tampon VLC",
                &[
                    "500 ms",
                    "1 000 ms",
                    "1 500 ms",
                    "2 500 ms",
                    "4 000 ms",
                    "8 000 ms",
                ],
                crate::house::choices::CACHE
                    .iter()
                    .position(|v| *v == s.cache)
                    .unwrap_or(2),
                1,
            ));
            out.push_str(&checkbox("Relais VOD par plages • VLC ARM", s.relay, 2));
            out.push_str(&checkbox("Affiches et logos du fournisseur", s.visuals, 3));
            let _ = write!(
                out,
                "<button class='source-row {}'>{}Actualiser la source</button></section>",
                focus(4),
                icon("refresh")
            );
        }
        "Réseau" => {
            out.push_str("<section class='prefs-card'><h2>Profils réseau</h2><p>Durée accordée à chaque tentative de lecture.</p><hr>");
            out.push_str(&choice(
                "Délai d’ouverture",
                &[
                    "5 s", "10 s", "12 s", "15 s", "20 s", "30 s", "40 s", "60 s", "90 s",
                ],
                crate::quality::TIMEOUTS
                    .iter()
                    .position(|v| *v == s.timeout)
                    .unwrap_or(4),
                0,
            ));
            out.push_str("<p class='secondary-text'>Les connexions IPTV vont directement du navigateur au fournisseur. Les adresses HTTP et HTTPS sont acceptées. Le fournisseur doit autoriser les requêtes depuis Vibe Player.</p></section>");
            let _=write!(out,"<span class='captioned-key'><button class='sign-key'>{}</button><span class='key-caption'>Actualiser la source</span></span>",icon("refresh"));
        }
        "Diagnostic" => {
            out.push_str("<section class='prefs-card'><h2>Diagnostic</h2><p>Aucun identifiant ni aucune adresse n’est inscrit dans les diagnostics.</p><hr>");
            out.push_str(&checkbox(
                "Afficher les compteurs en lecture",
                s.diagnose,
                0,
            ));
            let _=write!(out,"<button class='source-row {}'>{}Réactiver VLC après un échec</button><button class='source-row {}'>{}Aide et crédits</button></section>",focus(1),icon("refresh"),focus(2),icon("file"));
        }
        "Profils" => {
            let _=write!(out,"<span class='captioned-key'><button class='sign-key accent'>{}</button><span class='key-caption'>Gérer les profils</span></span>",icon("folder"));
        }
        _ => return false,
    }
    true
}

// Keep the accessibility text and remote index in the button. The symbol is
// decorative, using the same four groups as the desktop settings column.
pub fn symbol(title: &str) -> (&'static str, String) {
    let tint = match title {
        "Sources" => "mint",
        "Apparence" | "Graphismes" | "Dock" | "Télécommande" => "violet",
        "Vidéo" | "Réseau" | "Audio et sous-titres" => "cyan",
        _ => "blue",
    };
    let path = match title {
        "Sources" => "M7 2h10M5 5h14M5 8h14q2 0 2 2v10q0 2-2 2H5q-2 0-2-2V10q0-2 2-2Z",
        "Apparence" => "M12 3C0 3-2 21 13 21c7 0 1-4 3-6 2-2 6-1 6-5 0-4-5-7-10-7ZM7 10h.2M11 7h.2M16 8h.2M11 14a1.6 1.6 0 1 0 .1 0",
        "Graphismes" => "M12 2a10 10 0 1 1-.1 0ZM6 12h1m1-4 .7.7M12 6v1m0 7 5-6M17 12h1M11 14a1 1 0 1 0 2 0 1 1 0 0 0-2 0",
        "Dock" => "M4 4h16q2 0 2 2v12q0 2-2 2H4q-2 0-2-2V6q0-2 2-2ZM6 16h12",
        "Télécommande" => return (tint, icon("keyboard")),
        "Vidéo" => "M4 4h16q2 0 2 2v12q0 2-2 2H4q-2 0-2-2V6q0-2 2-2ZM10 9l5 3-5 3Z",
        "Réseau" => "M2 8q10-8 20 0M5 12q7-6 14 0M8.5 15.5q3.5-3 7 0M12 19h.1",
        "Audio et sous-titres" => return (tint, icon("audio")),
        "Bibliothèque" => "M2 4h5v17H2ZM7 7h5v14H7ZM2 9h5m0 8h5M13 4l5-1 4 17-5 1Z",
        "Diagnostic" => "M1 12h6l3-9 4 18 3-12 2 3h4",
        _ => "M12 3a4 4 0 1 1-.1 0ZM4 21q0-7 8-7t8 7Z",
    };
    (tint, format!("<i class='symbol' aria-hidden='true'><svg viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round'><path d='{path}'/></svg></i>"))
}
