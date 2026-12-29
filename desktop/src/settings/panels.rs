//! Shared desktop settings cards, scaled in the same units as PlaybackSettingsView.
use super::*;
use egui::{vec2, Align2, Button, FontId, Frame, Rect, Sense, Stroke, StrokeKind};

const CYAN: Color = Color::from_rgb(83, 211, 242);
const SECONDARY: Color = Color::from_rgb(214, 221, 231);

pub(super) fn frame(u: f32) -> Frame {
    Frame::NONE
        .inner_margin((23. * u) as i8)
        .corner_radius(26. * u)
        .fill(Color::from_black_alpha(84))
        .stroke(Stroke::new(1., Color::from_white_alpha(34)))
}
pub(super) fn caption(ui: &mut Ui, u: f32, title: &str, description: &str) {
    ui.set_width(ui.available_width());
    ui.spacing_mut().item_spacing = vec2(12., 9.) * u;
    ui.label(
        RichText::new(title)
            .font(chrome::bold((28. * u).max(16.)))
            .color(Color::WHITE),
    );
    ui.label(
        RichText::new(description)
            .size((22. * u).max(13.))
            .color(SECONDARY),
    );
    ui.add_space(3. * u);
    ui.separator();
    ui.add_space(3. * u);
}
pub(super) fn choice(ui: &mut Ui, u: f32, title: &str, active: bool, check: bool) -> bool {
    let name = if check && active {
        format!("{title}  ✓")
    } else {
        title.into()
    };
    let font = if check {
        chrome::bold((19. * u).max(12.))
    } else if active {
        chrome::bold((21. * u).max(13.))
    } else {
        FontId::proportional((21. * u).max(13.))
    };
    ui.add(
        Button::new(RichText::new(name).font(font).color(Color::WHITE))
            .corner_radius(23. * u)
            .min_size(vec2(80., if check { 41. } else { 47. }) * u)
            .fill(if active {
                CYAN.gamma_multiply(0.34)
            } else {
                Color::from_white_alpha(21)
            })
            .stroke(Stroke::new(
                1.,
                if active {
                    CYAN
                } else {
                    Color::from_white_alpha(46)
                },
            )),
    )
    .clicked()
}
fn line(ui: &mut Ui, u: f32, title: &str) {
    ui.label(
        RichText::new(title)
            .font(chrome::bold((22. * u).max(13.)))
            .color(Color::WHITE),
    );
}
fn options(ui: &mut Ui, u: f32, title: &str, labels: &[&str], value: &mut usize) -> bool {
    let old = *value;
    line(ui, u, title);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 9. * u;
        for (i, label) in labels.iter().enumerate() {
            if choice(ui, u, label, *value == i, false) {
                *value = i;
            }
        }
    });
    old != *value
}
fn switch(ui: &mut Ui, u: f32, english: bool, title: &str, active: &mut bool) -> bool {
    let text = match (*active, english) {
        (true, false) => "Oui",
        (false, false) => "Non",
        (true, true) => "Yes",
        (false, true) => "No",
    };
    let pad = (15. * u).max(7.);
    let pill = vec2(90. * u, 40. * u).max(vec2(52., 25.));
    let bg = ui.painter().layout(
        title.into(),
        chrome::bold((22. * u).max(13.)),
        Color::WHITE,
        (ui.available_width() - 3. * pad - pill.x).max(1.),
    );
    let (row, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), bg.size().y.max(pill.y) + 1.5 * pad),
        Sense::click(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), *active, title)
    });
    let p = ui.painter();
    p.rect_filled(
        row,
        15. * u,
        Color::from_white_alpha(if response.hovered() || response.has_focus() {
            36
        } else {
            15
        }),
    );
    p.galley(
        row.left_center() + vec2(pad, -bg.size().y * 0.5),
        bg,
        Color::WHITE,
    );
    let r = Rect::from_center_size(row.right_center() - vec2(pill.x / 2. + pad, 0.), pill);
    p.rect(
        r,
        pill.y / 2.,
        if *active {
            CYAN.gamma_multiply(0.32)
        } else {
            Color::from_white_alpha(23)
        },
        Stroke::new(
            1.,
            if *active {
                CYAN
            } else {
                Color::from_white_alpha(55)
            },
        ),
        StrokeKind::Inside,
    );
    p.text(
        r.center(),
        Align2::CENTER_CENTER,
        text,
        chrome::bold((20. * u).max(12.)),
        Color::WHITE,
    );
    if response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
    {
        *active = !*active;
        return true;
    }
    false
}
fn columns(width: f32, gap: f32, min: f32) -> usize {
    (((width + gap) / (min + gap)).floor() as usize).max(1)
}
fn indicator(screen: Rect, edge: usize, pt: f32) -> Rect {
    let (anchor, size) = match edge {
        1 => (screen.center_top() + vec2(0., 10.) * pt, vec2(44., 7.)),
        2 => (screen.left_center() + vec2(10., 0.) * pt, vec2(7., 30.)),
        3 => (screen.right_center() - vec2(10., 0.) * pt, vec2(7., 30.)),
        _ => (screen.center_bottom() - vec2(0., 10.) * pt, vec2(44., 7.)),
    };
    Rect::from_center_size(anchor, size * pt)
}
fn position_tiles(ui: &mut Ui, u: f32, english: bool, edge: &mut usize) -> bool {
    let previous = *edge;
    let labels = if english {
        ["Bottom", "Top", "Left", "Right"]
    } else {
        ["En bas", "En haut", "À gauche", "À droite"]
    };
    let pt = 1.35 * u;
    let gap = 12. * pt;
    let count = columns(ui.available_width(), gap, 142. * pt);
    let width = ((ui.available_width() + gap) / count as f32 - gap).max(1.);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(gap);
        for (i, title) in labels.into_iter().enumerate() {
            let (r, response) = ui.allocate_exact_size(vec2(width, 130. * pt), Sense::click());
            let selected = i == *edge;
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::RadioButton,
                    ui.is_enabled(),
                    selected,
                    title,
                )
            });
            let hover = response.hovered() || response.has_focus();
            let p = ui.painter();
            p.rect(
                r,
                16. * pt,
                Color::from_white_alpha(if selected || hover { 36 } else { 13 }),
                Stroke::new(
                    2.,
                    if selected {
                        CYAN
                    } else if hover {
                        Color::WHITE
                    } else {
                        Color::TRANSPARENT
                    },
                ),
                StrokeKind::Inside,
            );
            let screen =
                Rect::from_center_size(r.center_top() + vec2(0., 42.) * pt, vec2(96., 60.) * pt);
            p.rect(
                screen,
                9. * pt,
                Color::from_black_alpha(64),
                Stroke::new(1.5, Color::from_white_alpha(115)),
                StrokeKind::Inside,
            );
            p.rect_filled(
                indicator(screen, i, pt),
                4. * pt,
                if selected { CYAN } else { Color::WHITE },
            );
            p.text(
                r.center_top() + vec2(0., 94.) * pt,
                Align2::CENTER_CENTER,
                title,
                if selected {
                    chrome::bold((22. * u).max(13.))
                } else {
                    FontId::proportional((22. * u).max(13.))
                },
                Color::WHITE,
            );
            if response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                *edge = i;
            }
        }
    });
    previous != *edge
}
impl Dock {
    pub(super) fn dock_settings(&mut self, ui: &mut Ui) -> bool {
        let u = chrome::unit(ui.ctx().screen_rect().size());
        let h = &mut self.desk.home;
        let en = h.english;
        let t = |fr, eng| if en { eng } else { fr };
        let mut changed = false;
        frame(u).show(ui, |ui| {
            caption(ui,u,t("Emplacement","Position"),t(
                "Le dock affiche ses raccourcis en haut ou en bas du catalogue, ou sur un bord de l’écran. Sur l’accueil, il reste en bas.",
                "Keep shortcuts at the top, bottom or either side of the catalogue. On the Home screen the Dock stays at the bottom."));
            let mut shown = !h.hide_bar;
            if switch(ui,u,en,t("Afficher le dock sur les écrans","Show Dock on all screens"),&mut shown) {
                h.hide_bar = !shown;
                changed = true;
            }
            ui.label(RichText::new(t("Masqué, il laisse toute la fenêtre au catalogue. Retour et Accueil restent accessibles en haut de la colonne.",
                "Hiding the Dock gives the catalogue the full window. Back and Home stay at the top of the sidebar.")).size((18. * u).max(12.)).color(SECONDARY));
            ui.add_enabled_ui(shown, |ui| changed |= position_tiles(ui,u,en,&mut h.edge));
        });
        frame(u).show(ui, |ui| {
            caption(ui,u,t("Loupe et sélection","Magnification and selection"),t("L’icône sous la télécommande, le clavier ou le pointeur grandit, et ses voisines un peu moins.",
                "The focused icon grows along with its neighbours when you use a remote, keyboard or pointer."));
            changed |= options(ui,u,t("Agrandissement","Magnification"),
                &if en { ["None","Light","Normal","Strong","Maximum"] } else { ["Aucune","Légère","Normale","Forte","Maximale"] }, &mut h.zoom);
            changed |= options(ui,u,t("Icône sélectionnée","Selected icon"),
                &if en { ["Outline","Glow","Lift"] } else { ["Contour","Halo","Soulevé"] }, &mut h.focus);
        });
        frame(u).show(ui, |ui| {
            caption(
                ui,
                u,
                t("Icônes", "Icons"),
                t(
                    "Glissez une icône dans le dock pour la déplacer, ou utilisez les flèches.",
                    "Drag an icon in the Dock or use the arrows to change its position.",
                ),
            );
            let mut swap = None;
            let len = h.order.len();
            for (index, &id) in h.order.iter().enumerate() {
                ui.push_id(id, |ui| {
                    ui.horizontal(|ui| {
                        let (tile, _) =
                            ui.allocate_exact_size(Vec2::splat(51. * u), Sense::hover());
                        ui.painter().rect_filled(
                            tile,
                            15. * u,
                            chrome::color(id).gamma_multiply(0.22),
                        );
                        if let Some(texture) = self.desk.art.symbol(ui.ctx(), id) {
                            art::paint(ui.painter(), tile.shrink(12. * u), texture, false);
                        }
                        let name = desk::translated(en, NAMES[id]);
                        ui.label(name);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            for (symbol, step, label) in [
                                ("↓", 1, t("Reculer", "Move later")),
                                ("↑", -1, t("Avancer", "Move earlier")),
                            ] {
                                let next = index.saturating_add_signed(step);
                                if ui
                                    .add_enabled(
                                        next < len && next != index,
                                        Button::new(symbol).corner_radius(12. * u),
                                    )
                                    .on_hover_text(format!("{label} {name}"))
                                    .clicked()
                                {
                                    swap = Some((index, next));
                                }
                            }
                        });
                    })
                });
            }
            if let Some((from, to)) = swap {
                h.order.swap(from, to);
                changed = true;
            }
            ui.horizontal_wrapped(|ui| {
                if choice(ui, u, t("Rétablir l’ordre", "Restore order"), false, false) {
                    h.order = (1..=6).collect();
                    changed = true;
                }
                if choice(ui, u, t("Dock par défaut", "Reset Dock"), false, false) {
                    h.order = (1..=6).collect();
                    h.edge = 0;
                    h.hide_bar = false;
                    h.zoom = 2;
                    h.focus = 1;
                    changed = true;
                }
            });
        });
        frame(u).show(ui, |ui| {
            caption(
                ui,
                u,
                t("Raccourcis et dossiers", "Shortcuts and folders"),
                t(
                    "Les titres et dossiers du dock se gèrent dans la bibliothèque.",
                    "Manage Dock titles and folders in the library.",
                ),
            );
            let mut recent = !h.recent_off;
            if switch(
                ui,
                u,
                en,
                t("Afficher les titres récents", "Show recent titles"),
                &mut recent,
            ) {
                h.recent_off = !recent;
                changed = true;
            }
            if choice(ui, u, t("Bibliothèque", "Library"), false, false) {
                self.desk.settings = 3;
            }
        });
        if choice(ui, u, t("Enregistrer", "Save"), false, false) {
            changed = true;
        }
        changed
    }
    pub(super) fn remote_settings(&mut self, ui: &mut Ui) -> bool {
        let u = chrome::unit(ui.ctx().screen_rect().size());
        let h = &mut self.desk.home;
        let en = h.english;
        let t = |fr, eng| if en { eng } else { fr };
        let mut changed = false;
        frame(u).show(ui, |ui| {
            caption(
                ui,
                u,
                t("Configuration des touches", "Key configuration"),
                t(
                    "Les raccourcis du clavier fonctionnent aussi avec la télécommande à l’écran.",
                    "Keyboard shortcuts also work when the on-screen remote is open.",
                ),
            );
            let mut profile = if !h.remote {
                2
            } else {
                usize::from(h.silver_remote)
            };
            if options(
                ui,
                u,
                t("Profil de télécommande", "Remote profile"),
                &if en {
                    ["Black touch", "Aluminium", "Keyboard"]
                } else {
                    ["Noire tactile", "Aluminium", "Clavier"]
                },
                &mut profile,
            ) {
                h.remote = profile != 2;
                if h.remote {
                    h.silver_remote = profile == 1;
                }
                changed = true;
            }
            ui.label(
                RichText::new(t(
                    "Maintenir Échap ramène à l’accueil.",
                    "Hold Esc to return to Home.",
                ))
                .size((18. * u).max(12.))
                .color(SECONDARY),
            );
            let modifier = if cfg!(target_os = "macos") {
                "⌘ F"
            } else {
                "Ctrl + F"
            };
            for (action, key) in [
                (t("Haut", "Up"), "↑"),
                (t("Bas", "Down"), "↓"),
                (t("Gauche", "Left"), "←"),
                (t("Droite", "Right"), "→"),
                (t("Valider", "Select"), t("Entrée", "Enter")),
                (t("Retour", "Back"), t("Échap", "Esc")),
                (t("Choisir une zone", "Change focus area"), "Tab"),
                (t("Lecture / Pause", "Play / Pause"), t("Espace", "Space")),
                (t("Accueil", "Home"), t("Début", "Home")),
                (t("Recherche", "Search"), modifier),
                (t("Organiser le titre", "Organize title"), "O"),
                (
                    t("Plein écran en lecture", "Full screen during playback"),
                    "F",
                ),
                (t("Couper le son", "Mute"), "M"),
                (t("Recaler le flux", "Resynchronize"), "R"),
            ] {
                let key_font = chrome::bold((21. * u).max(13.));
                let key_size = ui
                    .painter()
                    .layout_no_wrap(key.into(), key_font.clone(), CYAN)
                    .size();
                let label = ui.painter().layout(
                    action.into(),
                    FontId::proportional((22. * u).max(13.)),
                    Color::WHITE,
                    (ui.available_width() - key_size.x - 94. * u).max(1.),
                );
                let (r, _) = ui.allocate_exact_size(
                    vec2(
                        ui.available_width(),
                        (65. * u).max(label.size().y + 14. * u),
                    ),
                    Sense::hover(),
                );
                let p = ui.painter();
                p.rect_filled(r, 16. * u, Color::from_white_alpha(16));
                p.galley(
                    r.left_center() + vec2(17. * u, -label.size().y / 2.),
                    label,
                    Color::WHITE,
                );
                p.text(
                    r.right_center() - vec2(58. * u, 0.),
                    Align2::RIGHT_CENTER,
                    key,
                    key_font,
                    CYAN,
                );
                if let Some(texture) = self.desk.art.symbol(ui.ctx(), 25) {
                    art::paint(
                        p,
                        Rect::from_center_size(
                            r.right_center() - vec2(28. * u, 0.),
                            Vec2::splat(22. * u),
                        ),
                        texture,
                        false,
                    );
                }
            }
        });
        frame(u).show(ui,|ui|{
            caption(ui,u,t("Navigation","Navigation"),t(
                "Tab et Maj+Tab parcourent les zones. La touche de commande et les flèches vont à la recherche, à la barre, à la colonne et au contenu.",
                "Tab and Shift+Tab move between areas. Use Command or Ctrl with the arrows to reach search, Dock, sidebar or content."));
            changed |= switch(ui,u,en,t("Télécommande à l’écran","On-screen remote"),&mut h.remote);
            changed |= options(ui,u,t("Retour","Back"),
                &if en { ["Go to Dock","Exit screen","Show layout"] } else { ["Remonter à la barre","Quitter l’écran","Montrer le plan"] },&mut h.back_mode);
        });
        changed
    }

    pub(super) fn diagnostic_settings(&mut self, ui: &mut Ui) -> bool {
        let u = chrome::unit(ui.ctx().screen_rect().size());
        let en = self.desk.home.english;
        let t = |fr, eng| if en { eng } else { fr };
        frame(u).show(ui, |ui| {
            caption(
                ui,
                u,
                t("État du lecteur", "Player status"),
                t(
                    "Aucune adresse de flux ni aucun mot de passe ne sont affichés ici.",
                    "Stream addresses and passwords are not shown here.",
                ),
            );
            ui.label(format!(
                "{} {} · {} {}",
                self.catalog.items.len(),
                t("titres", "titles"),
                self.year,
                match (en, self.year == 1) {
                    (true, true) => "completed load",
                    (true, false) => "completed loads",
                    (false, true) => "chargement terminé",
                    (false, false) => "chargements terminés",
                }
            ));
            ui.label(format!(
                "{} {} · {} {}",
                self.lib.favorites.len(),
                t("favoris", "favorites"),
                self.lib.history.len(),
                t("progressions", "playback positions")
            ));
            let buffer = self.desk.home.cache;
            let name = t("Tampon réseau", "Network buffer");
            let value = if buffer == 0 {
                t("Automatique", "Automatic").to_string()
            } else {
                format!("{buffer} ms")
            };
            ui.label(format!("{name} · {value}"));
            if choice(
                ui,
                u,
                t("Tester avec une mire", "Play test pattern"),
                false,
                false,
            ) {
                if let Ok(url) = fixture() {
                    self.watch(
                        ui.ctx(),
                        Item {
                            title: "Mire locale".into(),
                            id: "local-mire".into(),
                            kind: Kind::Movie,
                            url,
                            ..Default::default()
                        },
                        0,
                    )
                }
            }
        });
        frame(u).show(ui, |ui| {
            caption(
                ui,
                u,
                t("Mesures de lecture", "Playback metrics"),
                t(
                    "La lecture en cours, ou la dernière.",
                    "Current or most recent playback.",
                ),
            );
            if let Some(s) = &self.session {
                ui.label(format!(
                    "{} {} · {} {} · {} {} · {} {}",
                    s.stats.0,
                    t("images affichées", "displayed frames"),
                    s.stats.2,
                    t("perdues", "lost"),
                    s.attempts,
                    t("reconnexions", "reconnections"),
                    s.watch.resyncs,
                    t("recalages", "resyncs")
                ));
            } else if self.desk.diagnosis.is_empty() {
                ui.label(t(
                    "Lancez une vidéo ou la mire pour mesurer la lecture.",
                    "Play a video or the test pattern to collect measurements.",
                ));
            } else {
                ui.label(&self.desk.diagnosis);
            }
        });
        frame(u)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                self.release.panel(
                    ui,
                    &mut self.desk.home,
                    self.import.is_some() || self.desk.store.is_some() || self.session.is_some(),
                )
            })
            .inner
    }

    pub(super) fn graphics_settings(&mut self, ui: &mut Ui) -> bool {
        let u = chrome::unit(ui.ctx().screen_rect().size());
        let en = self.desk.home.english;
        let t = |fr, eng| if en { eng } else { fr };
        let h = &mut self.desk.home;
        let person = &mut self.desk.person;
        let mut changed = false;
        frame(u).show(ui,|ui| {
            caption(ui,u,t("Qualité graphique","Graphics quality"),t(
                "Un préréglage adapte les animations de l’interface et l’aperçu des chaînes. Chaque option reste modifiable séparément.",
                "A preset adjusts interface animations and live channel previews. You can change each option individually."));
            let profiles = [
                (23,t("Automatique","Automatic"),t("Appliquer le réglage conseillé pour cet appareil.","Apply the suggested settings for this device.")),
                (11,t("Fluide","Smooth"),t("Moins d’animations, aucun aperçu vidéo.","Reduce motion and disable live previews.")),
                (87,t("Équilibré","Balanced"),t("Animations actives, sans aperçu vidéo.","Keep animations without live previews.")),
                (22,t("Qualité","Quality"),t("Animations et aperçu vidéo des chaînes.","Enable animations and live channel previews.")),
            ];
            let selected = match (person.still,h.auto_preview) {
                (true,false) => 1,
                (false,false) => 2,
                (false,true) => 3,
                (true,true) => 0,
            };
            static CORES: std::sync::LazyLock<usize> = std::sync::LazyLock::new(|| std::thread::available_parallelism().map_or(4, |n| n.get()));
            let recommended = match *CORES {
                1..=2 => 1,
                3..=4 => 2,
                _ => 3,
            };
            let platform = if cfg!(target_os="macos") { "Mac" } else if cfg!(windows) { "Windows" } else { "Linux" };
            ui.label(format!("{} · {platform}     {} · {}",t("Appareil détecté","Device"),t("Conseillé","Recommended"),profiles[recommended].1));
            let gap = 16. * u;
            let count = columns(ui.available_width(),gap,(248. * u).max(142.)).min(4);
            let across = if count == 3 { 2 } else { count };
            let width = ((ui.available_width() + gap) / across as f32 - gap).max(1.);
            let padding = 18. * u;
            let descriptions = profiles.map(|(_,_,subtitle)|ui.painter().layout(
                subtitle.into(),FontId::proportional((18. * u).max(12.)),SECONDARY,(width-2.*padding).max(1.)));
            let height = (216. * u).max(descriptions.iter().map(|g|g.size().y).fold(0.,f32::max)+117.*u);
            ui.horizontal_wrapped(|ui|{
                ui.spacing_mut().item_spacing=Vec2::splat(gap);
                for (i,(icon,title,_)) in profiles.into_iter().enumerate() {
                    let active = i != 0 && selected == i;
                    let (r,response)=ui.allocate_exact_size(vec2(width,height),Sense::click());
                    response.widget_info(||egui::WidgetInfo::selected(egui::WidgetType::Button,ui.is_enabled(),active,title));
                    let p=ui.painter();
                    let hover=response.hovered()||response.has_focus();
                    p.rect(r,18.*u,Color::from_white_alpha(if active||hover {38} else {17}),
                        Stroke::new(if active {3.*u} else {1.},if active {chrome::selection(h.selection)} else if hover {CYAN} else {Color::from_white_alpha(22)}),StrokeKind::Inside);
                    if let Some(texture)=self.desk.art.symbol(ui.ctx(),icon) {
                        art::paint(p,Rect::from_min_size(r.min+Vec2::splat(padding),Vec2::splat(32.*u)),texture,false);
                    }
                    if active || i == recommended {
                        p.text(r.right_top()+vec2(-18.,32.)*u,Align2::RIGHT_CENTER,
                            if active {"✓"} else {t("CONSEILLÉ","SUGGESTED")},chrome::bold(if active {22.*u} else {(15.*u).max(10.)}),CYAN);
                    }
                    p.text(r.min+vec2(18.,61.)*u,Align2::LEFT_TOP,title,chrome::bold((22.*u).max(13.)),Color::WHITE);
                    p.galley(r.min+vec2(18.,95.)*u,descriptions[i].clone(),SECONDARY);
                    if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        let preset = if i == 0 {recommended} else {i};
                        person.still=preset==1;
                        h.auto_preview=preset==3;
                        changed=true;
                    }
                }
            });
        });
        frame(u).show(ui, |ui| {
            caption(
                ui,
                u,
                t("Réglages détaillés", "Detailed settings"),
                t(
                    "Affichage, mouvements et aperçu des chaînes.",
                    "Display, motion and channel previews.",
                ),
            );
            changed |= switch(
                ui,
                u,
                en,
                t("Contraste élevé", "High contrast"),
                &mut person.contrast,
            );
            changed |= switch(
                ui,
                u,
                en,
                t("Réduire les animations", "Reduce motion"),
                &mut person.still,
            );
            changed |= switch(
                ui,
                u,
                en,
                t(
                    "Aperçu silencieux dans la vignette du direct",
                    "Silent live channel previews",
                ),
                &mut h.auto_preview,
            );
            if h.auto_preview {
                changed |= ui
                    .add(
                        egui::Slider::new(&mut h.preview_delay, 1..=10)
                            .suffix(" s")
                            .text(t("Délai avant l’aperçu", "Preview delay")),
                    )
                    .changed();
            }
        });
        frame(u).show(ui, |ui| {
            caption(
                ui,
                u,
                t("Assombrissement", "Backdrop shading"),
                t(
                    "Pour le fond des films et des séries du catalogue.",
                    "Applies to movie and series backgrounds.",
                ),
            );
            ui.horizontal_wrapped(|ui| {
                for (level, fr, eng) in backdrop::Shade::LEVELS {
                    if choice(ui, u, t(fr, eng), h.shade == level, false) {
                        h.shade = level;
                        changed = true;
                    }
                }
            });
            changed |= switch(
                ui,
                u,
                en,
                t("Afficher les jaquettes en grille", "Show posters in a grid"),
                &mut h.grid,
            );
            changed |= switch(
                ui,
                u,
                en,
                t("Titres sous les jaquettes", "Titles under posters"),
                &mut h.show_titles,
            );
            changed |= grouping::choices(ui, h, true, true);
        });
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn four_dock_previews_track_the_same_edges_as_the_player() {
        for pt in [0.675, 1.0125, 1.35, 2.43] {
            let r = Rect::from_min_size(egui::Pos2::ZERO, vec2(96., 60.) * pt);
            let [bottom, top, left, right] = [0, 1, 2, 3].map(|i| indicator(r, i, pt));
            assert!(bottom.center().y > r.center().y && top.center().y < r.center().y);
            assert!(left.center().x < r.center().x && right.center().x > r.center().x);
            assert!([bottom, top, left, right]
                .iter()
                .all(|tile| r.contains_rect(*tile)));
        }
        assert_eq!(columns(290., 12., 142.), 1);
        assert_eq!(columns(620., 12., 142.), 4);
    }
}
