//! Playback settings stay above the current player. The focused column and
//! section are local to the overlay, the preferences belong to the profile.
use super::*;

const TABS: [usize; 7] = [1, 2, 5, 6, 7, 8, 9];
const VIDEO: usize = 2;
const CYAN: u32 = 0x54defa;
fn enabled(value: bool) -> &'static str {
    if value {
        "Oui"
    } else {
        "Non"
    }
}
impl Controls {
    pub(super) fn open_settings(&mut self) {
        self.mode = 3;
        self.section = VIDEO;
        self.at = 0;
        self.column = 0;
    }
}

impl Tv {
    fn playback_options(&self) -> Vec<(isize, String)> {
        let p = self.player.as_ref().unwrap();
        let data = &self.library.data;
        let s = &self.library.settings;
        let section = TABS[self.cinema.controls.section];
        let sync = if self.item().kind == Kind::Live {
            "Différé et retour au direct"
        } else {
            "Recaler l’image et le son"
        };
        match section {
            1 => vec![
                (
                    10,
                    format!(
                        "Couleur du focus    ·    {}",
                        settings::COLORS[s.color % 8].0
                    ),
                ),
                (
                    236,
                    format!(
                        "Style de sélection    ·    {}",
                        ["Contour", "Halo", "Soulevé"][s.focus % 3]
                    ),
                ),
                (
                    244,
                    format!("Dock Liquid Glass    ·    {}", enabled(s.liquid_glass)),
                ),
                (235, format!("Loupe du dock    ·    {}/5", s.loupe % 5 + 1)),
            ],
            2 => vec![
                (
                    62,
                    format!("Image vive VLC    ·    {}", enabled(data.enhance)),
                ),
                (
                    213,
                    format!("Adapter au contenu    ·    {}", enabled(s.display_match)),
                ),
                (
                    206,
                    format!(
                        "Aperçus TV    ·    {}",
                        ["Automatique", "Actif", "Inactif"][s.preview % 3]
                    ),
                ),
                (
                    207,
                    format!(
                        "Délai de l’aperçu    ·    {} s",
                        [1, 2, 4, 8][s.preview_delay % 4]
                    ),
                ),
            ],
            5 => vec![
                (7, "Minuterie".into()),
                (
                    11,
                    format!("Passer à {}", if p.vlc { "Apple AVPlayer" } else { "VLC" }),
                ),
                (
                    53,
                    format!(
                        "Lecteur par défaut    ·    {}",
                        ENGINES[self.library.engine % 3]
                    ),
                ),
                (
                    211,
                    format!("Décodage matériel VLC    ·    {}", enabled(s.hardware)),
                ),
                (210, format!("Saut de lecture    ·    {} s", s.skip)),
                (
                    57,
                    format!("Enchaîner les épisodes    ·    {}", enabled(s.autoplay)),
                ),
                (6, sync.into()),
            ],
            6 => vec![
                (
                    220,
                    format!(
                        "Profil    ·    {}",
                        ["Zapping rapide", "Équilibré", "Connexion instable"][s.profile % 3]
                    ),
                ),
                (221, format!("Cache    ·    {} ms", s.cache)),
                (222, format!("Délai de connexion    ·    {} s", s.timeout)),
                (223, format!("Détection de blocage    ·    {} s", s.stall)),
                (224, format!("Tentatives    ·    {}", s.retries)),
                (
                    226,
                    format!(
                        "Reconnecter le direct    ·    {}",
                        enabled(s.reconnect_live)
                    ),
                ),
                (
                    227,
                    format!("Reconnecter la vidéo    ·    {}", enabled(s.reconnect_vod)),
                ),
                (
                    229,
                    format!(
                        "Différé du direct    ·    {}",
                        if s.unlimited_live {
                            "Selon disponibilité"
                        } else {
                            "15 minutes"
                        }
                    ),
                ),
            ],
            7 => vec![
                (1, "Choisir les pistes de ce titre".into()),
                (
                    63,
                    format!("Son VLC  − 50 ms    ·    {:+} ms", data.delay_ms),
                ),
                (64, "Son VLC  + 50 ms".into()),
                (
                    214,
                    format!("Langue audio    ·    {}", settings::LANGS[s.audio % 10]),
                ),
                (
                    215,
                    format!(
                        "Sous-titres    ·    {}",
                        if s.captions {
                            settings::LANGS[s.subtitles % 10]
                        } else {
                            "Désactivés"
                        }
                    ),
                ),
                (
                    216,
                    format!("Mémoriser les pistes    ·    {}", enabled(s.remember)),
                ),
            ],
            8 => vec![
                (
                    12,
                    if data.favorites.contains(&self.catalog_key()) {
                        "Retirer des favoris".into()
                    } else {
                        "Ajouter aux favoris".into()
                    },
                ),
                (204, format!("Historique    ·    {}", enabled(s.history))),
                (
                    208,
                    format!(
                        "Titres récents dans le dock    ·    {}",
                        enabled(s.show_recent)
                    ),
                ),
                (
                    57,
                    format!("Enchaîner les épisodes    ·    {}", enabled(s.autoplay)),
                ),
            ],
            _ => vec![
                (6, sync.into()),
                (
                    11,
                    format!("Passer à {}", if p.vlc { "Apple AVPlayer" } else { "VLC" }),
                ),
                (0, "Retour aux commandes".into()),
            ],
        }
    }

