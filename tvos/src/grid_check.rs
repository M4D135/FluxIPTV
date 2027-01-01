//! Parcours simulateur de régression : grille continue sans pagination,
//! quatre styles et jaquettes serrées, bouton distinct Sens du défilement,
//! report au tour de boucle suivant, sorties de bord sans vue UIKit,
//! cycle Lecture/Pause avec Dock masqué révélé temporairement, et
//! réordonnancement direct du vrai Dock avec tremblement.
use super::*;

impl Tv {
    pub(crate) fn install_rich_offline_fixture(&mut self) {
        let mut items = Vec::new();
        for i in 0..44 {
            items.push(Item {
                id: format!("demo{i}"),
                title: format!("Cinéma d’horizon {}", i + 1),
                url: "demo".into(),
                kind: Kind::Movie,
                description: demo::SUMMARY.into(),
                year: Some(1990 + (i % 34) as u16),
                genre: Some("Aventure · Drame".into()),
                rating_milli: Some(7400 + ((i % 20) as u16) * 100),
                group: if i % 2 == 0 {
                    "Cinéma · Aventure".into()
                } else {
                    "Cinéma · Classiques".into()
                },
                ..Default::default()
            });
        }
        for i in 0..6 {
            items.push(Item {
                id: format!("demo_series_{i}"),
                title: format!("Les saisons {}", i + 1),
                kind: Kind::Series,
                group: "Séries · Drame".into(),
                year: Some(2016 + i as u16),
                genre: Some("Drame".into()),
                description: demo::SUMMARY.into(),
                ..Default::default()
            });
        }
        for n in 0..26 {
            items.push(Item {
                id: format!("demo_tv_{n}"),
                title: format!("Chaîne Horizon {}", n + 1),
                kind: Kind::Live,
                guide_id: "studio".into(),
                channel_number: Some(101 + n as u32),
                group: ["Généralistes", "Cinéma", "Documentaires", "Sports"][n % 4].into(),
                url: "demo".into(),
                ..Default::default()
            });
        }
        let catalog = Catalog {
            items,
            guide_url: None,
        };
        let index = Index::from_catalog(&catalog, &self.source_id);
        // Les chaînes de test utilisent le guide « studio » de la démo locale.
        let schedules = std::mem::take(&mut self.guide);
        self.install(catalog, index);
        self.guide = schedules;
    }

    pub(crate) fn dock_tags(&self) -> Vec<isize> {
        self.layout.dock.iter().map(|e| e.0).collect()
    }

    fn is_jiggling(&self, tag: isize) -> bool {
        let b = self.dock_button(tag);
        !b.is_null()
            && !o!(o!(b, "layer"), "animationForKey:", Obj => string("dock-jiggle")).is_null()
    }

