use super::*;
use presentation::{SCENES, SPACE_NAMES};
pub const LANGS: [&str; 10] = [
    "Automatique",
    "Français",
    "Anglais",
    "Allemand",
    "Espagnol",
    "Italien",
    "Portugais",
    "Néerlandais",
    "Arabe",
    "Japonais",
];
pub const CODES: [&str; 10] = ["", "fr", "en", "de", "es", "it", "pt", "nl", "ar", "ja"];
pub fn version_label() -> String {
    let bundle = o!(class("NSBundle"), "mainBundle");
    let build =
        rust_string(o!(bundle,"objectForInfoDictionaryKey:",Obj=>string("CFBundleVersion")));
    format!("Dock Player {} · build {build}", env!("CARGO_PKG_VERSION"))
}

fn state(on: bool) -> &'static str {
    if on {
        "Oui"
    } else {
        "Non"
    }
}
impl Tv {
    pub fn settings(&mut self) {
        if self.desk.screen == Panel::Settings {
            return self.section_header();
        }
        if self.desk.screen == Panel::Studio && !self.desk.studio.advanced {
            return self.studio();
        }
        let s = &self.library.settings;
        let space = self.desk.theme_space % 7;
        let title = self.theme().0;
        let date = SCENES[space];
        let index = s
            .custom_backdrops
            .get(&space)
            .copied()
            .unwrap_or(s.backdrop)
            % (date.len() + 1);
        let desc = if index == date.len() {
            "Uni".to_string()
        } else {
            format!("{} / {}", index + 1, date.len())
        };
        let items: Vec<(isize, String)> = match self.desk.screen {
            Panel::Playback => vec![
                (
                    53,
                    format!("Lecteur   ·   {}", ENGINES[self.library.engine % 3]),
                ),
                (
                    57,
                    format!("Enchaîner les épisodes   ·   {}", state(s.autoplay)),
                ),
                (
                    62,
                    format!(
                        "Améliorer l’image   ·   {}",
                        state(self.library.data.enhance)
                    ),
                ),
                (210, format!("Saut de lecture   ·   {} s", s.skip)),
                (
                    63,
                    format!(
                        "− 50 ms    ·    Son VLC {:+} ms",
                        self.library.data.delay_ms
                    ),
                ),
                (64, "+ 50 ms".into()),
                (65, "Réinitialiser le son et l’image".into()),
                (
                    211,
                    format!("Décodage matériel VLC   ·   {}", state(s.hardware)),
                ),
                (
                    212,
                    format!("Attente adaptative Apple   ·   {}", state(s.native_wait)),
                ),
                (
                    213,
                    format!("Adapter au contenu   ·   {}", state(s.display_match)),
                ),
                (214, format!("Audio   ·   {}", LANGS[s.audio % LANGS.len()])),
                (
                    215,
                    format!(
                        "Sous-titres   ·   {}",
                        if s.captions {
                            LANGS[s.subtitles % LANGS.len()]
                        } else {
                            "Désactivés"
                        }
                    ),
                ),
                (
                    216,
                    format!("Mémoriser les pistes   ·   {}", state(s.remember)),
                ),
                (217, "Oublier les choix de pistes".into()),
            ],
            Panel::Network => vec![
                (
                    220,
                    format!(
                        "Réseau   ·   {}",
                        ["Zapping rapide", "Équilibré", "Connexion instable"][s.profile % 3]
                    ),
                ),
                (221, format!("Cache   ·   {} ms", s.cache)),
                (222, format!("Délai de connexion   ·   {} s", s.timeout)),
                (223, format!("Détection de blocage   ·   {} s", s.stall)),
                (224, format!("Tentatives   ·   {}", s.retries)),
                (
                    225,
                    format!(
                        "Débit Apple   ·   {}",
                        if s.bitrate == 0 {
                            "Automatique".into()
                        } else {
                            format!("{} Mb/s", s.bitrate)
                        }
                    ),
                ),
                (
                    226,
                    format!("Reconnecter le direct   ·   {}", state(s.reconnect_live)),
                ),
                (
                    227,
                    format!("Reconnecter la vidéo   ·   {}", state(s.reconnect_vod)),
                ),
                (
                    228,
                    format!(
                        "Direct Xtream   ·   {}",
                        ["Source", "HLS", "MPEG-TS"][s.live_format % 3]
                    ),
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
            Panel::Studio => vec![
                (230, format!("Écran   ·   {}", SPACE_NAMES[space])),
                (231, format!("Thème   ·   {title}")),
                (232, format!("Fond   ·   {desc}")),
                (233, "Appliquer le thème partout".into()),
                (
                    234,
                    format!(
                        "Dock   ·   {}",
                        ["En bas", "En haut", "À gauche", "À droite", "Masqué"][s.edge % 5]
                    ),
                ),
                (
                    235,
                    format!(
                        "Loupe   ·   {}",
                        ["Aucune", "Légère", "Normale", "Forte", "Maximale"][s.loupe % 5]
                    ),
                ),
                (
                    236,
                    format!(
                        "Sélection   ·   {}",
                        ["Contour", "Halo", "Soulevé"][s.focus % 3]
                    ),
                ),
                (
                    237,
                    format!(
                        "Habillage   ·   {}",
                        ["Dock et fenêtres", "Dock seulement", "Fenêtres"][s.skin_scope % 3]
                    ),
                ),
                (
                    238,
                    format!(
                        "Défilement   ·   {}",
                        ["Vertical", "Horizontal"][s.layout % 2]
                    ),
                ),
                (
                    239,
                    format!(
                        "Espacement   ·   {}",
                        ["Compact", "Normal", "Large"][s.spacing % 3]
                    ),
                ),
                (
                    240,
                    format!("Marges de l’écran   ·   {} %", s.overscan % 4 * 2),
                ),
                (241, "Ordre des destinations".into()),
                (242, "Réinitialiser cet écran".into()),
                (
                    243,
                    format!("Volet gauche   ·   {}", state(!s.hide_sidebar)),
                ),
            ],
            Panel::Remote => vec![
                (
                    250,
                    format!(
                        "Mode   ·   {}",
                        if s.pointer { "Souris" } else { "Classique" }
                    ),
                ),
                (
                    251,
                    format!(
                        "Vitesse   ·   {}",
                        ["Lente", "Normale", "Rapide"][s.pointer_speed % 3]
                    ),
                ),
                (
                    252,
                    format!(
                        "Taille   ·   {}",
                        ["Petite", "Moyenne", "Grande"][s.pointer_size % 3]
                    ),
                ),
                (
                    253,
                    format!(
                        "Pointeur   ·   {}",
                        if s.pointer_circle { "Rond" } else { "Flèche" }
                    ),
                ),
                (
                    254,
                    format!("Maintenir Lecture/Pause   ·   {}", state(s.toggle_mouse)),
                ),
                (
                    255,
                    format!(
                        "Lecture/Pause   ·   {}",
                        [
                            "Changer de zone",
                            "Accueil",
                            "Recherche",
                            "Favoris",
                            "Guide TV",
                            "Réglages"
                        ][s.play_key % 6]
                    ),
                ),
                (209, format!("Retour direct   ·   {}", state(s.back_direct))),
            ],
            Panel::Reorder => {
                let mut v = vec![];
                for (i, tag) in s.order.iter().enumerate() {
                    v.push((
                        260 + i as isize,
                        format!("{}    ·    {}", i + 1, presentation::destination(*tag).0),
                    ))
                }
                v.extend([
                    (266, "‹ Déplacer avant".into()),
                    (267, "Déplacer après ›".into()),
                    (268, "Ordre initial".into()),
                ]);
                v
            }
            _ => return,
        };
        for (n, (tag, title)) in items.into_iter().enumerate() {
            let active = self.desk.screen == Panel::Reorder && n == self.desk.reorder;
            self.card(
                rect(
                    91. + (n % 2) as f64 * 873.,
                    193. + (n / 2) as f64 * 99.,
                    839.,
                    74.,
                ),
                &title,
                tag,
                active,
            );
        }
        let foot=match self.desk.screen{
            Panel::Network=>"Le cache est augmenté après des coupures répétées et revient à sa valeur au bout de dix minutes.",
            Panel::Remote=>"Maintenez OK sur une vignette pour la ranger. Sur une icône du dock, maintenez OK pour la déplacer.",
            Panel::Studio=>"Chaque écran conserve son décor. Les changements de thème sont appliqués immédiatement.",
            Panel::Playback=>"Les réglages du décodeur s’appliquent à l’ouverture suivante. L’Apple TV HD surveille la vidéo à la demande.",
            Panel::Reorder=>"Choisissez une destination puis déplacez-la. Les six destinations restent toujours accessibles.",
            _=>"Dock Player pour Apple TV    ·    VLC par VideoLAN    ·    LGPL 2.1    ·    videolan.org",
        };
        lines(
            self.canvas,
            rect(97., 932., 1703., 56.),
            foot,
            25.,
            0.06,
            MUTE,
            2,
        );
    }
    pub fn setting(&mut self, tag: isize) {
        let current_theme = self.theme().0;
        let s = &mut self.library.current.settings;
        let rotate = |value: &mut u32, values: &[u32]| {
            *value = values[values
                .iter()
                .position(|v| v == value)
                .map_or(0, |i| (i + 1) % values.len())]
        };
        let space = self.desk.theme_space % 7;
        match tag {
            200 => return self.go(Panel::Playback, 53),
            201 => return self.go(Panel::Network, 220),
            202 => {
                self.desk.studio = Default::default();
                self.desk.theme_space = 6;
                return self.go(Panel::Studio, 2000);
            }
            203 => return self.go(Panel::Remote, 250),
            204 => s.history = !s.history,
            205 => return self.confirm(205),
            206 => s.preview = (s.preview + 1) % 3,
            207 => s.preview_delay = (s.preview_delay + 1) % 4,
            208 => s.show_recent = !s.show_recent,
            209 => s.back_direct = !s.back_direct,
            210 => rotate(&mut s.skip, &[5, 10, 15, 30, 60, 120]),
            211 => s.hardware = !s.hardware,
            212 => s.native_wait = !s.native_wait,
            213 => s.display_match = !s.display_match,
            214 => s.audio = (s.audio + 1) % LANGS.len(),
            215 => {
                if !s.captions {
                    s.captions = true;
                    s.subtitles = 0;
                } else {
                    s.subtitles = (s.subtitles + 1) % LANGS.len();
                    s.captions = s.subtitles > 0
                }
            }
            216 => s.remember = !s.remember,
            217 => {
                self.library.tracks.clear();
                self.library.track_memory = Default::default();
            }
            220 => s.preset((s.profile + 1) % 3),
            221 => rotate(
                &mut s.cache,
                &[250, 500, 700, 1500, 3000, 5000, 8000, 12000, 15000],
            ),
            222 => rotate(&mut s.timeout, &[5, 10, 12, 20, 30, 40, 60, 90]),
            223 => rotate(&mut s.stall, &[5, 10, 12, 20, 30, 40, 60, 90]),
            224 => s.retries = (s.retries + 1) % 6,
            225 => rotate(&mut s.bitrate, &[0, 2, 5, 10, 15, 25, 40, 60, 100]),
            226 => s.reconnect_live = !s.reconnect_live,
            227 => s.reconnect_vod = !s.reconnect_vod,
            228 => s.live_format = (s.live_format + 1) % 3,
            229 => s.unlimited_live = !s.unlimited_live,
            230 => self.desk.theme_space = (space + 1) % 7,
            231 => {
                let old = s.custom_themes.get(&space).copied().unwrap_or(s.theme);
                s.custom_themes.insert(space, (old + 1) % THEMES.len());
            }
            232 => {
                let old = s
                    .custom_backdrops
                    .get(&space)
                    .copied()
                    .unwrap_or(s.backdrop);
                s.custom_backdrops
                    .insert(space, (old + 1) % (SCENES[space].len() + 1));
                s.slides.remove(&space);
            }
            233 => {
                s.theme = THEMES
                    .iter()
                    .position(|v| v.0 == current_theme)
                    .unwrap_or(0);
                s.custom_themes.clear();
            }
            234 => s.edge = (s.edge + 1) % 5,
            235 => s.loupe = (s.loupe + 1) % 5,
            236 => s.focus = (s.focus + 1) % 3,
            237 => s.skin_scope = (s.skin_scope + 1) % 3,
            238 => s.layout = (s.layout + 1) % 2,
            239 => s.spacing = (s.spacing + 1) % 3,
            240 => s.overscan = (s.overscan + 1) % 4,
            241 => return self.go(Panel::Reorder, 260),
            242 => {
                s.custom_themes.remove(&space);
                s.custom_backdrops.remove(&space);
                s.slides.remove(&space);
            }
            243 => s.hide_sidebar = !s.hide_sidebar,
            245 => s.catalog_frequency = s.catalog_frequency.next(),
            246..=249 => {
                use catalog_cache::Frequency::*;
                s.catalog_frequency = [Launch, Daily, ThreeDays, Manual][(tag - 246) as usize];
            }
            250 => s.pointer = !s.pointer,
            251 => s.pointer_speed = (s.pointer_speed + 1) % 3,
            252 => s.pointer_size = (s.pointer_size + 1) % 3,
            253 => s.pointer_circle = !s.pointer_circle,
            254 => s.toggle_mouse = !s.toggle_mouse,
            255 => s.play_key = (s.play_key + 1) % 6,
            260..=265 => self.desk.reorder = (tag - 260) as usize,
            266 | 267 => {
                let from = self.desk.reorder;
                let dest = if tag == 266 {
                    from.saturating_sub(1)
                } else {
                    (from + 1).min(5)
                };
                s.order.swap(from, dest);
                self.desk.reorder = dest;
            }
            268 => s.order = DESTINATIONS.to_vec(),
            1800..=1801 => s.pointer = tag == 1801,
            1802..=1804 => s.pointer_speed = (tag - 1802) as usize,
            1805..=1807 => s.pointer_size = (tag - 1805) as usize,
            1808..=1809 => s.pointer_circle = tag == 1809,
            1810..=1811 => s.back_direct = tag == 1811,
            870..=874 => s.edge = (tag - 870) as usize,
            875..=879 => s.loupe = (tag - 875) as usize,
            880..=882 => s.focus = (tag - 880) as usize,
            890..=892 => s.preview = (tag - 890) as usize,
            893..=895 => s.spacing = (tag - 893) as usize,
            896..=897 => s.layout = (tag - 896) as usize,
            898..=899 => s.hide_sidebar = tag == 899,
            _ => return,
        }
        if self.player.is_none() {
            self.persist();
            self.draw(tag);
        }
    }
}

pub const SECTIONS: [(&str, &str, &str); 10] = [
    (
        "Sources",
        "rectangle.stack",
        "Vos abonnements et vos playlists.",
    ),
    (
        "Apparence",
        "paintpalette",
        "Langue, sélection, thème, fonds, couleurs et fiches.",
    ),
    (
        "Graphismes",
        "speedometer",
        "Affichage, aperçus et performances.",
    ),
    ("Dock", "dock.rectangle", "Position, loupe et raccourcis."),
    (
        "Télécommande",
        "appletvremote.gen3",
        "Sélection, pointeur et touches de la télécommande.",
    ),
    (
        "Vidéo",
        "play.rectangle",
        "Moteur de lecture et déplacements dans la vidéo.",
    ),
    ("Réseau", "wifi", "Cache et reprise après interruption."),
    (
        "Audio et sous-titres",
        "speaker.wave.2",
        "Langue préférée et synchronisation.",
    ),
    (
        "Bibliothèque",
        "books.vertical",
        "Profils, listes, favoris et historique.",
    ),
    (
        "Diagnostic",
        "waveform.path.ecg",
        "Informations sur le lecteur et ce catalogue.",
    ),
];
pub const COLORS: [(&str, u32); 8] = [
    ("Rouge", 0xff222a),
    ("Orange", 0xff9619),
    ("Jaune", 0xffde00),
    ("Vert", 0x34ee60),
    ("Bleu", 0x58abff),
    ("Violet", 0xbd7dff),
    ("Rose", 0xff6bac),
    ("Blanc", 0xffffff),
];
impl Tv {
    fn appearance_controls(&mut self, x: f64, w: f64) {
        let c = self.canvas;
        let s = &self.library.settings;
        let chosen = [
            s.skin_scope % 3,
            s.shade % 4,
            usize::from(s.artwork),
            s.layout % 2,
            s.spacing % 3,
            s.look as usize,
            usize::from(s.sleeve_names),
        ];
        let swatches = [
            (
                645.,
                "Le thème habille",
                &["Dock et fenêtres", "Dock seulement", "Fenêtres"][..],
                850,
            ),
            (
                1056.,
                "Assombrissement",
                &["Automatique", "Léger", "Moyen", "Fort"][..],
                853,
            ),
            (1237., "Afficher les jaquettes", &["Non", "Oui"][..], 857),
            (1331., "Défilement", &["Vertical", "Horizontal"][..], 859),
            (
                1425.,
                "Espacement des vignettes",
                &["Compact", "Normal", "Large"][..],
                861,
            ),
            (
                1519.,
                "Présentation du catalogue",
                &["Jaquettes", "Grandes jaquettes", "Cartes larges", "Liste"][..],
                864,
            ),
            (
                1613.,
                "Noms sous les jaquettes",
                &["Masqués", "Affichés"][..],
                868,
            ),
        ];
        for (y, h, title) in [
            (833., 140., "Fonds"),
            (996., 158., "Image du titre"),
            (1177., 536., "Fiches et jaquettes"),
            (1736., 124., "Apparence par défaut"),
        ] {
            let card = panel(c, rect(x, y, w, h), 0, 0.36, 26.);
            stroke(card, INK, 0.13, 1.);
            label(card, rect(23., 10., w - 46., 44.), title, 29., 0.42, INK);
        }
        for ((y, title, options, first), selected) in swatches.into_iter().zip(chosen) {
            let disabled = first == 853 && !self.library.settings.artwork;
            label(
                c,
                rect(x + 23., y, w - 46., 36.),
                title,
                21.,
                0.19,
                if disabled { MUTE } else { INK },
            );
            let dx = ((w - 46.) / options.len() as f64).min(264.);
            let mut left = x + 23.;
            for (i, key) in options.iter().enumerate() {
                let active = i == selected;
                let tag = first + i as isize;
                let area = rect(left, y + 38., dx - 11., 45.);
                let chip = if disabled {
                    panel(c, area, 0, 0., 0.)
                } else {
                    self.hit(area, tag, key)
                };
                let tint = if active { 0x3bcde5 } else { INK };
                stroke(
                    panel(
                        chip,
                        rect(0., 0., area.w, 45.),
                        tint,
                        if active { 0.37 } else { 0.08 },
                        22.,
                    ),
                    tint,
                    if active { 0.58 } else { 0.17 },
                    1.,
                );
                let translated = language::text(key);
                let caption = format!("{}{}", translated, if active { "   ✓" } else { "" });
                center(literal_lines(
                    chip,
                    rect(5., 0., area.w - 10., 45.),
                    &caption,
                    20.,
                    if active { 0.34 } else { 0.10 },
                    INK,
                    1,
                ));
                if disabled {
                    v!(chip,"setAlpha:",f64=>0.4);
                } else {
                    v!(chip,"setAccessibilityLabel:",Obj=>string(&format!("{} · {}",language::text(title),translated)));
                    if active {
                        v!(chip,"setAccessibilityTraits:",u64=>1|1<<3);
                    }
                }
                left += dx;
            }
        }
        for (y, tag, caption, icon) in [
            (
                895.,
                841,
                "Essayer en plein écran",
                "arrow.up.left.and.arrow.down.right",
            ),
            (1792., 842, "Apparence par défaut", "arrow.uturn.backward"),
        ] {
            let button = self.hit(rect(x + 23., y, 330., 54.), tag, caption);
            if tag == 841 {
                v!(button,"setAccessibilityLabel:",Obj=>string(&format!("{} · {}",language::text(caption),language::text("Fonds"))));
            }
            stroke(
                panel(button, rect(0., 0., 330., 54.), 0, 0.27, 19.),
                INK,
                0.18,
                1.,
            );
            panel(button, rect(0., 0., 67., 54.), 0x34bfd2, 0.42, 18.);
            image(button, rect(21., 14., 25., 26.), symbol(icon, INK), true);
            lines(button, rect(82., 0., 235., 54.), caption, 21., 0.09, INK, 1);
        }
    }

    pub fn appearance_action(&mut self, tag: isize) {
        let s = &mut self.library.current.settings;
        match tag {
            840 | 841 => {
                self.desk.studio = Default::default();
                self.desk.studio.themes = tag == 840;
                self.desk.theme_space = 6;
                return self.go(Panel::Studio, if tag == 840 { 2001 } else { 2000 });
            }
            842 => s.reset_appearance(),
            850..=852 => s.skin_scope = (tag - 850) as usize,
            853..=856 if s.artwork => s.shade = (tag - 853) as usize,
            857 | 858 => s.artwork = tag == 858,
            859 | 860 => s.layout = (tag - 859) as usize,
            861..=863 => s.spacing = (tag - 861) as usize,
            864..=867 => s.look = CatalogLook::ALL[(tag - 864) as usize],
            868 | 869 => s.sleeve_names = tag == 869,
            _ => return,
        }
        self.persist();
        self.draw(tag);
    }

    pub fn reveal_appearance(&self, button: Obj) {
        let scroll = o!(button, "superview");
        if scroll == self.canvas || !send!(scroll,"isKindOfClass:",Obj=>class("UIScrollView");bool)
        {
            return;
        }
        let r = send!(button,"frame";Rect);
        let bounds = send!(scroll,"bounds";Rect);
        let size = send!(scroll,"contentSize";Point);
        let offset = if r.y + r.h + 22. > bounds.y + bounds.h {
            (r.y - bounds.h * 0.52).min(size.y - bounds.h)
        } else if r.y - 50. < bounds.y {
            (r.y - bounds.h * 0.35).max(0.)
        } else {
            return;
        };
        v!(scroll,"setContentOffset:animated:",Point=>Point{x:0.,y:offset},bool=>false);
    }

    pub fn settings_section(&mut self, n: usize) {
        if n != self.desk.section {
            self.desk.section = n;
            self.draw(800 + n as isize);
            return;
        }
        let tag = [
            60,
            830,
            890 + (self.library.settings.preview % 3) as isize,
            870 + (self.library.settings.edge % 5) as isize,
            1800 + isize::from(self.library.settings.pointer),
            53,
            201,
            214,
            24,
            60,
        ][n];
        self.focus_tag(tag);
    }
    fn section_header(&mut self) {
        self.layout.custom = true;
        let c = self.canvas;
        let section = self.desk.section.min(9);
        let edge = self.library.settings.edge % 5;
        let left = if edge == 2 { 192. } else { 69. };
        let right = if edge == 3 { 1728. } else { 1851. };
        let top = if edge == 1 { 166. } else { 35. };
        let height = if edge == 0 || edge == 1 { 864. } else { 994. };
        let x = left + 345.;
        let w = right - x;
        let skin = self.window_skin();
        surface::plate(
            c,
            rect(left, top, 327., height),
            31.,
            skin,
            surface::Surface::Window,
        );
        self.glyph(
            rect(left + 12., top + 13., 38., 38.),
            8,
            "Retour",
            "chevron.left",
        );
        self.glyph(
            rect(left + 58., top + 13., 38., 38.),
            9,
            "Accueil",
            "house.fill",
        );
        let heading = label(
            c,
            rect(left + 106., top + 12., 220., 40.),
            "RÉGLAGES",
            20.,
            0.36,
            desktop::GOLD,
        );
        typography(heading, 1.3, 0.);
        let tint = [
            0x00e1d3, 0xbfaff9, 0xc0adff, 0xd3c0fe, 0xd3c0fe, 0x77ddff, 0x89ccff, 0x77dfff,
            0xc6deff, 0xcde3ff,
        ];
        for (i, (name, icon, _)) in SECTIONS.iter().enumerate() {
            let y = top + 73. + i as f64 * 56.5 + f64::from(i > 1) + f64::from(i > 4);
            let b = self.hit(rect(left + 19., y, 290., 49.), 800 + i as isize, name);
            let col = tint[i];
            if i == section {
                panel(b, rect(0., 0., 290., 49.), col, 0.15, 10.);
                image(
                    b,
                    rect(264., 15., 15., 20.),
                    symbol("chevron.right", col),
                    true,
                );
            }
            panel(b, rect(8., 9., 31., 31.), col, 0.16, 8.);
            image(b, rect(13., 14., 21., 21.), symbol(icon, col), true);
            lines(
                b,
                rect(49., 0., 211., 49.),
                name,
                19.,
                if i == section { 0.38 } else { 0.04 },
                INK,
                1,
            );
        }
        for dy in [352., 522.] {
            panel(c, rect(left + 31., top + dy, 265., 1.), INK, 0.16, 0.);
        }
        let info = version_label();
        label(
            c,
            rect(left + 26., top + height - 44., 282., 32.),
            &info,
            17.,
            0.07,
            0xb0abb0,
        );
        let panel_title = surface::plate(
            c,
            rect(x, top, w, height),
            32.,
            skin,
            surface::Surface::Window,
        );
        gradient(
            panel_title,
            rect(0., 0., w, 120.),
            &[(tint[section], 0.11), (tint[section], 0.)],
            true,
        );
        panel(c, rect(x, top + 120., w, 1.), 0xffffff, 0.20, 0.);
        panel(
            c,
            rect(x + 35., top + 33., 66., 66.),
            tint[section],
            0.13,
            15.,
        );
        image(
            c,
            rect(x + 48., top + 46., 40., 40.),
            symbol(SECTIONS[section].1, tint[section]),
            true,
        );
        lines(
            c,
            rect(x + 120., top + 19., w - 324., 65.),
            SECTIONS[section].0,
            42.,
            0.44,
            INK,
            1,
        );
        lines(
            c,
            rect(x + 120., top + 77., w - 200., 35.),
            SECTIONS[section].2,
            22.,
            0.04,
            0xd3d3de,
            1,
        );
        image(
            c,
            rect(x + w - 135., top + 50., 48., 34.),
            symbol("rectangle.bottomthird.inset.filled", 0xcacbd0),
            true,
        );
        self.glyph(
            rect(x + w - 83., top + 48., 38., 38.),
            466,
            "Changer de zone",
            "playpause.fill",
        );
        let body = x + 35.;
        let width = w - 106.;
        let y = top + 137.;
        if section == 0 {
            let surface = panel(c, rect(body, y, width, 140.), 0, 0.51, 25.);
            stroke(surface, 0x51e9ff, 0.42, 1.);
            let b = self.hit(rect(body, y, width - 177., 140.), 17, "Gérer les sources");
            panel(b, rect(21., 31., 78., 78.), 0x53cff6, 0.19, 20.);
            image(
                b,
                rect(35., 47., 48., 45.),
                symbol("doc.text", 0x31eaff),
                true,
            );
            let name = if self.source_name.is_empty() {
                "Aucune source sélectionnée"
            } else {
                &self.source_name
            };
            let count = self.desk.counts;
            let info = format!(
                "{}   ·   {} chaînes   ·   {} films   ·   {} séries",
                if matches!(self.source, Some(Source::Xtream { .. })) {
                    "Xtream Codes"
                } else {
                    "Fichier M3U"
                },
                count[1],
                count[2],
                count[3]
            );
            let title = literal_lines(
                b,
                rect(119., 16., width - 425., 39.),
                name,
                26.,
                0.35,
                INK,
                1,
            );
            if !self.source_name.is_empty() {
                let available = width - 425.;
                let natural = send!(title,"intrinsicContentSize";Point).x;
                let mark = panel(
                    b,
                    rect(134. + natural.min(available), 20., 91., 31.),
                    0x53cff6,
                    0.22,
                    15.5,
                );
                center(label(
                    mark,
                    rect(0., 0., 91., 31.),
                    "ACTIVE",
                    15.,
                    0.55,
                    0x52dff8,
                ));
            }
            lines(
                b,
                rect(119., 56., width - 325., 31.),
                &info,
                21.,
                0.07,
                0xb0abb0,
                1,
            );
            lines(
                b,
                rect(119., 90., width - 325., 31.),
                "Gérer les abonnements",
                20.,
                0.07,
                0xb0abb0,
                1,
            );
            self.glyph(
                rect(body + width - 148., y + 41., 55., 58.),
                60,
                "Actualiser",
                "arrow.clockwise",
            );
            if self.source.is_some() {
                self.glyph(
                    rect(body + width - 75., y + 41., 55., 58.),
                    467,
                    "Oublier",
                    "trash",
                );
            }
            let provider = self.source.is_some();
            let y = if provider {
                use catalog_cache::Frequency::*;
                let update = panel(c, rect(body, y + 161., width, 266.), 0, 0.32, 25.);
                stroke(update, INK, 0.13, 1.);
                label(
                    update,
                    rect(23., 10., width - 46., 42.),
                    "Mise à jour de la liste",
                    29.,
                    0.49,
                    INK,
                );
                lines(
                    update,
                    rect(23., 54., width - 46., 32.),
                    &self.storage.caption(),
                    20.,
                    0.07,
                    0xb0abb0,
                    1,
                );
                panel(update, rect(23., 96., width - 46., 1.), INK, 0.17, 0.);
                label(
                    update,
                    rect(23., 108., width - 46., 35.),
                    "Fréquence",
                    21.,
                    0.15,
                    INK,
                );
                let mut dx = body + 23.;
                let choice = self.library.settings.catalog_frequency;
                for (i, (option, label, w)) in [
                    (Launch, "À chaque démarrage", 245.),
                    (Daily, "1 jour", 94.),
                    (ThreeDays, "3 jours", 111.),
                    (Manual, "Manuelle", 142.),
                ]
                .iter()
                .enumerate()
                {
                    let on = choice == *option;
                    let tint = if on { 0x3bcde5 } else { INK };
                    let b = self.hit(rect(dx, y + 310., *w, 46.), 246 + i as isize, label);
                    stroke(
                        panel(
                            b,
                            rect(0., 0., *w, 46.),
                            tint,
                            if on { 0.25 } else { 0.08 },
                            22.,
                        ),
                        tint,
                        if on { 0.58 } else { 0.17 },
                        1.,
                    );
                    center(lines(
                        b,
                        rect(5., 0., w - 10., 46.),
                        label,
                        20.,
                        if on { 0.45 } else { 0.12 },
                        INK,
                        1,
                    ));
                    dx += w + 11.;
                }
                let button = self.hit(
                    rect(body + 23., y + 369., 415., 45.),
                    468,
                    "Mettre à jour maintenant",
                );
                panel(button, rect(0., 0., 57., 45.), INK, 0.12, 12.);
                image(
                    button,
                    rect(16., 10., 25., 25.),
                    symbol("arrow.clockwise", INK),
                    true,
                );
                lines(
                    button,
                    rect(71., 0., 335., 45.),
                    "Mettre à jour maintenant",
                    21.,
                    0.1,
                    INK,
                    1,
                );
                y + 286.
            } else {
                y
            };
            let b = self.hit(rect(body, y + 161., width, 121.), 290, "Ajouter une source");
            let card = panel(b, rect(0., 0., width, 121.), 0xffffff, 0.057, 25.);
            let contour = o!(class("UIBezierPath"),"bezierPathWithRoundedRect:cornerRadius:",Rect=>rect(0.,0.,width,121.),f64=>25.);
            let border = o!(class("CAShapeLayer"), "layer");
            v!(border,"setPath:",Obj=>o!(contour,"CGPath"));
            v!(border,"setFillColor:",Obj=>NIL);
            v!(border,"setStrokeColor:",Obj=>o!(opacity(INK,0.27),"CGColor"));
            v!(border,"setLineWidth:",f64=>1.5);
            let dashes = o!(class("NSMutableArray"), "array");
            for length in [7., 6.] {
                v!(dashes,"addObject:",Obj=>o!(class("NSNumber"),"numberWithDouble:",f64=>length));
            }
            v!(border,"setLineDashPattern:",Obj=>dashes);
            v!(o!(card,"layer"),"addSublayer:",Obj=>border);
            panel(b, rect(21., 22., 78., 78.), 0x53cff6, 0.18, 20.);
            image(b, rect(42., 43., 36., 36.), symbol("plus", 0x31eaff), true);
            label(
                b,
                rect(121., 23., 760., 41.),
                "Ajouter une source",
                26.,
                0.48,
                INK,
            );
            label(
                b,
                rect(121., 63., 804., 32.),
                "Vidéo réseau, M3U ou Xtream",
                21.,
                0.08,
                0xb0abb0,
            );
            image(
                b,
                rect(width - 41., 48., 22., 22.),
                symbol("chevron.right", 0xb0abb0),
                true,
            );
            image(
                c,
                rect(body + 1., y + 305., 20., 22.),
                symbol("lock.shield", 0xb0abb0),
                true,
            );
            lines(c,rect(body+37.,y+295.,width-40.,46.),"Les identifiants restent sur cet appareil, dans le stockage choisi pour chaque source.",18.,0.05,0xb0abb0,1);
            return;
        }
        if section == 1 {
            let root = self.canvas;
            let c = view(
                root,
                "UIScrollView",
                rect(body - 12., y - 10., width + 24., top + height - y + 10.),
            );
            v!(c,"setContentSize:",Point=>Point{x:width+24.,y:1876.});
            v!(c,"setShowsVerticalScrollIndicator:",bool=>false);
            v!(c,"setContentInsetAdjustmentBehavior:",isize=>2);
            // The UIScrollView owns the cards so the native focus engine
            // can follow a continuous vertical column, including on tvOS HD.
            self.canvas = c;
            let body = 12.;
            let y = 10.;
            let top_card = panel(c, rect(body, y, width, 190.), 0, 0.36, 26.);
            stroke(top_card, INK, 0.13, 1.);
            label(
                top_card,
                rect(23., 19., 610., 44.),
                "Langue",
                29.,
                0.42,
                INK,
            );
            label(
                top_card,
                rect(23., 59., width - 46., 38.),
                "La langue des menus et des messages.",
                21.,
                0.04,
                0xd7d5d9,
            );
            panel(top_card, rect(23., 108., width - 46., 1.), INK, 0.18, 0.);
            let mut dx = body + 23.;
            for (i, (text, width)) in [
                ("Langue de l’appareil", 203.),
                ("English", 93.),
                ("Français", 107.),
            ]
            .into_iter()
            .enumerate()
            {
                let selected = language::mode() == i;
                let width = width + if selected { 24. } else { 0. };
                let button = self.hit(rect(dx, y + 126., width, 42.), 830 + i as isize, text);
                let tint = if selected { 0x3bcde5 } else { INK };
                stroke(
                    panel(
                        button,
                        rect(0., 0., width, 42.),
                        tint,
                        if selected { 0.37 } else { 0.08 },
                        21.,
                    ),
                    tint,
                    if selected { 0.58 } else { 0.17 },
                    1.,
                );
                let title = if i == 0 { language::text(text) } else { text };
                let line = lines(
                    button,
                    rect(5., 0., width - 10., 42.),
                    title,
                    19.,
                    if selected { 0.24 } else { 0.12 },
                    INK,
                    1,
                );
                center(line);
                v!(line,"setText:",Obj=>string(&format!("{}{}",language::caption(title),if selected{"  ✓"}else{""})));
                dx += width + 9.;
            }
            let y = y + 201.;
            let surface = panel(c, rect(body, y, width, 226.), 0, 0.36, 26.);
            stroke(surface, INK, 0.13, 1.);
            panel(surface, rect(23., 97., width - 46., 1.), INK, 0.18, 0.);
            label(
                c,
                rect(body + 23., y + 20., 650., 42.),
                "Couleur de la sélection",
                29.,
                0.42,
                INK,
            );
            label(c,rect(body+23.,y+59.,width-46.,38.),"Le cadre de la chaîne, de la jaquette ou du bouton sélectionné, sur tous les écrans.",21.,0.04,0xd7d5d9);
            let pitch = ((width - 46.) / 8.).min(135.);
            for (i, (name, col)) in COLORS.iter().enumerate() {
                let b = self.hit(
                    rect(body + 23. + i as f64 * pitch, y + 107., pitch - 10., 103.),
                    820 + i as isize,
                    name,
                );
                panel(
                    b,
                    rect(0., 0., pitch - 10., 103.),
                    INK,
                    if i == self.library.settings.color {
                        0.14
                    } else {
                        0.06
                    },
                    16.,
                );
                stroke(
                    panel(b, rect(21., 12., pitch - 52., 49.), 0, 0.58, 9.),
                    *col,
                    1.,
                    5.,
                );
                center(lines(
                    b,
                    rect(0., 67., pitch - 10., 28.),
                    &format!(
                        "{}{}",
                        language::text(name),
                        if i == self.library.settings.color % 8 {
                            "  ✓"
                        } else {
                            ""
                        }
                    ),
                    18.,
                    0.09,
                    INK,
                    1,
                ));
            }
            let backdrop = panel(c, rect(body, y + 245., width, 311.), 0, 0.36, 26.);
            stroke(backdrop, INK, 0.13, 1.);
            panel(backdrop, rect(23., 109., width - 46., 1.), INK, 0.18, 0.);
            label(
                c,
                rect(body + 23., y + 266., 650., 42.),
                "Thème",
                29.,
                0.42,
                INK,
            );
            label(
                c,
                rect(body + 23., y + 308., width - 46., 36.),
                "L’apparence du dock et des fenêtres, sur tous les écrans ou écran par écran.",
                21.,
                0.04,
                0xd7d5d9,
            );
            let title = "Essayer en plein écran";
            let preview = self.hit(rect(body + 24., y + 375., 314., 54.), 840, title);
            panel(preview, rect(0., 0., 314., 54.), 0, 0.27, 19.);
            stroke(preview, INK, 0.18, 1.);
            panel(preview, rect(0., 0., 67., 54.), 0x34bfd2, 0.42, 18.);
            image(
                preview,
                rect(21., 14., 25., 26.),
                symbol("arrow.up.left.and.arrow.down.right", 0xffffff),
                true,
            );
            lines(
                preview,
                rect(82., 0., 231., 54.),
                title,
                21.,
                0.09,
                0xffffff,
                1,
            );
            v!(preview,"setAccessibilityLabel:",Obj=>string(&format!("{} · {}",language::text(title),language::text("Thème"))));
            self.appearance_controls(body, width);
            self.canvas = root;
            return;
        }
        if (2..=4).contains(&section) {
            self.display_options(section, body, y, width);
            return;
        }
        let s = &self.library.settings;
        let choices = match section {
            5 => vec![
                (
                    53,
                    format!("Lecteur     ·     {}", ENGINES[self.library.engine % 3]),
                ),
                (200, "Options de lecture".into()),
                (
                    62,
                    format!(
                        "Améliorer l’image     ·     {}",
                        state(self.library.data.enhance)
                    ),
                ),
                (
                    211,
                    format!("Décodage matériel     ·     {}", state(s.hardware)),
                ),
                (
                    213,
                    format!("Adapter au contenu     ·     {}", state(s.display_match)),
                ),
            ],
            6 => vec![
                (201, "Tous les réglages réseau".into()),
                (
                    220,
                    format!(
                        "Profil     ·     {}",
                        ["Zapping rapide", "Équilibré", "Connexion instable"][s.profile % 3]
                    ),
                ),
                (221, format!("Cache     ·     {} ms", s.cache)),
                (
                    228,
                    format!(
                        "Format TV     ·     {}",
                        ["Auto", "HLS", "MPEG-TS"][s.live_format % 3]
                    ),
                ),
                (
                    229,
                    format!(
                        "Différé du direct     ·     {}",
                        if s.unlimited_live {
                            "Selon disponibilité"
                        } else {
                            "15 minutes"
                        }
                    ),
                ),
            ],
            7 => vec![
                (214, format!("Audio     ·     {}", LANGS[s.audio % 10])),
                (
                    215,
                    format!(
                        "Sous-titres     ·     {}",
                        if s.captions {
                            LANGS[s.subtitles % 10]
                        } else {
                            "Inactifs"
                        }
                    ),
                ),
                (
                    216,
                    format!("Mémoriser les pistes     ·     {}", state(s.remember)),
                ),
                (217, "Oublier les choix de pistes".into()),
                (200, "Synchronisation et paramètres du lecteur".into()),
            ],
            8 => vec![
                (
                    24,
                    format!("Profils et sauvegarde     ·     {}", self.library.name),
                ),
                (21, "Mes listes".into()),
                (204, format!("Historique     ·     {}", state(s.history))),
                (205, "Effacer l’historique…".into()),
                (15, "Récents".into()),
                (68, "Raccourcis du dock".into()),
            ],
            _ => vec![
                (
                    60,
                    format!(
                        "Actualiser le catalogue     ·     {} éléments",
                        self.catalog.items.len()
                    ),
                ),
                (
                    200,
                    format!(
                        "Lecture     ·     {}",
                        if is_hd() {
                            "Surveillance HD"
                        } else {
                            "Apple TV 4K"
                        }
                    ),
                ),
                (201, format!("Réseau     ·     {} ms", s.cache)),
                (17, "Sources et stockage".into()),
            ],
        };
        for (i, (tag, text)) in choices.iter().enumerate() {
            let y = y + 93. * i as f64;
            let name = text.split_once("     ·     ");
            let b = self.hit(rect(body, y, width, 78.), *tag, text);
            let surface = panel(b, rect(0., 0., width, 78.), 0, 0.43, 19.);
            stroke(surface, INK, 0.16, 1.);
            let accent = tint[section];
            image(
                b,
                rect(23., 23., 32., 32.),
                symbol(SECTIONS[section].1, accent),
                true,
            );
            if let Some((key, value)) = name {
                lines(b, rect(74., 0., width - 551., 78.), key, 24., 0.22, INK, 1);
                let label = panel(b, rect(width - 466., 15., 411., 48.), accent, 0.12, 24.);
                center(lines(
                    label,
                    rect(12., 0., 387., 48.),
                    value,
                    21.,
                    0.32,
                    INK,
                    1,
                ));
            } else {
                lines(b, rect(74., 0., width - 148., 78.), text, 24., 0.22, INK, 1);
            }
            image(
                b,
                rect(width - 40., 28., 21., 22.),
                symbol("chevron.right", INK),
                true,
            );
        }
    }

    fn display_options(&mut self, section: usize, x: f64, y: f64, w: f64) {
        let s = &self.library.current.settings;
        let dock = section == 3;
        let edge = s.edge % 5;
        let entries: &[(&str, isize, usize, &[&str])] = if section == 4 {
            &[
                (
                    "Mode",
                    1800,
                    usize::from(s.pointer),
                    &["Classique", "Souris"],
                ),
                (
                    "Vitesse",
                    1802,
                    s.pointer_speed % 3,
                    &["Lente", "Normale", "Rapide"],
                ),
                (
                    "Taille",
                    1805,
                    s.pointer_size % 3,
                    &["Petite", "Moyenne", "Grande"],
                ),
                (
                    "Pointeur",
                    1808,
                    usize::from(s.pointer_circle),
                    &["Flèche", "Rond"],
                ),
                (
                    "Retour direct",
                    1810,
                    usize::from(s.back_direct),
                    &["Non", "Oui"],
                ),
            ]
        } else if dock {
            &[
                (
                    "Loupe",
                    875,
                    s.loupe % 5,
                    &["Aucune", "Légère", "Normale", "Forte", "Maximale"],
                ),
                (
                    "Sélection",
                    880,
                    s.focus % 3,
                    &["Contour", "Halo", "Soulevé"],
                ),
            ]
        } else {
            &[
                (
                    "Aperçu du direct",
                    890,
                    s.preview % 3,
                    &["Automatique", "Actif", "Inactif"],
                ),
                (
                    "Espacement des vignettes",
                    893,
                    s.spacing % 3,
                    &["Compact", "Normal", "Large"],
                ),
                (
                    "Sens de défilement",
                    896,
                    s.layout % 2,
                    &["Vertical", "Horizontal"],
                ),
                (
                    "Replier le volet gauche",
                    898,
                    usize::from(s.hide_sidebar),
                    &["Non", "Oui"],
                ),
            ]
        };
        let recent = state(s.show_recent);
        let delay = format!("{} s", s.preview_seconds());
        let overscan = s.overscan % 4;
        let c = self.canvas;
        if dock {
            let frame = panel(c, rect(x, y, w, 242.), 0, 0.42, 22.);
            stroke(frame, INK, 0.15, 1.);
            label(
                frame,
                rect(24., 10., w - 48., 44.),
                "Emplacement",
                26.,
                0.34,
                INK,
            );
            let pitch = (w - 32.) / 5.;
            for (i, name) in ["Bas", "Haut", "Gauche", "Droite", "Masqué"]
                .iter()
                .enumerate()
            {
                let b = self.hit(
                    rect(x + 20. + pitch * i as f64, y + 65., pitch - 10., 156.),
                    870 + i as isize,
                    name,
                );
                let on = i == edge;
                let width = pitch - 10.;
                let tile = panel(
                    b,
                    rect(0., 0., width, 156.),
                    INK,
                    if on { 0.14 } else { 0.055 },
                    15.,
                );
                stroke(
                    tile,
                    if on { desktop::TEAL } else { INK },
                    if on { 1. } else { 0.22 },
                    1.5,
                );
                let tv = panel(tile, rect((width - 124.) / 2., 17., 124., 81.), 0, 0.53, 7.);
                stroke(tv, INK, 0.6, 1.);
                if i < 4 {
                    let bar = match i {
                        0 => rect(27., 64., 70., 9.),
                        1 => rect(27., 8., 70., 9.),
                        2 => rect(8., 13., 9., 55.),
                        _ => rect(107., 13., 9., 55.),
                    };
                    panel(tv, bar, INK, 1., 4.);
                } else {
                    image(tv, rect(47., 26., 30., 30.), symbol("eye.slash", INK), true);
                }
                center(lines(
                    b,
                    rect(6., 105., width - 12., 42.),
                    name,
                    21.,
                    0.2,
                    INK,
                    1,
                ));
                if on {
                    v!(b,"setAccessibilityTraits:",u64=>1|1<<3);
                }
            }
        }
        let offset = if dock {
            261.
        } else if section == 4 {
            lines(
                c,
                rect(x + 14., y, w - 28., 43.),
                "Mode souris, pointeur et touches",
                24.,
                0.43,
                INK,
                1,
            );
            56.
        } else {
            0.
        };
        for (row, &(title, first, selection, values)) in entries.iter().enumerate() {
            let top = y + offset + row as f64 * 110.;
            let frame = if section == 4
                && !is_hd()
                && !unsafe { UIAccessibilityIsReduceTransparencyEnabled() }
            {
                panel(c, rect(x, top, w, 96.), 0xcac1cf, 0.12, 20.)
            } else {
                panel(c, rect(x, top, w, 96.), 0, 0.43, 20.)
            };
            stroke(frame, INK, 0.15, 1.);
            lines(frame, rect(22., 0., 320., 96.), title, 22., 0.3, INK, 1);
            let pitch = ((w - 365.) / values.len() as f64).min(219.);
            for (i, name) in values.iter().enumerate() {
                let b = self.hit(
                    rect(x + 348. + pitch * i as f64, top + 22., pitch - 12., 52.),
                    first + i as isize,
                    name,
                );
                let on = selection == i;
                let tint = if on { desktop::TEAL } else { INK };
                stroke(
                    panel(
                        b,
                        rect(0., 0., pitch - 12., 52.),
                        tint,
                        if on { 0.29 } else { 0.08 },
                        26.,
                    ),
                    tint,
                    if on { 0.94 } else { 0.2 },
                    1.5,
                );
                center(lines(
                    b,
                    rect(4., 0., pitch - 20., 52.),
                    name,
                    20.,
                    if on { 0.4 } else { 0.18 },
                    INK,
                    1,
                ));
                if on {
                    v!(b,"setAccessibilityTraits:",u64=>1|1<<3);
                }
                v!(b,"setAccessibilityLabel:",Obj=>string(&format!("{} · {}",language::text(title),language::text(name))));
            }
        }
        let top = y + offset + entries.len() as f64 * 110.;
        let more = if section == 4 {
            vec![(203, "Lecture/Pause".into())]
        } else if dock {
            vec![
                (241, "Ordre des destinations".to_string()),
                (202, "Thème et fonds".to_string()),
                (
                    208,
                    format!("Titres récents dans le dock     ·     {recent}"),
                ),
            ]
        } else {
            vec![
                (207, format!("Délai de l’aperçu     ·     {delay}")),
                (240, format!("Marges du téléviseur     ·     {overscan}")),
            ]
        };
        for (i, (tag, title)) in more.iter().enumerate() {
            self.line_choice(
                rect(x, top + i as f64 * 68., w, 56.),
                title,
                *tag,
                "chevron.right",
                desktop::TEAL,
                false,
            );
        }
    }
}