    pub(super) fn draw_playback_settings(&self) {
        let hud = &self.cinema.controls;
        let p = self.player.as_ref().unwrap();
        let c = p.tray;
        let color = settings::COLORS[self.library.settings.color % 8].1;
        panel(c, rect(0., 0., 1920., 1080.), 0, 0.44, 0.);
        let menu = glass(
            c,
            rect(196., 108., 327., 884.),
            0x151217,
            0.81,
            31.,
            !is_hd(),
        );
        stroke(menu, INK, 0.12, 1.);
        label(
            menu,
            rect(21., 10., 245., 42.),
            "RÉGLAGES",
            21.,
            0.50,
            desktop::GOLD,
        );
        let back = panel(menu, rect(275., 13., 38., 38.), INK, 0.14, 19.);
        image(back, rect(10., 10., 18., 18.), symbol("xmark", INK), true);
        for (i, &section) in TABS.iter().enumerate() {
            let (name, icon, _) = settings::SECTIONS[section];
            let y = 75. + i as f64 * 56. + if i >= 5 { 4. } else { 0. };
            let selected = hud.section == i;
            let tint = if i < 2 { 0xccbafa } else { CYAN };
            let b = panel(
                menu,
                rect(21., y, 286., 46.),
                tint,
                if selected { 0.17 } else { 0. },
                11.,
            );
            if selected {
                if hud.column == 0 {
                    stroke(b, color, 1., 4.);
                }
                image(
                    b,
                    rect(260., 13., 15., 20.),
                    symbol("chevron.right", tint),
                    true,
                );
            }
            panel(b, rect(6., 8., 31., 31.), tint, 0.16, 8.);
            image(b, rect(11., 13., 21., 21.), symbol(icon, tint), true);
            lines(
                b,
                rect(47., 0., 209., 46.),
                name,
                19.,
                if selected { 0.55 } else { 0.10 },
                INK,
                1,
            );
        }
        label(
            menu,
            rect(26., 839., 282., 32.),
            &format!("Dock IPTV Rust  {}", env!("CARGO_PKG_VERSION")),
            17.,
            0.07,
            MUTE,
        );
        let main = glass(
            c,
            rect(551., 108., 1173., 884.),
            0x151117,
            0.81,
            33.,
            !is_hd(),
        );
        stroke(main, INK, 0.19, 1.5);
        let (title, icon, hint) = settings::SECTIONS[TABS[hud.section]];
        gradient(
            main,
            rect(0., 0., 1173., 122.),
            &[(CYAN, 0.14), (CYAN, 0.)],
            true,
        );
        let mark = panel(main, rect(35., 34., 68., 68.), CYAN, 0.14, 16.);
        stroke(mark, CYAN, 0.53, 1.);
        image(mark, rect(17., 17., 34., 34.), symbol(icon, CYAN), true);
        label(main, rect(121., 24., 1000., 53.), title, 41., 0.55, INK);
        lines(main, rect(121., 77., 1000., 34.), hint, 21., 0.13, INK, 1);
        panel(main, rect(0., 121., 1173., 1.), INK, 0.18, 0.);
        let card = panel(main, rect(35., 136., 1103., 730.), 0, 0.32, 25.);
        stroke(card, INK, 0.14, 1.);
        let details = if hud.section == VIDEO {
            if let Some(end) = self.cinema.timer.deadline {
                format!("Arrêt dans {}", duration((end - now()).max(0) as u64))
            } else if let Some(n) = self.cinema.timer.remaining {
                format!("Arrêt après {n} épisode(s)")
            } else {
                "La durée continue en pause. L’arrêt par épisodes suit la série en cours.".into()
            }
        } else if hud.section == 6 {
            format!("{}     ·     {} images affichées par VLC     ·     {} perdues     ·     {} recalages",if p.vlc{"VLC"}else{"AVPlayer"},p.shown,p.lost,p.corrections)
        } else {
            "Les choix du lecteur et du réseau s’appliquent à l’ouverture suivante.".into()
        };
        let options = self.playback_options();
        let video = hud.section == VIDEO;
        for (i, (_, text)) in options.iter().enumerate() {
            let y = if !video {
                81. + i as f64 * 76.
            } else if i == 0 {
                13.
            } else {
                271. + (i - 1) as f64 * 71.
            };
            let selected = hud.column == 1 && hud.at == i;
            let b = panel(
                card,
                rect(17., y, 1069., 60.),
                if selected { CYAN } else { INK },
                if selected {
                    0.16
                } else if video && i == 0 {
                    0.
                } else {
                    0.055
                },
                15.,
            );
            if selected {
                stroke(b, color, 1., 4.);
            }
            let heading = i == 0 && video;
            lines(
                b,
                rect(9., 0., 1028., 60.),
                text,
                if heading { 30. } else { 23. },
                if heading { 0.52 } else { 0.2 },
                INK,
                1,
            );
        }
        lines(
            card,
            rect(25., if video { 60. } else { 18. }, 1053., 44.),
            &details,
            21.,
            0.1,
            MUTE,
            1,
        );
        if video {
            panel(card, rect(25., 108., 1053., 1.), INK, 0.17, 0.);
            let mut x = 25.;
            for minutes in sleep::MINUTES {
                let w = if minutes < 10 {
                    78.
                } else if minutes < 100 {
                    91.
                } else {
                    104.
                };
                let chip = panel(card, rect(x, 128., w, 47.), INK, 0.09, 23.5);
                stroke(chip, INK, 0.16, 1.);
                center(lines(
                    chip,
                    rect(0., 0., w, 47.),
                    &format!("{minutes} min"),
                    19.,
                    0.16,
                    INK,
                    1,
                ));
                x += w + 10.;
            }
            label(
                card,
                rect(26., 203., 1038., 49.),
                "Lecture et décodage",
                30.,
                0.52,
                INK,
            );
        }
    }
    pub(super) fn playback_setting_key(&mut self, key: isize) {
        let live = self.item().kind == Kind::Live;
        let choices = self.playback_options();
        let hud = &mut self.cinema.controls;
        if hud.column == 0 {
            match key {
                0 => hud.section = (hud.section + 6) % 7,
                1 => hud.section = (hud.section + 1) % 7,
                3 | 4 => hud.column = 1,
                2 => return self.controls_open(),
                _ => {}
            }
            hud.at = 0;
        } else {
            match key {
                0 => hud.at = (hud.at + choices.len() - 1) % choices.len(),
                1 => hud.at = (hud.at + 1) % choices.len(),
                2 => hud.column = 0,
                4 => {
                    let p = self.player.as_mut().unwrap();
                    match choices[hud.at].0 {
                        1 => {
                            hud.mode = 2;
                            hud.column = 0;
                            hud.at = 0;
                        }
                        6 if live => {
                            hud.mode = 4;
                            hud.at = 1;
                        }
                        6 => p.sync(),
                        7 => {
                            hud.mode = 5;
                            hud.at = 4;
                            hud.episodes = self.cinema.timer.remaining.unwrap_or(1);
                        }
                        10 => {
                            let s = &mut self.library.settings;
                            s.color = (s.color + 1) % 8;
                        }
                        11 => return self.switch_engine(),
                        12 => {
                            let key = self.catalog_key();
                            self.library.data.favorite(&key);
                        }
                        53 => self.library.engine = (self.library.engine + 1) % 3,
                        57 => self.library.settings.autoplay = !self.library.settings.autoplay,
                        62 => {
                            self.library.data.enhance = !self.library.data.enhance;
                            p.set_vivid(self.library.data.enhance);
                        }
                        tag @ (63 | 64) => {
                            let d = self
                                .library
                                .data
                                .delay_ms
                                .saturating_add(if tag == 63 { -50 } else { 50 })
                                .clamp(-3000, 3000);
                            self.library.data.delay_ms = d;
                            p.delay(d);
                        }
                        tag @ 200..=268 => {
                            self.setting(tag);
                            self.player.as_mut().unwrap().skip = self.library.settings.skip;
                        }
                        _ => return self.controls_open(),
                    }
                    self.persist();
                }
                _ => {}
            }
        }
        self.draw_controls();
    }
}