    pub fn grid_check_tick(&mut self) {
        if self.recorded {
            return;
        }
        let dock_only = arg("--test-dock-order") && !arg("--test-grille");
        let step = self.desk.test_step;

        if dock_only {
            self.run_dock_order_step(step);
            self.desk.test_step = step + 1;
            return;
        }
        match step {
            0 => {
                vault::isolated_bundle();
                self.library.current = Personal::default();
                self.library.settings.preview = 2;
                self.install_rich_offline_fixture();
                assert_eq!(self.library.settings.spacing, 0);

                // 1. Aucun bouton Précédent/Suivant (41/42) sur Films, Séries, TV, Favoris, Recherche,
                //    et présence distincte de 464 (Sens du défilement) et 466 (Changer de zone).
                for i in 0..20 {
                    self.library.data.favorite(&self.index.keys[i]);
                }
                for tab_tag in [12, 13, 11, 14, 10] {
                    self.switch(tab_tag);
                    if tab_tag == 10 {
                        self.desk.search = "Horizon".into();
                        self.open_results(true, 100);
                    }
                    assert!(
                        self.control(41).is_null() && self.control(42).is_null(),
                        "Pagination résiduelle sur l’onglet {tab_tag}"
                    );
                    let axis = self.control(464);
                    let zones = self.control(466);
                    assert!(!axis.is_null() && !zones.is_null() && axis != zones);
                    let ra = send!(axis,"frame";Rect);
                    let rz = send!(zones,"frame";Rect);
                    assert!(ra.x + ra.w <= rz.x, "464 et 466 doivent être distincts");
                }

                // 2. Quatre styles serrés (Sleeves, Large, Wide, List) sans marge morte horizontale.
                self.switch(12);
                for look in CatalogLook::ALL {
                    self.library.settings.look = look;
                    self.library.settings.spacing = 0;
                    self.sync_browse_window(false);
                    self.draw(100);
                    assert!(self.control(41).is_null() && self.control(42).is_null());
                    // Le zoom du focus modifie frame. La grille se mesure avant transformation.
                    let c0 = send!(self.control(100),"bounds";Rect);
                    let x0 = send!(self.control(100),"center";Point).x;
                    let x1 = send!(self.control(101),"center";Point).x;
                    let gap = x1 - x0 - c0.w;
                    if look.is_sleeve() {
                        assert!(
                            (gap - 2.).abs() < 0.5,
                            "Écart serré attendu 2 pt, obtenu {gap}"
                        );
                        assert!((c0.h / c0.w - 1.5).abs() < 0.02);
                    } else if look == CatalogLook::Wide {
                        assert!((c0.w / c0.h - 16. / 9.).abs() < 0.02);
                    } else {
                        assert!(c0.w > c0.h * 3.);
                    }
                }

                // 3. Report au tour de boucle suivant (aucun retrait synchrone avant runDeferred:).
                self.library.settings.look = CatalogLook::Sleeves;
                self.library.settings.layout = 0;
                self.desk.first = 0;
                self.desk.browse_item = Some(self.matches[0]);
                self.draw(100);
                let g = self.grid();
                // A forced focus update succeeds even behind a transparent
                // overlay. Also test what UIKit can actually reach on screen.
                for tag in [31, 36, 400, 464] {
                    let button = self.control(tag);
                    let center = send!(button,"center";Point);
                    let hit = o!(self.canvas,"hitTest:withEvent:",Point=>center,Obj=>NIL);
                    assert!(
                        send!(hit,"isDescendantOfView:",Obj=>button;bool),
                        "commande masquée {tag}"
                    );
                }
                let tile = self.control(100);
                assert!(matches!(
                    self.browse_focus_redirect(tile, 100, 4, self.control(31)),
                    Some(desk::Deferred::View(b)) if b == self.control(36)
                ));
                assert!(matches!(
                    self.browse_focus_redirect(tile, 100, 1, self.control(29)),
                    Some(desk::Deferred::Tag(464))
                ));
                // Reproduce the six edge failures seen on Apple TV HD.
                // A geometrically closer icon must not change the active section.
                let films = self.dock_button(12);
                let tv = self.dock_button(11);
                let last = self.layout.dock.last().unwrap().1;
                let field = self.control(29);
                let category = self.control(401);
                assert!(!category.is_null() && tv != films && tv != last);
                self.focus_view(category);
                assert!(matches!(
                    self.browse_focus_redirect(category, 401, 2, tv),
                    Some(desk::Deferred::View(b)) if b == films
                ));
                self.focus_view(films);
                assert!(matches!(
                    self.browse_focus_redirect(films, 12, 1, tile),
                    Some(desk::Deferred::View(b)) if b == category
                ));
                self.layout.last_arrow = None;
                assert!(matches!(
                    self.browse_focus_redirect(films, 12, 2, NIL),
                    Some(desk::Deferred::View(b)) if b == field
                ));
                self.focus_view(field);
                self.layout.last_arrow = None;
                assert!(matches!(
                    self.browse_focus_redirect(field, 29, 1, NIL),
                    Some(desk::Deferred::View(b)) if b == films
                ));
                self.focus_view(tv);
                self.layout.last_arrow = None;
                assert!(matches!(
                    self.browse_focus_redirect(tv, 11, 4, NIL),
                    Some(desk::Deferred::View(b)) if b == last
                ));
                self.focus_view(last);
                self.layout.last_arrow = None;
                assert!(matches!(
                    self.browse_focus_redirect(last, self.focused_tag, 8, NIL),
                    Some(desk::Deferred::View(b)) if b == tv
                ));
                self.focus_view(tile);
                eprintln!("PASS recherche, catégorie et tour du Dock par les deux extrémités");
                self.schedule_deferred(desk::Deferred::Scroll(g.columns, 0));
                self.focus_tag(101);
                self.apply_deferred();
                assert_eq!((self.desk.first, self.focused_tag), (0, 101));
                eprintln!("PASS accès direct au volet et au bandeau, déplacement obsolète ignoré");
                let bottom_slot = (g.rows - 1) * g.columns + 2;
                let bottom_tag = 100 + bottom_slot as isize;
                self.focus_tag(bottom_tag);
                let old_btn = self.control(bottom_tag);
                let before_first = self.desk.first;
                let action = self
                    .browse_focus_redirect(old_btn, bottom_tag, 2, NIL)
                    .expect("Défilement différé d’un rang vers le bas");
                self.schedule_deferred(action);
                // Avant le tour de boucle suivant, la hiérarchie UIKit est intacte.
                assert_eq!(self.desk.first, before_first);
                assert_eq!(o!(old_btn, "superview"), self.layout.grid_host);
                eprintln!("PASS 4 styles serrés, absence de pagination et report planifié hors should_focus");
            }
            1 => {
                // Au tour suivant, runDeferred: a fait défiler d’un rang exact sans détruire l’écran.
                let g = self.grid();
                assert_eq!(self.desk.first, g.columns);
                let expected_idx = g.rows * g.columns + 2;
                let expected_id = self.matches[expected_idx];
                assert_eq!(
                    self.browse_item_for_tag(self.focused_tag),
                    Some(expected_id)
                );

                // 4. Le focus suit le même titre lors du changement de sens (464), résumé (465) et volet (35).
                self.switch(13);
                self.focus_tag(101);
                self.switch(12);
                assert_eq!(
                    self.browse_item_for_tag(self.focused_tag),
                    Some(expected_id)
                );
                self.focus_tag(464);
                self.select(464);
                assert!(self.horizontal_grid());
                assert_eq!(self.desk.browse_item, Some(expected_id));
                let tile = self.remembered_browse_tile();
                assert_eq!(self.browse_item_for_tag(tile), Some(expected_id));

                // Depuis 464, Bas redescend sur le même titre via report différé.
                let from_axis = self.control(464);
                let back_to_tile = self
                    .browse_focus_redirect(from_axis, 464, 2, NIL)
                    .expect("Retour du bouton 464 vers la vignette mémorisée");
                self.schedule_deferred(back_to_tile);
            }
            2 => {
                let g = self.grid();
                let expected_id = self.matches[g.rows * g.columns + 2];
                assert_eq!(
                    self.browse_item_for_tag(self.focused_tag),
                    Some(expected_id)
                );

                // Résumé déplié/replié (465) et volet replié/déplié (35) gardent le même titre.
                self.select(465);
                assert!(self.library.settings.expanded);
                assert_eq!(
                    self.browse_item_for_tag(self.remembered_browse_tile()),
                    Some(expected_id)
                );
                self.select(465);
                assert!(!self.library.settings.expanded);
                self.select(35);
                assert!(self.library.settings.hide_sidebar);
                assert_eq!(
                    self.browse_item_for_tag(self.remembered_browse_tile()),
                    Some(expected_id)
                );
                self.select(35);
                assert!(!self.library.settings.hide_sidebar);

                // Remettre le sens vertical tout en conservant expected_id, puis ouvrir Fiche -> Boîtier 3D -> voisin -> Retour.
                self.select(464);
                assert!(!self.horizontal_grid());
                let tile = self.remembered_browse_tile();
                assert_eq!(self.browse_item_for_tag(tile), Some(expected_id));
                self.focus_tag(tile);
                self.select(tile);
                assert_eq!(self.desk.screen, Panel::Detail);
                assert_eq!(self.selection, expected_id);
                self.select(950);
                assert_eq!(self.desk.screen, Panel::Case);
                self.select(957);
                let neighbor_id = self.selection;
                assert_ne!(neighbor_id, expected_id);
                self.back();
                assert_eq!(self.desk.screen, Panel::Detail);
                self.back();
                assert_eq!(self.desk.screen, Panel::Browse);
                assert_eq!(
                    self.browse_item_for_tag(self.focused_tag),
                    Some(neighbor_id)
                );

                // 5. EPG (19) et zapping depuis une chaîne défilée au second rang.
                self.switch(11);
                let tv_g = self.grid();
                let last_tv_slot = tv_g.columns * tv_g.rows - 1;
                let (tv_first, tv_slot) = self
                    .browse_window()
                    .step(last_tv_slot, 2)
                    .expect("Second rang TV");
                let kept = self.control(100 + tv_g.columns as isize);
                self.refresh_browse_tiles(tv_first, tv_slot);
                assert_eq!(self.control(100), kept);
                assert_eq!(send!(kept,"tag";isize), 100);
                let scrolled_channel = self.browse_item_for_tag(self.focused_tag).unwrap();
                self.select(19);
                assert_eq!(self.desk.screen, Panel::Guide);
                assert_eq!(self.selection, scrolled_channel);
                self.back();
                assert_eq!(self.desk.screen, Panel::Browse);
                assert_eq!(
                    self.browse_item_for_tag(self.focused_tag),
                    Some(scrolled_channel)
                );

                // 6. Sorties de bord sans vue UIKit (next = NIL) et témoin/Lecture-Pause avec Dock masqué.
                self.library.settings.edge = 4;
                self.switch(12);
                let g = self.grid();
                let (f2, s2) = self
                    .browse_window()
                    .step((g.rows - 1) * g.columns + 3, 2)
                    .unwrap();
                self.refresh_browse_tiles(f2, s2);
                let tracked = self.browse_item_for_tag(self.focused_tag).unwrap();
                assert!(self.layout.dock.is_empty());

                // Haut depuis la première ligne visible doit atteindre le bandeau même si UIKit passe NIL.
                let top_slot_tag = 103;
                self.focus_tag(top_slot_tag);
                let top_tracked = self.browse_item_for_tag(top_slot_tag).unwrap();
                assert_ne!(tracked, top_tracked);
                assert!(self
                    .browse_focus_redirect(self.control(top_slot_tag), top_slot_tag, 1, NIL)
                    .is_some());
                // Gauche depuis la colonne 0 doit atteindre le volet même si UIKit passe NIL.
                self.focus_tag(100);
                let left_tracked = self.browse_item_for_tag(100).unwrap();
                assert!(self
                    .browse_focus_redirect(self.control(100), 100, 4, NIL)
                    .is_some());

                // A native repeat can recycle the pressed tile before the hold wins.
                let origin = window::DockHold::begin(4, 1, self.desk.first, 0).unwrap();
                self.refresh_browse_tiles(origin.first + g.columns, 0);
                assert_ne!(self.browse_item_for_tag(100), Some(left_tracked));
                self.open_held_dock(origin);
                assert!(self.desk.temp_dock);
                assert_eq!(self.focus, self.dock_button(12));
                assert_eq!(self.layout.dock_return, self.control(100));
                let dock = self.focus;
                let poster = self.control(100);
                let first = self.layout.dock.first().unwrap().1;
                let last = self.layout.dock.last().unwrap().1;
                for (icon, direction) in [(first, 4), (last, 8), (dock, 2)] {
                    assert!(matches!(
                        self.dock_redirect(icon, poster, 0, direction, false),
                        Some(desk::Deferred::View(target)) if target == icon
                    ));
                }
                assert!(
                    matches!(self.browse_focus_redirect(dock,12,1,NIL),Some(desk::Deferred::View(b)) if b==self.control(100))
                );
                self.focus_tag(100);
                assert_eq!(self.browse_item_for_tag(100), Some(left_tracked));
                assert!(!self.desk.temp_dock && self.layout.dock.is_empty());

                self.focus_tag(29);
                self.layout.last_arrow = None;
                assert!(matches!(
                    self.browse_focus_redirect(self.focus, 29, 1, NIL),
                    Some(desk::Deferred::RevealDock)
                ));
                self.schedule_deferred(desk::Deferred::RevealDock);
                self.apply_deferred();
                assert!(self.desk.temp_dock && self.layout.dock_return == self.control(29));
                self.layout.last_arrow = None;
                assert!(
                    matches!(self.browse_focus_redirect(self.focus,12,2,NIL),Some(desk::Deferred::View(b)) if b==self.control(29))
                );
                self.focus_tag(29);
                assert!(self.layout.dock.is_empty());
                self.focus_tag(100);

                // Cycle complet Lecture/Pause : Grille (0) -> Dock temporaire (1) -> Bandeau (3) -> Volet (2) -> même titre Grille (0).
                self.next_zone(false);
                assert!(self.desk.temp_dock && !self.layout.dock.is_empty());
                assert_eq!(self.desk.zone, 1);
                assert!(!send!(self.layout.zone_parts[1],"isHidden";bool));
                assert!(send!(self.layout.zone_parts[1],"alpha";f64) > 0.9);

                self.next_zone(false);
                assert!(!self.desk.temp_dock && self.layout.dock.is_empty());
                assert_eq!(self.desk.zone, 3);

                self.next_zone(false);
                assert_eq!(self.desk.zone, 2);

                self.next_zone(false);
                assert_eq!(self.desk.zone, 0);
                assert_eq!(
                    self.browse_item_for_tag(self.focused_tag),
                    Some(left_tracked)
                );

                // Témoin interactif (466) révèle aussi le Dock masqué, et Retour le referme sur le même titre.
                self.select(466);
                assert!(self.desk.temp_dock && self.desk.zone == 1);
                self.back();
                assert!(!self.desk.temp_dock && self.desk.zone == 0);
                assert_eq!(
                    self.browse_item_for_tag(self.focused_tag),
                    Some(left_tracked)
                );

                eprintln!("PASS suivi du titre (464/465/35), fiche/boîtier/EPG, bords sans vue et cycle Lecture/Pause avec Dock masqué");
                if arg("--grid-only") {
                    self.recorded = true;
                }
            }
            other => self.run_dock_order_step(other - 3),
        }
        self.desk.test_step = step + 1;
    }

