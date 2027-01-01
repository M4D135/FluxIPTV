use super::*;

const SKY: u32 = 0x7adfff;
const ROSE: u32 = 0xff9a9e;
const ROW_TOP: f64 = 298.;
const ROW_STEP: f64 = 116.;
const ROW_HEIGHT: f64 = 96.;
const MIN_HEIGHT: f64 = 136. + 3. * ROW_STEP;

// Keep the expensive material on the group. Rows share its backdrop and
// leave their outside edge clear for the system's focus stroke.
fn surface(parent: Obj, bounds: Rect) {
    let pane = chrome(
        parent,
        bounds,
        0x101523,
        if is_hd() { 0.72 } else { 0.53 },
        38.,
        !is_hd(),
    );
    v!(pane,"setClipsToBounds:",bool=>true);
    gradient(
        pane,
        rect(0., 0., bounds.w, 144.),
        &[(0xe6f4ff, 0.07), (0xe6f4ff, 0.)],
        false,
    );
    stroke(pane, INK, 0.22, 1.4);
}

fn source_kind(source: &Source) -> (&'static str, &'static str) {
    match source {
        Source::Xtream { .. } => ("Compte Xtream", "person.crop.rectangle"),
        Source::Playlist(url) if dock_core::folder::Folder::decode(url).is_some() => {
            ("Dossier WebDAV", "network")
        }
        Source::Playlist(url)
            if dock_core::media::video_name(url.split(['?', '#']).next().unwrap_or_default()) =>
        {
            ("Lien vidéo", "play.rectangle")
        }
        _ => ("Liste M3U", "list.bullet.rectangle"),
    }
}

impl Tv {
    // Simulator-only fixtures. Keep them in memory and never open or save a
    // provider, write a PIN, confirm a deletion or contact iCloud.
    #[cfg(target_abi = "sim")]
    pub fn check_library_manager(&mut self) {
        let many = arg("--test-manager-many");
        let empty = arg("--test-manager-empty");
        if arg("--test-profile-manager") {
            if !empty {
                for name in ["Camille", "Enfants", "Invités"] {
                    self.library.others.entry(name.into()).or_default().child = name == "Enfants";
                }
                if many {
                    for n in 4..=11 {
                        self.library
                            .others
                            .entry(format!("Profil {n}"))
                            .or_default();
                    }
                }
            }
            self.library.child = arg("--test-manager-child");
            self.select(24);
            assert_eq!(self.desk.screen, Panel::Profiles);
            for tag in [29, 270, 271, 272, 273, 274, 282, 283, 284, 285] {
                assert_eq!(self.control(tag).is_null(), self.library.child);
            }
        } else {
            if !empty {
                for (name, file) in [
                    ("Salon", "salon.m3u"),
                    ("Films de famille", "films.mov"),
                    ("Télévision", "tv.m3u"),
                ] {
                    self.sources.entries.push(vault::Saved::new(
                        name.into(),
                        Source::Playlist(format!("https://example.invalid/{file}")),
                        None,
                    ));
                }
                if many {
                    for n in 4..=16 {
                        self.sources.entries.push(vault::Saved::new(
                            format!("Source {n}"),
                            Source::Playlist(format!("https://example.invalid/{n}.m3u")),
                            None,
                        ));
                    }
                }
                self.source = Some(self.sources.entries[0].source.clone());
            }
            self.select(17);
            assert_eq!(self.desk.screen, Panel::Sources);
            assert!(!self.control(290).is_null());
            assert_eq!(self.control(296).is_null(), empty);
            assert_eq!(self.control(297).is_null(), empty);
            if !empty {
                self.select(296);
                assert_eq!(self.focused_tag, 100);
                self.select(100);
                assert_eq!(self.desk.screen, Panel::Connect);
                assert!(self.control(3).is_null());
                self.back();
                self.select(297);
                self.select(100);
                assert_eq!(self.desk.confirm, 61);
                self.back();
                self.select(297);
                assert_eq!(self.desk.editing, 0);
                self.focus_tag(290);
            }
        }
        assert!(self.control(3).is_null());
        if many && !empty {
            self.select(42);
            assert_eq!(self.desk.extra_page, 1);
            assert!(!self.control(100).is_null());
            self.select(41);
            assert_eq!(self.desk.extra_page, 0);
        }
        eprintln!("PASS gestion des sources et profils, commandes et pagination");
    }

