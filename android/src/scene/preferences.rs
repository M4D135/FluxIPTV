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
        "Dock" => {
            out.push_str("<section class='prefs-card'><h2>Emplacement</h2><p>Sous la colonne de navigation, le dock est compact. En bas ou en haut, il garde une bande pour lui. À gauche et à droite, il devient une colonne. Sur l’accueil, il se tient en bas, en grand.</p><hr>");
            out.push_str(&checkbox(
                "Afficher le dock sur les écrans",
                s.dock_visible,
                0,
            ));
            let _=write!(out,"<p>L’accueil garde son dock pour aller partout. Quand le dock est masqué, Retour et Accueil sont en haut de la colonne.</p><fieldset class='dock-positions {}' aria-label='Emplacement du dock' {}>",focus(1),if s.dock_visible{""}else{"disabled"});
            let position = match s.dock_side {
                1 => "leading",
                2 => "trailing",
                _ if s.dock_top => "top",
                _ => "bottom",
            };
            for (key, label) in [
                ("bottom", "En bas"),
                ("top", "En haut"),
                ("leading", "À gauche"),
                ("trailing", "À droite"),
            ] {
                let _=write!(out,"<button data-position='{key}' aria-pressed='{}'><span class='position-screen'></span><span>{label}</span></button>",position==key);
            }
            out.push_str("</fieldset></section><section class='prefs-card'><h2>Loupe et sélection</h2><p>L’icône sous la télécommande, le clavier ou le pointeur grandit, et ses voisines un peu moins.</p><hr>");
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
            out.push_str("</select></label><h2>Studio d’apparence</h2>");
            for (i, title, glyph) in [(1, "Fonds", "eye"), (2, "Thème", "grid")] {
                let _ = write!(
                    out,
                    "<button class='source-row {}'>{}{title}</button>",
                    focus(i),
                    icon(glyph)
                );
            }
            let _=write!(out,"<section class='prefs-card'><h2>Couleur de la sélection</h2><p>Le cadre de la chaîne, de la jaquette ou du bouton sélectionnés, sur tous les écrans.</p><hr><fieldset class='prefs-choice selection-colors {}' aria-label='Couleur de la sélection'>",focus(3));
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
                let _=write!(out,"<button aria-pressed='{}'><span class='selection-swatch' style='--selection:{c}'></span><span>{label} {}</span></button>",n==s.selection as usize,icon("check").replace("class='symbol'","class='symbol check'"));
            }
            out.push_str("</fieldset></section>");
            if selected.is_some_and(|n| n >= 4) {
                out.clear();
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
            out.push_str("<p class='secondary-text'>Pour un ampli ou une barre de son en HDMI qui décode le Dolby et le DTS. S’applique au prochain démarrage de Dock IPTV. À couper si le son disparaît.</p>");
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
            out.push_str("<p class='secondary-text'>Les connexions IPTV vont directement du navigateur au fournisseur. Les adresses HTTP et HTTPS sont acceptées. Le fournisseur doit autoriser les requêtes depuis Dock IPTV.</p></section>");
            let _=write!(out,"<span class='captioned-key'><button class='sign-key'>{}</button><span class='key-caption'>Actualiser la source</span></span>",icon("refresh"));
        }
        "Profils" => {
            let _=write!(out,"<span class='captioned-key'><button class='sign-key accent'>{}</button><span class='key-caption'>Gérer les profils</span></span>",icon("folder"));
        }
        _ => return false,
    }
    true
}