    fn run_dock_order_step(&mut self, step: usize) {
        match step {
            0 => {
                vault::isolated_bundle();
                self.library.current = Personal::default();
                self.library.settings.preview = 2;
                self.demo();

                // 1. Ordre initial distinct : Accueil [9, 12, 13, 11, 10, 14, 16] vs Catalogue [11, 12, 13, 10, 14, 16].
                self.home();
                assert_eq!(self.dock_tags(), [9, 12, 13, 11, 10, 14, 16]);
                self.switch(12);
                assert_eq!(self.dock_tags(), [11, 12, 13, 10, 14, 16]);

                // The icon must follow the finger before a slot changes. Repeated
                // translations and a return to the press point must not drift.
                for edge in 0..4 {
                    self.library.settings.edge = edge;
                    self.switch(12);
                    let axis = |p: Point| if edge >= 2 { p.y } else { p.x };
                    let delta = |d| {
                        if edge >= 2 {
                            Point { x: 0., y: d }
                        } else {
                            Point { x: d, y: 0. }
                        }
                    };
                    let button = self.dock_button(12);
                    let coordinate = || axis(send!(button,"center";Point));
                    assert!(self.begin_dock_move(12, true));
                    let origin = coordinate();
                    self.drag_dock_by(1, Point::default());
                    self.drag_dock_by(2, delta(20.));
                    let partial = coordinate();
                    assert!((17.0..22.0).contains(&(partial - origin)));
                    self.drag_dock_by(2, delta(20.));
                    assert!((coordinate() - partial).abs() < 0.1);
                    self.drag_dock_by(2, delta(56.));
                    assert_eq!(self.dock_tags(), [11, 13, 12, 10, 14, 16]);
                    assert!((coordinate() - origin - 55.).abs() < 2.);
                    self.drag_dock_by(2, delta(-2000.));
                    assert_eq!(self.dock_tags()[0], 12);
                    assert!(coordinate() > origin - 120.);
                    self.drag_dock_by(3, Point::default());
                    assert!((coordinate() - origin).abs() < 0.1);
                    self.release_dock_hold(true);
                    assert_eq!(self.dock_tags(), [11, 12, 13, 10, 14, 16]);
                    assert!(!self.library.settings.custom_order);
                }
                self.library.settings.edge = 0;
                eprintln!("PASS glissement continu, quatre bords, maintien, retour au point initial et butées");

                // 2. Réglages -> Dock : plus d’écran pleine page « Ordre du dock » (260 absent),
                //    241 lance directement le tremblement dans le vrai Dock, Retour annule.
                self.switch(16);
                self.desk.section = 3;
                self.draw(803);
                assert!(!self.control(241).is_null() && !self.control(268).is_null());
                assert!(self.control(260).is_null());
                self.select(241);
                assert_eq!(self.desk.screen, Panel::Settings);
                assert!(self.desk.dock_move.is_some());
                assert!(self.is_jiggling(16));
                self.move_dock_to_slot(1);
                assert_eq!(self.dock_tags(), [11, 16, 12, 13, 10, 14]);
                self.back();
                assert!(self.desk.dock_move.is_none());
                assert!(!self.is_jiggling(16));
                assert_eq!(self.dock_tags(), [11, 12, 13, 10, 14, 16]);
                assert!(!self.library.settings.custom_order);

                // 3. Accueil : maintien OK + glisser sur le pavé + relâcher dépose, enregistre et survit au redémarrage
                //    même quand le nouvel ordre [11, 12, 13, 10, 14, 16] coïncide avec DESTINATIONS.
                self.home();
                assert_eq!(self.dock_tags(), [9, 12, 13, 11, 10, 14, 16]);
                assert!(self.begin_dock_move(11, true));
                assert!(self.is_jiggling(11));
                self.drag_dock_by(1, Point::default());
                self.drag_dock_by(2, Point { x: -290., y: 0. });
                assert_eq!(self.dock_tags(), [9, 11, 12, 13, 10, 14, 16]);
                self.release_dock_hold(false);
                assert!(self.dock_release_event(11));
                assert!(!self.dock_release_event(11));
                assert!(self.library.settings.custom_order);
                assert!(!self.is_jiggling(11));

                let reloaded =
                    Library::from_json(&serde_json::to_string(&self.library).unwrap()).unwrap();
                self.library = reloaded;
                self.home();
                assert_eq!(self.dock_tags(), [9, 11, 12, 13, 10, 14, 16]);

                // 4. Dock vertical latéral (Gauche, edge = 2) : glisser vertical + flèches différées + OK.
                self.library.settings.edge = 2;
                self.switch(12);
                let y_before = send!(self.dock_button(11),"center";Point).y;
                assert!(self.begin_dock_move(11, true));
                self.drag_dock_by(1, Point::default());
                self.drag_dock_by(2, Point { x: 0., y: 230. });
                let y_after = send!(self.dock_button(11),"center";Point).y;
                assert!(y_after > y_before + 150.);
                self.release_dock_hold(true);
                assert!(self.desk.dock_move.is_none());
                assert_eq!(self.dock_tags(), [11, 12, 13, 10, 14, 16]);

                // Appui long sans déplacement (holding = false) puis flèche Bas différée.
                assert!(self.begin_dock_move(12, true));
                self.release_dock_hold(false);
                assert!(!self.dock_release_event(13));
                assert!(self.is_jiggling(12));
                self.schedule_deferred(desk::Deferred::DockStep(3));
            }
            _ => {
                // Au tour suivant, l’icône 12 est passée à l’emplacement 3 ; OK valide sans quitter l’écran.
                assert_eq!(self.dock_tags(), [11, 13, 10, 12, 14, 16]);
                self.select(12);
                assert!(self.desk.dock_move.is_none());
                assert_eq!(self.desk.screen, Panel::Browse);
                assert_eq!(self.library.settings.order, [11, 13, 10, 12, 14, 16]);

                // 5. Remise à zéro via Réglages -> Dock -> Ordre initial (268) et appui long ailleurs préservé.
                self.library.settings.edge = 0;
                self.switch(16);
                self.desk.section = 3;
                self.draw(803);
                self.select(268);
                assert!(!self.library.settings.custom_order);
                assert_eq!(self.dock_tags(), [11, 12, 13, 10, 14, 16]);
                self.home();
                assert_eq!(self.dock_tags(), [9, 12, 13, 11, 10, 14, 16]);

                // Appui long OK sur une vignette du catalogue continue d’ouvrir l’assignation (Favoris/Listes/Dock).
                self.switch(12);
                self.focus_tag(102);
                let expected = self.browse_item_for_tag(102).unwrap();
                self.assign_focused(102);
                assert_eq!(self.desk.screen, Panel::Assign);
                assert_eq!(self.selection, expected);
                self.back();
                assert_eq!(self.desk.screen, Panel::Browse);

                eprintln!("PASS Dock direct : tremblement, glisser pavé, flèches+OK, Retour annule, ordre Accueil/Catalogue, persistance et remise à zéro");
                self.recorded = true;
            }
        }
    }
}