    fn manager_button(&mut self, r: Rect, tag: isize, title: &str, icon: &str, tint: u32) -> Obj {
        let b = self.hit(r, tag, title);
        let radius = r.h.min(68.) * 0.36;
        paint(b, tint, if tint == INK { 0.085 } else { 0.14 }, radius);
        let edge = panel(b, rect(0., 0., r.w, r.h), 0, 0., radius);
        stroke(edge, tint, 0.17, 1.);
        let wide = r.w > 390.;
        let side = if wide { 31. } else { 24. };
        let left = if wide { 26. } else { 18. };
        image(
            b,
            rect(left, (r.h - side) / 2., side, side),
            symbol(icon, tint),
            true,
        );
        let x = left + side + 15.;
        lines(
            b,
            rect(x, 0., r.w - x - 14., r.h),
            title,
            if wide { 26. } else { 22. },
            0.32,
            INK,
            1,
        );
        b
    }

    pub fn library_manager(&mut self) {
        let profiles = self.desk.screen == Panel::Profiles;
        let (title, icon, _) = presentation::destination(if profiles { 24 } else { 17 });
        let c = self.canvas;
        image(c, rect(99., 74., 66., 58.), symbol(icon, SKY), true);
        label(c, rect(188., 56., 950., 84.), title, 54., 0.56, INK);
        self.manager_button(
            rect(1420., 74., 186., 64.),
            8,
            "Retour",
            "chevron.left",
            INK,
        );
        self.manager_button(rect(1626., 74., 200., 64.), 9, "Accueil", "house", INK);

        let len = self.rows();
        let page = self.desk.extra_page.min(len.saturating_sub(1) / PAGE);
        self.desk.extra_page = page;
        let count = PAGE.min(len - page * PAGE);
        let cols = if count > 5 { 2 } else { 1 };
        let height =
            (136. + count.div_ceil(cols) as f64 * ROW_STEP + if len > PAGE { 78. } else { 0. })
                .max(MIN_HEIGHT);
        surface(c, rect(94., 190., 1000., height));
        let heading = if profiles {
            "Changer de profil"
        } else {
            match self.desk.editing {
                1 => "Choisissez la source à modifier",
                2 => "Choisissez la source à supprimer",
                _ => "Mes sources",
            }
        };
        label(c, rect(138., 218., 855., 56.), heading, 34., 0.43, INK);
        if len == 0 {
            let (glyph, text) = if profiles {
                ("person.crop.circle", "Aucun autre profil")
            } else {
                ("tray", "Aucune source enregistrée")
            };
            image(c, rect(548., 345., 92., 83.), symbol(glyph, SKY), true);
            center(lines(
                c,
                rect(152., 453., 884., 65.),
                text,
                31.,
                0.29,
                INK,
                1,
            ));
        }
        let width = if cols == 1 { 920. } else { 449. };
        let active = self.source.as_ref().map(Source::id);
        for n in 0..count {
            let idx = page * PAGE + n;
            let (name, kind, icon, selected) = if profiles {
                let (name, profile) = self.library.others.iter().nth(idx).unwrap();
                if profile.child {
                    (name.clone(), "Enfant", "face.smiling", false)
                } else {
                    (name.clone(), "Adulte", "person.fill", false)
                }
            } else {
                let entry = &self.sources.entries[idx];
                let (kind, icon) = source_kind(&entry.source);
                (
                    entry.name.clone(),
                    kind,
                    icon,
                    Some(entry.source.id()) == active,
                )
            };
            let (action, arrow, tint) = match (profiles, self.desk.editing) {
                (false, 1) => ("Modifier la source", "pencil", SKY),
                (false, 2) => ("Supprimer", "trash", ROSE),
                _ if selected => ("Ouvrir", "checkmark.circle.fill", MINT),
                _ => ("Ouvrir", "chevron.right", MUTE),
            };
            let x = 134. + (n % cols) as f64 * (width + 22.);
            let y = ROW_TOP + (n / cols) as f64 * ROW_STEP;
            let b = self.hit(rect(x, y, width, ROW_HEIGHT), 100 + n as isize, &name);
            let caption = format!(
                "{name}, {}, {}",
                language::caption(kind),
                language::caption(action)
            );
            v!(b,"setAccessibilityLabel:",Obj=>string(&caption));
            paint(
                b,
                if selected { MINT } else { INK },
                if selected { 0.17 } else { 0.085 },
                24.,
            );
            let color = if selected { MINT } else { SKY };
            panel(b, rect(19., 18., 60., 60.), color, 0.12, 19.);
            image(b, rect(32., 31., 34., 34.), symbol(icon, color), true);
            literal_lines(b, rect(98., 9., width - 164., 43.), &name, 27., 0.4, INK, 1);
            lines(
                b,
                rect(98., 51., width - 164., 34.),
                kind,
                21.,
                0.16,
                if selected { MINT } else { MUTE },
                1,
            );
            image(
                b,
                rect(width - 54., 33., 30., 30.),
                symbol(arrow, tint),
                true,
            );
        }
        if len > PAGE {
            let y = 190. + height - 94.;
            if page > 0 {
                self.manager_button(
                    rect(134., y, 224., 60.),
                    41,
                    "Précédent",
                    "chevron.left",
                    INK,
                );
            }
            if (page + 1) * PAGE < len {
                self.manager_button(
                    rect(830., y, 224., 60.),
                    42,
                    "Suivant",
                    "chevron.right",
                    INK,
                );
            }
            center(label(
                c,
                rect(363., y, 462., 60.),
                &format!("{} / {}", page + 1, len.div_ceil(PAGE)),
                25.,
                0.28,
                INK,
            ));
        }
        if profiles {
            self.profile_actions()
        } else {
            self.source_actions(len > 0)
        }
    }

