//! Browser settings controls. Layout, labels and button ordering follow web/settings.mjs.
use super::*;

pub fn card(root: &Element, label: &str, caption: &str) -> HtmlElement {
    let panel = styled(root, "section", "prefs-card", "");
    append(&panel, "h2", &tr(label));
    append(&panel, "p", &tr(caption));
    append(&panel, "hr", "");
    panel
}
pub fn switch(root: &Element, id: &str, key: &str, name: &str, on: bool) {
    let label = styled(root, "label", "setting-row prefs-toggle", &tr(name));
    let el = with_id(&label, "input", id, "");
    el.set_class_name("prefs-switch");
    attr(&el, "type", "checkbox");
    attr(&el, "role", "switch");
    attr(&el, "data-pref", key);
    input(id).set_checked(on)
}
pub fn seconds(root: &Element, key: &str, label: &str, seconds: &[u32], value: u32) {
    let labels: Vec<_> = seconds
        .iter()
        .map(|n| (n.to_string(), format!("{n} s")))
        .collect();
    let options: Vec<_> = labels
        .iter()
        .map(|(n, name)| (n.as_str(), name.as_str()))
        .collect();
    choice(root, key, label, &options, &value.to_string());
}
pub fn choice(root: &Element, key: &str, name: &str, items: &[(&str, &str)], value: &str) {
    let field = styled(root, "fieldset", "prefs-choice", "");
    append(&field, "legend", &tr(name));
    for (id, label) in items {
        let b = button(&field, &format!("pref-{key}-{id}"), label);
        attr(&b, "aria-label", &format!("{} · {}", tr(name), tr(label)));
        pressed(&b.id(), *id == value)
    }
}
const PROFILES: [(&str, &str); 5] = [
    ("apple-touch", "Siri Remote tactile"),
    ("apple-clickpad", "Siri Remote clickpad"),
    ("android-basic", "Android · touches simples"),
    ("multimedia", "Télécommande multimédia"),
    ("keyboard", "Clavier"),
];
const ZOOM: [(&str, &str); 5] = [
    ("off", "Aucune"),
    ("light", "Légère"),
    ("normal", "Normale"),
    ("strong", "Forte"),
    ("maximum", "Maximale"),
];
const LOOK: [(&str, &str); 3] = [("ring", "Contour"), ("halo", "Halo"), ("lift", "Soulevé")];
impl App {
    pub fn graphics_panel(&self, root: &Element, p: &Appearance) {
        let pane=card(root,"Qualité graphique","Comme dans un jeu : un préréglage règle d’un coup le verre, les mouvements, le repère du panneau actif, les fonds et l’aperçu des chaînes. Automatique suit l’appareil.");
        let choices = styled(&pane, "div", "quality-presets", "");
        let defaults = Appearance::default();
        let best = device::name(&defaults);
        let fluid = device::name(p) == "fluid";
        let manual = !fluid && (!p.glass || self.me().preferences.reduce_motion);
        for (key,name,sign,note) in [
            ("auto","Automatique","wand","Suit l’appareil : %@ sur celui-ci."),
            ("fluid","Fluide","bolt","Ni verre, ni mouvement, ni reflet : le plus léger. Les fonds et l’aperçu des chaînes restent."),
            ("balanced","Équilibré","dial","Tout, sauf le reflet qui traverse un panneau quand la télécommande y entre."),
            ("quality","Qualité","sparkle","Tout : verre, mouvements et inclinaison de la sélection, reflet du panneau, fonds et aperçus."),
        ]{
            let b=button(&choices,&format!("pref-graphics-{key}"),"");b.set_class_name("quality-preset");
            attr(&b,"data-quality-choice",key);attr(&b,"aria-label",&format!("{} · {}",tr("Qualité graphique"),tr(name)));
            pressed(&b.id(),!manual && key==p.graphics);
            icon(&b,sign);append(&b,"strong",&tr(name));
            let auto=match best{"balanced"=>"Équilibré","fluid"=>"Fluide",_=>"Qualité"};
            append(&b,"small",&tr(note).replace("%@",&tr(auto)));
            if key==best{styled(&b,"span","quality-badge",&tr("CONSEILLÉ"));}
        }
        styled(
            &pane,
            "p",
            "secondary-text",
            &tr("Personnalisé : les réglages plus bas ne suivent aucun préréglage."),
        )
        .set_hidden(!manual);
        let pane = card(
            root,
            "Réglages détaillés",
            "Chacun se change à part ; en changer un quitte Automatique.",
        );
        switch(
            &pane,
            "opt-glass",
            "glass",
            "Liquid Glass",
            p.glass && !fluid,
        );
        switch(
            &pane,
            "opt-movement",
            "motion",
            "Mouvements de la sélection",
            !self.me().preferences.reduce_motion && !fluid,
        );
        let pane = card(
            root,
            "Aperçu des chaînes TV",
            "La chaîne sélectionnée s’anime dans son écran après un délai.",
        );
        switch(
            &pane,
            "opt-preview",
            "preview",
            "Aperçu TV automatique",
            p.delay > 0,
        );
        choice(
            &pane,
            "delay",
            "Délai avant l’aperçu TV",
            &[("1", "1 s"), ("3", "3 s"), ("5", "5 s"), ("10", "10 s")],
            &p.preview_delay().to_string(),
        );
    }
    pub fn dock_panel(&self, root: &Element, p: &Appearance) {
        let pane=card(root,"Emplacement","Sous la colonne de navigation, le dock est compact. En bas ou en haut, il garde une bande pour lui. À gauche et à droite, il devient une colonne. Sur l’accueil, il se tient en bas, en grand.");
        switch(
            &pane,
            "opt-dock",
            "dock",
            "Afficher le dock sur les écrans",
            p.dock_visible,
        );
        append(&pane,"p",&tr("L’accueil garde son dock pour aller partout. Quand le dock est masqué, Retour et Accueil sont en haut de la colonne."));
        let positions = styled(&pane, "fieldset", "dock-positions", "");
        attr(&positions, "aria-label", &tr("Emplacement du dock"));
        if !p.dock_visible {
            attr(&positions, "disabled", "")
        }
        for (key, side, name) in [
            ("bottom", "bottom", "En bas"),
            ("top", "top", "En haut"),
            ("left", "leading", "À gauche"),
            ("right", "trailing", "À droite"),
        ] {
            let b = button(&positions, &format!("pref-position-{key}"), "");
            attr(&b, "data-position", side);
            attr(&b, "aria-label", &format!("Dock · {}", tr(name)));
            pressed(&b.id(), key == p.position);
            styled(&b, "span", "position-screen", "");
            append(&b, "span", &tr(name));
        }
        let pane=card(root,"Loupe et sélection","L’icône sous la télécommande, le clavier ou le pointeur grandit, et ses voisines un peu moins.");
        choice(
            &pane,
            "zoom",
            "Agrandissement",
            &ZOOM,
            if p.zoom == "large" { "strong" } else { &p.zoom },
        );
        choice(&pane, "look", "Icône sélectionnée", &LOOK, &p.look);
        let order = card(
            root,
            "Icônes",
            "Glissez une icône dans le dock pour la déplacer, ou utilisez les flèches.",
        );
        let stack = append(&order, "div", "");
        for (n, item) in p.order.iter().enumerate() {
            let Some(i) = MODES.iter().position(|k| k == item) else {
                continue;
            };
            let (room, name, sign_name) = screen::ROOMS[i];
            let line = styled(&stack, "div", "setting-row", "");
            let label = styled(&line, "span", "order-label", "");
            attr(&label, "data-room", room);
            icon(&label, sign_name);
            let name = p.labels.get(item).cloned().unwrap_or_else(|| tr(name));
            let _ = label.append_child(&doc().create_text_node(&name));
            let controls = styled(&line, "div", "inline", "");
            for (key, word, disable) in [
                ("up", "Avancer", n == 0),
                ("down", "Reculer", n + 1 == p.order.len()),
            ] {
                let b = sign(
                    &controls,
                    &format!("dock-{key}-{n}"),
                    key,
                    &format!("{} {name}", tr(word)),
                );
                attr(&b, "data-id", room);
                if disable {
                    attr(&b, "disabled", "")
                }
            }
        }
        let reset = styled(&order, "span", "captioned-key", "");
        sign(&reset, "pref-reset-dock", "restart", "Dock par défaut");
        attr(
            &styled(&reset, "span", "key-caption", &tr("Dock par défaut")),
            "aria-hidden",
            "true",
        );
        let pane=card(root,"Raccourcis et dossiers","Ajoutez une chaîne, un film ou une série depuis « Favoris, listes et dock ». Un dossier regroupe plusieurs titres sous une seule icône.");
        switch(
            &pane,
            "opt-recent",
            "dockResume",
            "Afficher la vidéo en cours",
            p.show_recent,
        );
        choice(
            &pane,
            "count",
            "Derniers titres regardés",
            &[
                ("0", "Aucun"),
                ("3", "3"),
                ("5", "5"),
                ("8", "8"),
                ("12", "12"),
            ],
            &p.recent_count.to_string(),
        );
        let form = styled(&pane, "div", "inline folder-form", "");
        let input = with_id(&form, "input", "dock-folder", "");
        for label in ["placeholder", "aria-label"] {
            attr(&input, label, &tr("Nom du dossier"))
        }
        attr(&input, "maxlength", "40");
        sign(&form, "pref-folder-add", "plus", "Créer le dossier");
        if !self.me().portable_state.dock_sections.is_empty() {
            button(&pane, "lists", "Dossiers et raccourcis");
        }
    }
    pub fn remote_panel(&self, root: &Element, p: &Appearance) {
        let host = styled(root, "div", "remote-config", "");
        let pane = styled(&host, "section", "prefs-card", "");
        append(&pane, "h2", &tr("Profil de télécommande"));
        append(
            &pane,
            "p",
            &tr("Chaque profil conserve ses propres touches."),
        );
        let profiles = styled(&pane, "div", "remote-profiles", "");
        for (key, label) in PROFILES {
            let b = button(&profiles, &format!("pref-device-{key}"), label);
            attr(&b, "data-remote-profile", key);
            pressed(&b.id(), p.device == key)
        }
        append(&pane,"p",&tr("Seules les touches reçues par Dock Player peuvent être affectées. Les touches du système restent réservées."));
        append(&pane,"p",&tr("Dans ce menu, les flèches, OK et Retour restent disponibles pour corriger une affectation."));
        attr(&styled(&host, "p", "remote-status", ""), "role", "status");
        let keys = styled(&host, "section", "prefs-card remote-actions", "");
        append(&keys, "h2", &tr("Affectation des touches"));
        append(
            &keys,
            "p",
            &tr("Choisissez une action, puis appuyez sur la touche souhaitée."),
        );
        for (key, title) in events::ACTIONS {
            let row = styled(&keys, "div", "remote-action-row", "");
            let kbd = if key == "back" {
                format!(
                    "{} · {}",
                    remote::label("Escape"),
                    remote::label("BrowserBack")
                )
            } else {
                remote::label(remote::effective(p, key))
            };
            let b = button(&row, &format!("bind-{key}"), "");
            b.set_class_name("remote-binding");
            attr(&b, "data-remote-action", key);
            attr(
                &b,
                "aria-label",
                &format!("{} {} · {kbd}", tr("Affecter :"), tr(title)),
            );
            append(&b, "span", &tr(title));
            append(&b, "kbd", &kbd);
            if key == "back" {
                continue;
            }
            let clear = sign(&row, &format!("pref-clear-{key}"), "close", "Effacer");
            attr(
                &clear,
                "aria-label",
                &format!("{} {}", tr("Effacer la touche :"), tr(title)),
            );
        }
        button(&host, "reset-bindings", "Réinitialiser les touches");
        choice(
            root,
            "back",
            "Retour dans un écran",
            &[("screen", "Quitter l’écran"), ("bar", "Revenir au dock")],
            if p.back_dock { "bar" } else { "screen" },
        );
    }
    pub fn choose_control(&mut self, id: &str) -> bool {
        let Some((kind, value)) = id.strip_prefix("pref-").and_then(|s| s.split_once('-')) else {
            return false;
        };
        let admin = self.admin();
        let p = self.family.options();
        match kind {
            "frequency" if admin && matches!(value, "launch" | "1" | "3" | "manual") => {
                p.frequency = value.into()
            }
            "device" => p.device = value.into(),
            "step" => p.step = value.parse().unwrap_or(15),
            "timeout" => p.connection.timeout = value.parse().unwrap_or(20),
            "retention" => p.connection.live_minutes = value.parse().unwrap_or(15),
            "axis" => p.horizontal = value == "horizontal",
            "start" => p.wait_play = value == "off",
            "muted" => p.muted = value == "on",
            "captions" => p.subtitles = value.into(),
            "graphics" => self.family.me_mut().preferences.reduce_motion = device::apply(p, value),
            "position" => p.position = value.into(),
            "zoom" => p.zoom = value.into(),
            "look" => p.look = value.into(),
            "count" => p.recent_count = value.parse().unwrap_or(3),
            "back" => p.back_dock = value == "bar",
            "delay" => {
                p.preview_seconds = value.parse().unwrap_or(1);
                if p.delay != 0 {
                    p.delay = p.preview_seconds
                }
            }
            "reset" => {
                let default = Appearance::default();
                p.order = default.order;
                p.position = default.position;
                p.zoom = default.zoom;
                p.look = default.look;
                p.labels.clear();
            }
            "clear" => remote::clear_key(p, value),
            "folder" => {
                let name = val("dock-folder").trim().to_owned();
                if !model::name(&name) || name.chars().count() > 40 {
                    return true;
                }
                let mut profile = self.me().clone();
                profile.portable_state.dock_sections.push(List {
                    id: vault::uid(),
                    name,
                    ..Default::default()
                });
                if !profile.validate() {
                    return true;
                }
                *self.family.me_mut() = profile;
            }
            _ => return false,
        }
        self.save();
        self.apply_style();
        self.settings();
        if let Some(el) = doc().get_element_by_id(id) {
            let _ = el.unchecked_into::<HtmlElement>().focus();
        }
        true
    }
}
impl Appearance {
    pub fn preview_delay(&self) -> u32 {
        if self.delay > 0 {
            self.delay
        } else {
            self.preview_seconds.max(1)
        }
    }
}