    fn source_actions(&mut self, saved: bool) {
        let c = self.canvas;
        surface(c, rect(1126., 190., 700., MIN_HEIGHT));
        label(
            c,
            rect(1166., 218., 620., 56.),
            "Gérer les sources",
            34.,
            0.43,
            INK,
        );
        self.manager_button(
            rect(1166., ROW_TOP, 620., ROW_HEIGHT),
            290,
            "Ajouter une source",
            "plus.circle",
            SKY,
        );
        if saved {
            for (tag, mode, title, icon, tint) in [
                (296, 1, "Modifier", "pencil", INK),
                (297, 2, "Supprimer", "trash", ROSE),
            ] {
                let r = rect(1166., ROW_TOP + mode as f64 * ROW_STEP, 620., ROW_HEIGHT);
                if self.desk.editing == mode {
                    self.manager_button(r, tag, "Annuler", "xmark", MINT);
                } else {
                    self.manager_button(r, tag, title, icon, tint);
                }
            }
        } else {
            lines(
                c,
                rect(1166., 410., 620., 155.),
                "Mémorisez une source sur cette Apple TV pour la retrouver ici.",
                26.,
                0.15,
                INK,
                3,
            );
        }
    }

    fn profile_actions(&mut self) {
        let c = self.canvas;
        let child = self.library.child;
        surface(c, rect(1126., 190., 700., if child { 320. } else { 418. }));
        label(
            c,
            rect(1166., 218., 205., 54.),
            "Profil actif",
            27.,
            0.32,
            MUTE,
        );
        let name = literal_lines(
            c,
            rect(1380., 218., 406., 54.),
            &self.library.name,
            29.,
            0.48,
            MINT,
            1,
        );
        v!(name,"setTextAlignment:",isize=>2);
        if child {
            lines(
                c,
                rect(1166., 300., 618., 152.),
                "Un code parental est nécessaire pour changer de profil.",
                28.,
                0.19,
                INK,
                3,
            );
            return;
        }
        self.input(
            0,
            rect(1166., 297., 620., 70.),
            "Nom du nouveau profil",
            "",
            false,
            29,
        );
        v!(self.fields[0],"setFont:",Obj=>font(28.,0.14));
        v!(o!(self.fields[0],"layer"),"setCornerRadius:",f64=>24.);
        v!(self.fields[0],"setClipsToBounds:",bool=>true);
        self.manager_button(
            rect(1166., 393., 299., 72.),
            270,
            "Créer adulte",
            "person.badge.plus",
            SKY,
        );
        self.manager_button(
            rect(1487., 393., 299., 72.),
            271,
            "Créer enfant",
            "face.smiling",
            MINT,
        );
        self.manager_button(
            rect(1166., 493., 620., 75.),
            272,
            if vault::pin_set() {
                "Modifier le code"
            } else {
                "Code parental"
            },
            "lock.shield",
            INK,
        );
        surface(c, rect(1126., 634., 700., 350.));
        label(
            c,
            rect(1166., 656., 620., 50.),
            "Sauvegardes",
            31.,
            0.46,
            INK,
        );
        for (i, (target, icon, save, restore)) in [
            ("iCloud", "icloud", 284, 285),
            ("Apple TV", "appletv", 273, 274),
            ("Portable v1", "doc.on.doc", 282, 283),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 725. + i as f64 * 79.;
            image(c, rect(1166., 15. + y, 32., 32.), symbol(icon, SKY), true);
            lines(c, rect(1210., y, 136., 62.), target, 24., 0.24, INK, 1);
            for (x, tag, title, glyph) in [
                (1350., save, "Sauvegarder", "arrow.up"),
                (1578., restore, "Restaurer", "arrow.down"),
            ] {
                let b = self.manager_button(rect(x, y, 208., 62.), tag, title, glyph, INK);
                let text = format!(
                    "{}, {}",
                    language::caption(title),
                    language::caption(target)
                );
                v!(b,"setAccessibilityLabel:",Obj=>string(&text));
            }
        }
    }
    pub fn reveal_password(&self, visible: bool) {
        let input = self.fields[2];
        let button = self.control(316);
        if input.is_null()
            || button.is_null()
            || self.desk.screen != Panel::Connect
            || self.library.child
            || send!(input,"isSecureTextEntry";bool) != visible
        {
            return;
        }
        v!(input,"setSecureTextEntry:",bool=>!visible);
        let glyph = o!(button,"viewWithTag:",isize=>-316);
        v!(glyph,"setImage:",Obj=>symbol(if visible{"eye.slash"}else{"eye"},0xffffff));
        v!(button,"setAccessibilityLabel:",Obj=>ui(if visible{"Masquer le mot de passe"}else{"Afficher le mot de passe"}));
    }
    pub fn remember_draft(&mut self) {
        let mut values = self.desk.draft.take().unwrap_or_default();
        for (i, &f) in self.fields.iter().enumerate() {
            if !f.is_null() {
                values[i] = rust_string(o!(f, "text"));
            }
        }
        self.desk.draft = Some(values)
    }
    fn segment(&mut self, r: Rect, first: isize, labels: [&str; 2], right: bool) {
        let p = panel(self.canvas, r, 0xffffff, 0.09, r.h * 0.49);
        stroke(p, INK, 0.12, 1.);
        for (i, title) in labels.into_iter().enumerate() {
            let w = r.w * 0.5;
            let b = self.hit(
                rect(r.x + 8. + i as f64 * w, r.y + 8., w - 16., r.h - 16.),
                first + i as isize,
                title,
            );
            if right == (i == 1) {
                panel(
                    b,
                    rect(0., 0., w - 16., r.h - 16.),
                    INK,
                    0.19,
                    (r.h - 16.) * 0.5,
                );
            }
            center(lines(
                b,
                rect(3., 0., w - 22., r.h - 16.),
                title,
                28.,
                0.26,
                INK,
                1,
            ));
        }
    }
    pub fn source_menu(&mut self) {
        self.layout.custom = true;
        let c = self.canvas;
        label(
            c,
            rect(72., 35., 550., 48.),
            "D O C K   P L A Y E R",
            23.,
            0.55,
            INK,
        );
        image(
            c,
            rect(128., 284., 86., 72.),
            symbol("folder.badge.plus", 0x6addff),
            true,
        );
        label(
            c,
            rect(128., 386., 663., 88.),
            "Ajouter une source",
            55.,
            0.55,
            INK,
        );
        lines(c,rect(128.,478.,652.,165.),"Choisissez où se trouvent vos vidéos. Vibe Player les classe dans votre bibliothèque sans déplacer les fichiers.",28.,0.11,0xe2e8ef,4);
        surface(c, rect(824., 177., 954., 720.));
        label(
            c,
            rect(878., 211., 750., 40.),
            "BIBLIOTHÈQUE",
            19.,
            0.48,
            MINT,
        );
        label(
            c,
            rect(878., 564., 750., 40.),
            "AUTRES SOURCES",
            19.,
            0.48,
            0xbec5ce,
        );
        for (i, (y, icon, title, sub)) in [
            (
                273.,
                "network",
                "Réseau local",
                "Dossier WebDAV de votre NAS, Mac ou PC",
            ),
            (
                403.,
                "link",
                "Lien vidéo",
                "Ouvrir une vidéo à partir de son adresse",
            ),
            (
                622.,
                "list.bullet.rectangle",
                "Liste M3U",
                "Saisir l’adresse d’une liste de lecture",
            ),
            (
                752.,
                "person.crop.rectangle",
                "Compte Xtream",
                "Utiliser les identifiants de votre fournisseur",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let b = self.hit(rect(865., y, 872., 112.), 3200 + i as isize, title);
            paint(b, INK, 0.09, 24.);
            panel(b, rect(23., 21., 70., 70.), 0x26bfe6, 0.13, 18.);
            image(b, rect(39., 37., 38., 38.), symbol(icon, 0x33b8d7), true);
            let name = label(b, rect(117., 13., 702., 45.), title, 28., 0.48, INK);
            let caption = label(b, rect(117., 56., 708., 39.), sub, 21., 0.13, 0xc3cfdd);
            v!(name,"setTag:",isize=>-332);
            v!(caption,"setTag:",isize=>-333);
            image(
                b,
                rect(814., 42., 25., 28.),
                symbol("chevron.right", 0x8c9aaa),
                true,
            );
        }
        self.manager_button(
            rect(128., 680., 520., 72.),
            24,
            "Profils et sauvegarde",
            "person.2",
            INK,
        );
        let mut y = 773.;
        if !self.sources.entries.is_empty() {
            self.manager_button(
                rect(128., y, 520., 72.),
                4,
                "Mes sources",
                "server.rack",
                SKY,
            );
            y += 93.;
        }
        if !self.desk.stack.is_empty() {
            self.manager_button(rect(128., y, 520., 72.), 40, "Retour", "chevron.left", INK);
        }
    }
    pub fn source_form(&mut self, values: [String; 5], existing: bool) {
        self.layout.custom = true;
        let c = self.canvas;
        let playlist = self.desk.playlist;
        let dav = self.desk.webdav;
        let wall = panel(c, rect(0., 0., 1920., 1080.), 0x050308, 1., 0.);
        gradient(
            wall,
            rect(0., 0., 1920., 950.),
            &[(0x0b3743, 0.97), (0x06030b, 1.), (0x501334, 0.74)],
            true,
        );
        gradient(
            wall,
            rect(0., 0., 1920., 686.),
            &[(0x050308, 0.), (0x050308, 1.)],
            false,
        );
        panel(wall, rect(0., 686., 1920., 394.), 0x050308, 1., 0.);
        image(
            c,
            rect(97., 91., 81., 62.),
            symbol("server.rack", 0x35d3f0),
            true,
        );
        lines(
            c,
            rect(97., 166., 580., 73.),
            if existing {
                "Modifier la source"
            } else {
                "Ouvrir une source"
            },
            50.,
            0.36,
            INK,
            1,
        );
        lines(
            c,
            rect(97., 244., 525., 83.),
            "Ouvrez une vidéo de votre réseau, une liste M3U ou votre abonnement.",
            26.,
            0.,
            0x9395a0,
            2,
        );
        typography(
            label(
                c,
                rect(97., 348., 532., 42.),
                "TYPE DE SOURCE",
                21.,
                0.39,
                0x9898a5,
            ),
            1.3,
            0.,
        );
        surface(c, rect(713., 67., 1110., 946.));
        if let Some(folder) = dav {
            use dock_core::folder::Category;
            label(
                c,
                rect(96., 399., 570., 83.),
                "Dossier WebDAV",
                35.,
                0.4,
                INK,
            );
            lines(c,rect(96.,485.,586.,113.),"Dossier accessible sans authentification. Pour un partage SMB, utilisez une passerelle WebDAV de votre NAS.",22.,0.12,0xcad3dc,4);
            label(
                c,
                rect(746., 398., 950., 55.),
                "CLASSER CE DOSSIER",
                24.,
                0.4,
                MINT,
            );
            for (i, (category, text)) in [
                (Category::Film, "Films"),
                (Category::Series, "Séries"),
                (Category::Personal, "Vidéos personnelles"),
            ]
            .into_iter()
            .enumerate()
            {
                let active = folder.category == category;
                self.manager_button(
                    rect(746. + i as f64 * 349., 485., 332., 92.),
                    3204 + i as isize,
                    text,
                    if active {
                        "checkmark.circle.fill"
                    } else {
                        "circle"
                    },
                    if active { MINT } else { INK },
                );
            }
            self.manager_button(
                rect(746., 644., 680., 79.),
                3207,
                "Inclure les sous-dossiers",
                if folder.recursive {
                    "checkmark.circle.fill"
                } else {
                    "circle"
                },
                if folder.recursive { MINT } else { INK },
            );
        } else {
            self.segment(
                rect(96., 402., 560., 84.),
                311,
                ["Xtream Codes", "Vidéo ou M3U"],
                playlist,
            );
            let guide = self.hit(rect(96., 505., 344., 54.), 315, "Guide des programmes");
            panel(guide, rect(0., 0., 68., 54.), INK, 0.1, 18.);
            image(
                guide,
                rect(20., 13., 28., 28.),
                symbol("calendar", INK),
                true,
            );
            lines(
                guide,
                rect(84., 0., 230., 54.),
                "Guide des programmes",
                21.,
                0.09,
                INK,
                1,
            );
            if self.desk.custom_guide {
                image(
                    guide,
                    rect(319., 16., 22., 22.),
                    symbol("checkmark", desktop::TEAL),
                    true,
                );
            }
        }
        if !self.sources.entries.is_empty() || !self.catalog.items.is_empty() {
            self.manager_button(
                rect(96., 640., 385., 62.),
                4,
                "Mes sources",
                "server.rack",
                INK,
            );
        }
        let memory = self.hit(rect(96., 725., 385., 56.), 2, self.memory_text());
        v!(memory,"setTitle:forState:",Obj=>ui(self.memory_text()),usize=>0);
        v!(memory,"setTitleColor:forState:",Obj=>color(INK),usize=>0);
        v!(o!(memory,"titleLabel"),"setFont:",Obj=>font(20.,0.15));
        paint(memory, INK, 0.06, 19.);
        lines(
            c,
            rect(142., 945., 464., 79.),
            "En HTTP, les identifiants ne sont pas chiffrés sur le réseau.",
            20.,
            0.08,
            0xa0a1a8,
            2,
        );
        image(
            c,
            rect(96., 959., 25., 28.),
            symbol("lock.shield", 0x96939e),
            true,
        );
        for (i, title, hint, y) in [
            (
                3,
                "Nom de la source (facultatif)",
                "Ex. Mon abonnement",
                97.,
            ),
            (
                0,
                if dav.is_some() {
                    "Adresse du dossier WebDAV"
                } else if playlist {
                    "URL vidéo ou M3U"
                } else {
                    "Serveur"
                },
                if dav.is_some() {
                    "https://nas.local/films/"
                } else if playlist {
                    "http://nas.local/film.mp4"
                } else {
                    "https://serveur.exemple:8080"
                },
                218.,
            ),
            (1, "Identifiant", "Votre identifiant", 369.),
            (2, "Mot de passe", "Votre mot de passe", 490.),
            (
                4,
                "Guide XMLTV",
                "Adresse du guide ou du fichier gzip",
                if playlist { 373. } else { 749. },
            ),
        ] {
            if (i == 1 || i == 2) && playlist || i == 4 && !self.desk.custom_guide {
                continue;
            }
            label(c, rect(746., y, 1005., 36.), title, 23., 0.30, 0xada9b2);
            self.input(
                i,
                rect(746., y + 39., if i == 2 { 920. } else { 1043. }, 73.),
                hint,
                &values[i],
                i == 2,
                291 + i as isize,
            );
            v!(self.fields[i],"setFont:",Obj=>font(28.,0.15));
            v!(self.fields[i],"setClipsToBounds:",bool=>true);
            if i == 2 && !self.library.child {
                let b = self.hit(
                    rect(1684., y + 42., 105., 65.),
                    316,
                    "Afficher le mot de passe",
                );
                panel(b, rect(0., 0., 105., 65.), 0xffffff, 0.11, 32.);
                let eye = image(b, rect(33., 14., 39., 37.), symbol("eye", 0xffffff), true);
                v!(eye,"setTag:",isize=>-316);
            }
        }
        lines(
            c,
            rect(746., 330., 1041., 32.),
            "Adresse complète, avec le port si nécessaire. Sans protocole, HTTPS.",
            19.,
            0.09,
            0xb5afb8,
            1,
        );
        if !playlist {
            label(
                c,
                rect(746., 609., 880., 37.),
                "Format TV",
                23.,
                0.30,
                0xada9b2,
            );
            self.segment(
                rect(746., 648., 1044., 84.),
                313,
                ["HLS (.m3u8) — recommandé", "MPEG-TS (.ts)"],
                self.library.settings.live_format % 3 == 2,
            );
        }
        for (x, tag, title, glyph, tint) in [
            (746., 40, "Annuler", "xmark", 0xffcd9f),
            (1695., 1, "Valider", "checkmark", 0xace5c5),
        ] {
            if tag == 40 && self.catalog.items.is_empty() && self.desk.stack.is_empty() {
                continue;
            }
            let b = self.hit(rect(x, 914., 95., 64.), tag, title);
            panel(b, rect(0., 0., 95., 64.), tint, 1., 32.);
            image(b, rect(33., 17., 29., 30.), symbol(glyph, 0x111111), true);
        }
        v!(c,"bringSubviewToFront:",Obj=>self.status);
    }
}
