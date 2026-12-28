use super::*;
use desk::{NAMES, THEMES};
use personal::ParentLock;

// VideoClubTheme.palette, in the order of the original environment selector.
pub(super) const PALETTES: [(&str, [u8; 3], [u8; 3]); 6] = [
    ("Néo 80–90", [31, 14, 51], [20, 219, 245]),
    ("Cinéma de minuit", [14, 18, 27], [92, 168, 255]),
    ("Années 70", [69, 38, 19], [255, 163, 59]),
    ("Palace Art déco", [11, 43, 36], [242, 186, 82]),
    ("Scandinave", [87, 94, 99], [230, 204, 166]),
    ("Futur néon", [19, 26, 54], [97, 212, 255]),
];
pub(super) fn device_english() -> bool {
    #[cfg(target_os = "macos")]
    {
        // Foundation orders the requested locales independently of the shell.
        let locales = unsafe { objc2_foundation::NSLocale::preferredLanguages() };
        for lang in locales.iter() {
            let code = lang.to_string();
            if code.starts_with("fr") {
                return false;
            }
            if code.starts_with("en") {
                return true;
            }
        }
    }
    std::env::var("LANG").is_ok_and(|s| s.starts_with("en"))
}
fn reset_appearance(h: &mut personal::Home) {
    h.theme = 0;
    h.theme_target = 0;
    h.themes.clear();
    h.scene = 0;
    h.scenes.clear();
    h.shows.clear();
    h.accents.clear();
    h.environments.clear();
    h.shade = Default::default();
    h.selection = 0;
    h.focus = 1;
    h.case_format = 0;
    h.collector = false;
    h.grid = true;
    h.display = 0;
    h.spacing = 0;
    h.grouping = Default::default();
    h.compact = false;
    h.title_order = 0;
    h.source_order = false;
    h.show_titles = false;
    h.horizontal = false;
    h.hide_artwork = false;
    h.no_trailer_search = false;
}
impl Dock {
    pub fn lock_modal(&mut self, ctx: &Context) {
        let Some(name) = self.desk.unlock.clone() else {
            return;
        };
        egui::Modal::new(egui::Id::new("unlock")).show(ctx, |ui| {
            ui.heading(desk::translated(self.desk.home.english, "Code parental"));
            if let Some(t) = self.desk.blocked.filter(|t| *t > Instant::now()) {
                ui.label(format!(
                    "Réessayez dans {} s",
                    t.saturating_duration_since(Instant::now()).as_secs() + 1
                ));
                ctx.request_repaint_after(Duration::from_secs(1));
            } else {
                let r = ui.add(
                    egui::TextEdit::singleline(&mut self.desk.secret)
                        .password(true)
                        .char_limit(12),
                );
                r.request_focus();
                if ui
                    .button(desk::translated(self.desk.home.english, "Valider"))
                    .clicked()
                    || ctx.input(|k| k.key_pressed(Key::Enter))
                {
                    if self
                        .desk
                        .home
                        .lock
                        .as_ref()
                        .is_some_and(|pin| pin.accepts(&self.desk.secret))
                    {
                        self.desk.secret.clear();
                        self.desk.unlock = None;
                        self.switch(&name, true);
                        return;
                    }
                    self.desk.secret.clear();
                    self.desk.failures += 1;
                    if self.desk.failures >= 5 {
                        self.desk.blocked = Some(Instant::now() + Duration::from_secs(30));
                        self.desk.failures = 0;
                    }
                }
                if self.desk.failures > 0 {
                    ui.colored_label(Color::LIGHT_RED, "Code incorrect.");
                }
            }
            if ui
                .button(desk::translated(self.desk.home.english, "Annuler"))
                .clicked()
                || ctx.input(|k| k.key_pressed(Key::Escape))
            {
                self.desk.secret.clear();
                self.desk.unlock = None;
            }
        });
    }
    pub fn settings(&mut self, ui: &mut Ui) {
        let u = chrome::unit(ui.ctx().screen_rect().size());
        let panels = [
            (4, "Sources", 21),
            (1, "Apparence", 22),
            (7, "Graphismes", 23),
            (2, "Dock", 24),
            (8, "Télécommande", 25),
            (0, "Vidéo", 26),
            (9, "Réseau", 27),
            (10, "Audio et sous-titres", 28),
            (3, "Bibliothèque", 29),
            (11, "Diagnostic", 30),
        ];
        let child = self.desk.person.child;
        if child {
            self.desk.settings = 0;
        }
        let h = ui.available_height();
        if !child && !ui.ctx().wants_keyboard_input() && !self.desk.bar {
            let delta = ui.input(|s| {
                s.key_pressed(Key::ArrowDown) as isize - s.key_pressed(Key::ArrowUp) as isize
            });
            if delta != 0 {
                let index = panels
                    .iter()
                    .position(|(id, _, _)| *id == self.desk.settings)
                    .unwrap_or_default();
                self.desk.settings =
                    panels[(index as isize + delta).rem_euclid(panels.len() as isize) as usize].0;
            }
        }
        let mut persist = false;
        ui.horizontal_top(|ui|{
            ui.add_space(43.*u);
            ui.allocate_ui_with_layout(egui::vec2(306.*u,h),egui::Layout::top_down(egui::Align::Min),|ui|{
                ui.set_width(306.*u);ui.add_space(13.*u);ui.spacing_mut().item_spacing=Vec2::splat(7.*u);
                ui.horizontal(|ui|{
                    if self.nav_icon(ui,7,"Retour",37.*u){self.back()}
                    if self.nav_icon(ui,0,"Accueil",37.*u){self.go(0)}
                    ui.label(RichText::new("RÉGLAGES").font(chrome::bold(21.*u)).color(Color::from_rgb(255,195,99)).extra_letter_spacing(1.));
                });
                ui.add_space(17.*u);
                egui::ScrollArea::vertical().id_salt("setting_sidebar").max_height((h-144.*u).max(100.)).show(ui,|ui|{
                    for (n,title,icon) in panels{
                        if child&&n!=0{continue}
                        if matches!(n,1|0|3){let y=ui.next_widget_position().y-3.*u;let x=ui.next_widget_position().x;ui.painter().line_segment([egui::pos2(x+18.*u,y),egui::pos2(x+286.*u,y)],egui::Stroke::new(1.,Color::WHITE.gamma_multiply(0.39)));}
                        let (r,resp)=ui.allocate_exact_size(egui::vec2(291.*u,51.*u),egui::Sense::click());
                        let p=ui.painter();
                        if resp.hovered()||self.desk.settings==n{p.rect_filled(r,13.*u,Color::from_rgb(198,180,255).gamma_multiply(0.15));}
                        let glyph=egui::Rect::from_center_size(r.left_center()+egui::vec2(27.*u,0.),Vec2::splat(31.*u));
                        let color=match n{0|9|10=>Color::from_rgb(103,201,240),4=>MINT,_=>Color::from_rgb(198,180,255)};
                        p.rect_filled(glyph,6,color.gamma_multiply(0.25));
                        if let Some(t)=self.desk.art.symbol(ui.ctx(),icon){art::paint(p,glyph.shrink(5.*u),t,false)}
                        p.text(r.left_center()+egui::vec2(53.*u,0.),egui::Align2::LEFT_CENTER,self.desk.t(title),if self.desk.settings==n{chrome::bold(20.*u)}else{egui::FontId::proportional(20.*u)},Color::WHITE);
                        if self.desk.settings==n {
                            if let Some(t)=self.desk.art.symbol(ui.ctx(),10){
                                art::paint(p,egui::Rect::from_center_size(r.right_center()-egui::vec2(17.*u,0.),Vec2::splat(14.*u)),t,false)
                            }
                        }
                        if resp.clicked(){self.desk.settings=n;}
                    }
                });
                ui.add_space((ui.available_height()-31.*u).max(0.));
                ui.label(RichText::new(concat!("Dock Player ",env!("CARGO_PKG_VERSION"))).size(18.*u).color(Color::LIGHT_GRAY));
            });
            if self.desk.space!=6{return}
            ui.add_space(22.*u);
            ui.vertical(|ui|{
                let n=self.desk.settings;
                let (_,title,icon)=panels.iter().find(|t|t.0==n).copied().unwrap_or((3,if n==5{"Famille"}else{"Sauvegarde"},29));
                let sub=match n{
                    1=>"Langue, sélection, thème, fonds, couleurs et fiches.",4=>"Vos abonnements et vos playlists.",
                    0=>"Moteur de lecture et déplacements dans la vidéo.",2=>"Emplacement, loupe, icônes, raccourcis et dossiers.",
                    7=>"Qualité selon l’appareil, comme dans un jeu, et chacun de ses réglages.",8=>"Profils, touches du clavier et raccourcis.",
                    9=>"Compromis entre zapping et stabilité.",10=>"Pistes du média en cours et volume.",11=>"État du lecteur, sans adresse ni mot de passe.",3=>"Historique de lecture et confidentialité.",
                    _=>"Profils, listes, progression et sauvegardes."
                };
                let (r,_)=ui.allocate_exact_size(egui::vec2(ui.available_width().max(1.),120.*u),egui::Sense::hover());
                let p=ui.painter();
                chrome::gradient(p,r,Color::from_rgb(134,117,166).gamma_multiply(0.14),Color::from_rgb(105,96,132).gamma_multiply(0.05),true);
                p.line_segment([r.left_bottom(),r.right_bottom()],egui::Stroke::new(1.,Color::from_white_alpha(110)));
                let glyph=egui::Rect::from_center_size(r.left_center()+egui::vec2(68.*u,7.*u),Vec2::splat(67.*u));
                let tint=Color::from_rgb(198,180,255);p.rect(glyph,17.*u,tint.gamma_multiply(0.13),egui::Stroke::new(1.,tint.gamma_multiply(0.36)),egui::StrokeKind::Inside);
                if let Some(t)=self.desk.art.symbol(ui.ctx(),icon){art::paint(p,glyph.shrink(15.*u),t,false)}
                p.text(r.left_top()+egui::vec2(121.,27.)*u,egui::Align2::LEFT_TOP,self.desk.t(title),chrome::bold(39.*u),Color::WHITE);
                p.text(r.left_top()+egui::vec2(121.,78.)*u,egui::Align2::LEFT_TOP,self.desk.t(sub),egui::FontId::proportional(22.*u),Color::LIGHT_GRAY);
                let hints=egui::Rect::from_center_size(r.right_center()+egui::vec2(-122.,7.)*u,egui::vec2(142.,43.)*u);
                let mut hint_ui=ui.new_child(egui::UiBuilder::new().max_rect(hints));
                Self::layout_menu(&mut hint_ui,u,|ui|{
                        ui.label(desk::translated(self.desk.home.english,"Tab · Passer au dock"));
                        ui.label(desk::translated(self.desk.home.english,"↑ ↓ · Changer de rubrique"));
                        ui.label(desk::translated(self.desk.home.english,"Échap · Retour"));
                        if !child && ui.button(desk::translated(self.desk.home.english,"Télécommande")).clicked(){
                            self.desk.settings=8;
                            ui.close_menu();
                        }
                });
                if !self.notice.is_empty(){ui.horizontal_wrapped(|ui|{ui.colored_label(MINT,&self.notice);if ui.small_button("×").clicked(){self.notice.clear()}});}
                egui::ScrollArea::vertical().id_salt(("settings",n)).show(ui,|ui|{
                    ui.set_width(ui.available_width().max(120.));
                    if n==1&&!child{
                        ui.horizontal_top(|ui|{
                            ui.add_space(34.*u);
                            ui.vertical(|ui|{
                                ui.add_space(4.*u);
                                ui.set_width((ui.available_width()-143.*u).max(280.*u));
                                self.appearance(ui);
                            });
                        });
                        return
                    }
                    let panel=egui::Frame::NONE.inner_margin((23.*u) as i8).outer_margin(10).corner_radius(17.).fill(Color::from_black_alpha(95)).stroke(egui::Stroke::new(1.,Color::from_white_alpha(40)));
                    let before=(self.desk.home.grid,self.desk.person.still,self.desk.person.contrast);
                    panel.show(ui,|ui|{
                        ui.set_width(ui.available_width());
                        if child{self.preferences(ui);return}
                        match n{
                            0=>self.preferences(ui),
                            1|2=>self.appearance(ui),
                            3=>{ui.horizontal_wrapped(|ui|{
                                if ui.button(desk::translated(self.desk.home.english,"Famille et contrôle parental")).clicked(){self.desk.settings=5}
                                if ui.button(desk::translated(self.desk.home.english,"Sauvegarde et transfert")).clicked(){self.desk.settings=6}
                                if ui.button(desk::translated(self.desk.home.english,"Historique")).clicked(){self.go(9)}
                                if ui.button(desk::translated(self.desk.home.english,"À reprendre")).clicked(){self.go(8)}
                            });ui.separator();self.shelves(ui)},
                            4=>self.sources(ui),
                            5=>self.family(ui),
                            6=>self.transfer(ui),
                            7=>{
                                ui.checkbox(&mut self.desk.person.contrast,desk::translated(self.desk.home.english,"Contraste élevé"));ui.checkbox(&mut self.desk.person.still,desk::translated(self.desk.home.english,"Réduire les animations"));
                                ui.checkbox(&mut self.desk.home.grid,desk::translated(self.desk.home.english,"Afficher les jaquettes en grille"));
                                let home = &mut self.desk.home;
                                ui.add_space(12.);
                                ui.heading(if home.english {"Backdrop shading"}else{"Assombrissement"});
                                ui.horizontal_wrapped(|ui|{
                                    for (level,fr,en) in backdrop::Shade::LEVELS {
                                        persist|=ui.selectable_value(&mut home.shade,level,if home.english{en}else{fr}).changed();
                                    }
                                });
                                ui.label(if home.english {"Applies to movie and series backgrounds."}else{"Pour le fond des films et des séries du catalogue."});
                                persist |= ui.checkbox(&mut home.show_titles,desk::translated(home.english,"Titres sous les jaquettes")).changed();
                                persist |= grouping::choices(ui,home,true,true);
                            }
                            8=>{
                                ui.checkbox(&mut self.desk.home.remote,desk::translated(self.desk.home.english,"Télécommande à l’écran"));ui.heading(desk::translated(self.desk.home.english,"Retour"));
                                ui.horizontal_wrapped(|ui|{ui.selectable_value(&mut self.desk.home.back_mode,0,"Remonter à la barre");ui.selectable_value(&mut self.desk.home.back_mode,1,"Quitter l’écran");ui.selectable_value(&mut self.desk.home.back_mode,2,"Montrer le plan");});
                                ui.label(desk::translated(self.desk.home.english,"Tab et Maj+Tab parcourent les zones. Commande et les flèches vont à la recherche, à la barre, à la colonne et au contenu."));
                                ui.label(desk::translated(self.desk.home.english,"Maintenir Échap ramène à l’accueil."));
                            }
                            9=>{
                                ui.add(egui::Slider::new(&mut self.desk.home.cache,0..=12000).step_by(250.).suffix(" ms").text(desk::translated(self.desk.home.english,"Tampon réseau")));
                                ui.label(desk::translated(self.desk.home.english,"0 pour le choix automatique. Le changement s’applique au prochain flux."));
                                ui.separator();
                                let h=&mut self.desk.home;
                                let en=h.english;
                                ui.heading(if en {"Live TV rewind"}else{"Différé du direct"});
                                ui.horizontal_wrapped(|ui|{
                                    use crate::live::Mode;
                                    for (level,fr,label) in [(Mode::Off,"Désactivé","Off"),(Mode::QuarterHour,"15 minutes","15 minutes"),(Mode::Extended,"Réserve étendue","Extended buffer")]{
                                        persist|=ui.selectable_value(&mut h.live_history,level,if en{label}else{fr}).changed();
                                    }
                                });
                                ui.label(if en {"HTTP MPEG-TS only. Up to 188 MiB in memory, or 376 MiB in extended mode. The buffer clears when you switch channels."}else{"Pour les chaînes HTTP au format .ts. La réserve en mémoire est limitée à 188 Mio ou 376 Mio en mode étendu. Changer de chaîne l’efface."});
                            }
                            10=>{
                                ui.add(egui::Slider::new(&mut self.lib.volume,0..=100).text(desk::translated(self.desk.home.english,"Volume")));
                                ui.add(egui::Slider::new(&mut self.lib.delay_ms,-3000..=3000).suffix(" ms").text(desk::translated(self.desk.home.english,"Décalage audio")));
                                ui.label(desk::translated(self.desk.home.english,"Langues audio et sous-titres"));
                                ui.horizontal_wrapped(|ui|{
                                    ui.add(egui::TextEdit::singleline(&mut self.desk.person.audio).hint_text("fr").char_limit(20));
                                    ui.add(egui::TextEdit::singleline(&mut self.desk.person.sub).hint_text("auto").char_limit(20));
                                });
                                let en=self.desk.home.english;
                                let memory=&mut self.desk.person.track_memory;
                                if !memory.empty() && ui.button(if en {"Forget remembered audio and subtitles"}else{"Oublier les choix audio et sous-titres mémorisés"}).clicked(){
                                    *memory=Default::default();
                                    persist=true;
                                }
                            }
                            _=>{
                                ui.label(format!("{} titres · {} chargements terminés",self.catalog.items.len(),self.year));
                                ui.label(format!("{} favoris · {} progressions",self.lib.favorites.len(),self.lib.history.len()));
                                ui.label(&self.desk.diagnosis);
                                if ui.button(desk::translated(self.desk.home.english,"Tester avec une mire")).clicked(){
                                    if let Ok(url)=fixture(){self.watch(ui.ctx(),Item{title:"Mire locale".into(),id:"local-mire".into(),kind:Kind::Movie,url,..Default::default()},0)}
                                }
                                self.release.panel(ui,self.desk.home.english);
                            }
                        }
                    });
                    persist|=before!=(self.desk.home.grid,self.desk.person.still,self.desk.person.contrast);
                });
            });
        });
        if persist || ui.input(|i| i.pointer.any_released() || i.key_released(Key::Enter)) {
            self.save_library()
        }
    }
    fn preferences(&mut self, ui: &mut Ui) {
        ui.heading(desk::translated(
            self.desk.home.english,
            "Lecture et accessibilité",
        ));
        if !self.desk.person.child {
            ui.checkbox(
                &mut self.desk.home.auto_preview,
                desk::translated(
                    self.desk.home.english,
                    "Aperçu silencieux dans la vignette du direct",
                ),
            );
            if self.desk.home.auto_preview {
                ui.add(
                    egui::Slider::new(&mut self.desk.home.preview_delay, 1..=10)
                        .suffix(" s")
                        .text(desk::translated(
                            self.desk.home.english,
                            "Délai avant l’aperçu",
                        )),
                );
            }
        }
        let p = &mut self.desk.person;
        self.desk.changed |= p.edit_home(ui, self.desk.home.english);
        ui.checkbox(
            &mut self.lib.enhance,
            desk::translated(
                self.desk.home.english,
                "Contraste renforcé en basse définition",
            ),
        );
        ui.checkbox(
            &mut self.desk.home.detail,
            desk::translated(self.desk.home.english, "Netteté douce en basse définition"),
        )
        .on_hover_text(desk::translated(
            self.desk.home.english,
            "Films et séries uniquement. Suspension en cas de ralentissement ou de recalage.",
        ));
        ui.add(
            egui::Slider::new(&mut self.lib.volume, 0..=100)
                .text(desk::translated(self.desk.home.english, "Volume")),
        );
        ui.add(
            egui::Slider::new(&mut self.lib.delay_ms, -3000..=3000)
                .suffix(" ms")
                .text(desk::translated(self.desk.home.english, "Décalage audio")),
        );
        if !p.child {
            ui.add(
                egui::Slider::new(&mut self.desk.home.cache, 0..=12000)
                    .step_by(250.)
                    .suffix(" ms")
                    .text(desk::translated(
                        self.desk.home.english,
                        "Tampon réseau · 0 pour automatique",
                    )),
            );
        }
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut p.audio)
                    .hint_text(desk::translated(self.desk.home.english, "Langue audio"))
                    .char_limit(20),
            );
            ui.add(
                egui::TextEdit::singleline(&mut p.sub)
                    .hint_text(desk::translated(
                        self.desk.home.english,
                        "Langue des sous-titres",
                    ))
                    .char_limit(20),
            );
        });
        ui.checkbox(
            &mut p.spoiler,
            desk::translated(self.desk.home.english, "Masquer les spoilers"),
        );
        ui.checkbox(
            &mut p.contrast,
            desk::translated(self.desk.home.english, "Contraste élevé"),
        );
        ui.checkbox(
            &mut p.still,
            desk::translated(self.desk.home.english, "Réduire les animations"),
        );
        p.scale = p.scale.clamp(100, 160);
        if ui
            .add(
                egui::Slider::new(&mut p.scale, 100..=160)
                    .suffix(" %")
                    .text(desk::translated(self.desk.home.english, "Taille du texte")),
            )
            .drag_stopped()
        {
            ui.ctx().set_zoom_factor(p.scale as f32 / 100.);
        }
        if ui
            .button(desk::translated(
                self.desk.home.english,
                "Enregistrer les préférences",
            ))
            .clicked()
        {
            self.save_library();
        }
        ui.separator();
        ui.label(desk::translated(self.desk.home.english,"Navigation · Tab bascule entre le dock et la grille. Entrée ouvre un titre. Échap revient en arrière. Maintenir Échap ramène à l’accueil."));
        ui.label(desk::translated(self.desk.home.english,"Lecture · Espace pour la pause, F pour le plein écran, M pour le son, R pour recaler le flux, flèches pour naviguer."));
        ui.label(desk::translated(
            self.desk.home.english,
            "Clic droit sur une vignette pour gérer un titre ou ouvrir sa fiche.",
        ));
    }
    fn appearance(&mut self, ui: &mut Ui) {
        let u = chrome::unit(ui.ctx().screen_rect().size());
        let h = &mut self.desk.home;
        if self.desk.settings == 2 {
            ui.heading(desk::translated(h.english, "Disposition du dock"));
            ui.horizontal(|ui| {
                for (i, name) in ["Bas", "Haut", "Gauche", "Droite"].iter().enumerate() {
                    ui.selectable_value(&mut h.edge, i, desk::translated(h.english, name));
                }
            });
            ui.checkbox(
                &mut h.hide_bar,
                desk::translated(h.english, "Masquer le dock hors de l’accueil"),
            );
            ui.checkbox(
                &mut h.recent_off,
                desk::translated(h.english, "Masquer les titres récents"),
            );
            ui.heading(desk::translated(h.english, "Agrandissement au survol"));
            ui.horizontal_wrapped(|ui| {
                for (i, label) in ["Aucun", "Léger", "Normal", "Fort", "Maximal"]
                    .into_iter()
                    .enumerate()
                {
                    ui.selectable_value(&mut h.zoom, i, desk::translated(h.english, label));
                }
            });
            ui.heading(desk::translated(h.english, "Sélection"));
            ui.horizontal_wrapped(|ui| {
                for (i, label) in ["Contour", "Halo", "Soulevé"].into_iter().enumerate() {
                    ui.selectable_value(&mut h.focus, i, desk::translated(h.english, label));
                }
            });
            ui.label(desk::translated(
                h.english,
                "Glissez les icônes du dock pour les réordonner.",
            ));
            if ui
                .button(desk::translated(h.english, "Rétablir l’ordre"))
                .clicked()
            {
                h.order = (1..=6).collect();
            }
        } else {
            let en = h.english;
            let tx = |s: &'static str| desk::translated(en, s);
            let panel = egui::Frame::NONE
                .inner_margin((23. * u) as i8)
                .corner_radius(26. * u)
                .fill(Color::from_black_alpha(84))
                .stroke(egui::Stroke::new(1., Color::WHITE.gamma_multiply(0.13)));
            let caption = |ui: &mut Ui, title: &'static str, help: &'static str| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing = egui::vec2(12., 9.) * u;
                ui.label(
                    RichText::new(tx(title))
                        .font(chrome::bold(28. * u))
                        .color(Color::WHITE),
                );
                ui.label(
                    RichText::new(tx(help))
                        .size(22. * u)
                        .color(Color::WHITE.gamma_multiply(0.8)),
                );
                ui.add_space(3. * u);
                ui.separator();
                ui.add_space(3. * u);
            };
            let choice = |ui: &mut Ui, title: &'static str, active: bool, check: bool| {
                let title = tx(title);
                let name = if check && active {
                    format!("{title}  ✓")
                } else {
                    title.into()
                };
                let cyan = Color::from_rgb(83, 211, 242);
                ui.add(
                    egui::Button::new(RichText::new(name).font(if check {
                        chrome::bold(19. * u)
                    } else if active {
                        chrome::bold(21. * u)
                    } else {
                        egui::FontId::proportional(21. * u)
                    }))
                    .corner_radius(23. * u)
                    .min_size(egui::vec2(80., if check { 41. } else { 47. }) * u)
                    .fill(if active {
                        cyan.gamma_multiply(0.34)
                    } else {
                        Color::WHITE.gamma_multiply(0.08)
                    })
                    .stroke(egui::Stroke::new(
                        1.,
                        if active {
                            cyan
                        } else {
                            Color::WHITE.gamma_multiply(0.18)
                        },
                    )),
                )
                .clicked()
            };
            let try_studio = |ui: &mut Ui, art: &mut art::Art| {
                let title = tx("Essayer en plein écran");
                ui.horizontal(|ui| {
                    let (r, response) =
                        ui.allocate_exact_size(egui::vec2(66., 52.) * u, egui::Sense::click());
                    let p = ui.painter();
                    let color = Color::from_rgb(83, 211, 242);
                    p.rect(
                        r,
                        18. * u,
                        color.gamma_multiply(if response.hovered() { 0.6 } else { 0.33 }),
                        egui::Stroke::new(1., Color::WHITE.gamma_multiply(0.25)),
                        egui::StrokeKind::Inside,
                    );
                    if let Some(t) = art.symbol(ui.ctx(), 34) {
                        art::paint(p, r.shrink(14. * u), t, false);
                    } else {
                        p.text(
                            r.center(),
                            egui::Align2::CENTER_CENTER,
                            "↗",
                            chrome::bold(24. * u),
                            Color::WHITE,
                        );
                    }
                    response
                        .union(
                            ui.add(
                                egui::Label::new(RichText::new(title).size(22. * u))
                                    .sense(egui::Sense::click()),
                            ),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                })
                .inner
            };
            let gap = |ui: &mut Ui| ui.add_space(12. * u);
            panel.show(ui, |ui| {
                caption(ui, "Langue", "La langue des menus et des messages.");
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 9. * u;
                    for (n, title) in ["Langue de l’appareil", "English", "Français"]
                        .iter()
                        .enumerate()
                    {
                        let selected = if h.device_language {
                            0
                        } else if h.english {
                            1
                        } else {
                            2
                        };
                        if choice(ui, title, n == selected, true) {
                            h.device_language = n == 0;
                            h.english = n == 1 || (n == 0 && device_english());
                        }
                    }
                });
            });
            gap(ui);
            panel.show(ui,|ui|{
                caption(ui,"Couleur de la sélection","Le cadre de la chaîne, de la jaquette ou du bouton sélectionnés, sur tous les écrans.");
                ui.horizontal_wrapped(|ui|{
                    for (n,name) in ["Rouge","Orange","Jaune","Vert","Bleu","Violet","Rose","Blanc"].iter().enumerate(){
                        let (r,resp)=ui.allocate_exact_size(egui::vec2(124.,105.)*u,egui::Sense::click());
                        let p=ui.painter();
                        let selected=h.selection==n;
                        p.rect_filled(r,18.*u,Color::WHITE.gamma_multiply(if resp.hovered()||selected{0.14}else{0.05}));
                        let sample=egui::Rect::from_center_size(r.center_top()+egui::vec2(0.,36.)*u,egui::vec2(83.,48.)*u);
                        p.rect(sample,9.*u,Color::from_black_alpha(141),egui::Stroke::new(5.3*u,chrome::selection(n)),egui::StrokeKind::Inside);
                        let title=tx(name);
                        p.text(r.center_bottom()-egui::vec2(0.,24.*u),egui::Align2::CENTER_CENTER,if selected{format!("{title}  ✓")}else{title.into()},if selected{chrome::bold(19.*u)}else{egui::FontId::proportional(19.*u)},Color::WHITE);
                        if resp.clicked(){h.selection=n;}
                    }
                });
            });
            gap(ui);
            panel.show(ui,|ui|{
                caption(ui,"Thème","L’apparence du dock et des fenêtres, sur tous les écrans ou écran par écran.");
                if try_studio(ui,&mut self.desk.art){self.studio.open_shelf(h,true);}
                if !h.themes.is_empty(){
                    let overrides=h.themes.iter().filter_map(|(i,n)|Some(format!("{} ({})",tx(NAMES.get(*i)?),tx(THEMES.get(*n)?)))).collect::<Vec<_>>().join(", ");
                    if choice(ui,"Le même thème sur tous les écrans",false,false){h.themes.clear();}
                    ui.label(format!("{} {overrides}",tx("Gardent leur propre thème :")));
                }
                ui.add_space(5.*u);
                ui.label(RichText::new(tx("Le thème habille")).size(22.*u));
                ui.horizontal_wrapped(|ui|{
                    for (idx,name) in ["Le dock et les fenêtres","Le dock seulement","Les fenêtres seulement"].iter().enumerate(){
                        if choice(ui,name,h.theme_target==idx,false){h.theme_target=idx;}
                    }
                });
                let scope=match h.theme_target{
                    1=>"Les fenêtres gardent le verre de l’application.",
                    2=>"Le dock garde le verre de l’application. Verre et Sans fond y laissent aussi les fenêtres.",
                    _=>"Verre et Sans fond laissent aux fenêtres le verre de l’application."
                };
                ui.label(RichText::new(tx(scope)).size(18.*u).color(Color::LIGHT_GRAY));
                for (title,start,count) in studio::FAMILIES{
                    ui.add_space(8.*u);
                    ui.label(RichText::new(tx(title)).font(chrome::bold(22.*u)).color(Color::LIGHT_GRAY));
                    let width=((ui.available_width()-4.*12.*u)/5.).max(216.*u);
                    ui.horizontal_wrapped(|ui|{
                        for (n,name) in THEMES.iter().enumerate().skip(start).take(count){
                            let (r,resp)=ui.allocate_exact_size(egui::vec2(width,136.*u),egui::Sense::click());
                            let p=ui.painter();
                            let selected=h.theme==n;
                            let cyan=Color::from_rgb(83,211,242);
                            p.rect(r,17.*u,Color::WHITE.gamma_multiply(if selected||resp.hovered(){0.15}else{0.06}),egui::Stroke::new(1.,if selected{cyan}else{Color::WHITE.gamma_multiply(0.11)}),egui::StrokeKind::Inside);
                            let sample=egui::Rect::from_min_size(r.min+egui::vec2(13.,12.)*u,egui::vec2(164.,68.)*u);
                            studio::dock_sample(&mut self.desk.art,p,sample,n,3,1,h);
                            if selected{
                                p.text(r.right_top()+egui::vec2(-21.,25.)*u,egui::Align2::CENTER_CENTER,"✓",chrome::bold(23.*u),cyan);
                            }
                            p.text(r.left_bottom()+egui::vec2(13.,-29.)*u,egui::Align2::LEFT_CENTER,tx(name),chrome::bold(20.*u),Color::WHITE);
                            if resp.on_hover_text(tx(studio::description(true,n))).clicked(){h.theme=n;}
                        }
                    });
                }
            });
            gap(ui);
            panel.show(ui, |ui| {
                caption(
                    ui,
                    "Fonds d’écran",
                    "Les images derrière chaque écran, seules ou en diaporama.",
                );
                let current = studio::name(false, h.scene.min(art::SCENES.len() + 1));
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(tx(current)).size(20. * u));
                    if try_studio(ui, &mut self.desk.art) {
                        self.studio.open_shelf(h, false);
                    }
                    if !h.scenes.is_empty() && choice(ui, "Le même partout", false, false) {
                        h.inherit(studio::ALL, false);
                    }
                });
            });
            gap(ui);
            panel.show(ui,|ui|{
                caption(ui,"Couleurs des écrans","La couleur des repères de chaque écran (titres, barres, touches) et celle de son fond quand il n’a pas d’image.");
                for i in [2,3,1]{
                    ui.label(RichText::new(tx(NAMES[i])).font(chrome::bold(21.*u)));
                    ui.horizontal_wrapped(|ui|{
                        for (n,(title,_,accent)) in PALETTES.iter().enumerate(){
                            if choice(ui,title,h.environments.get(&i).copied().unwrap_or_default()==n,false){
                                h.environments.insert(i,n);
                                h.accents.insert(i,*accent);
                            }
                        }
                        let mut rgb=h.accents.get(&i).copied().unwrap_or(PALETTES[0].2);
                        if ui.color_edit_button_srgb(&mut rgb).changed(){h.accents.insert(i,rgb);}
                    });
                }
            });
            gap(ui);
            panel.show(ui,|ui|{
                caption(ui,"Image du titre","Derrière le film ou la série sélectionnés, leur image remplit l’écran. Elle est assombrie là où se lisent la fiche, le haut de l’écran et les titres, davantage sur une image claire.");
                ui.add_enabled_ui(!h.hide_artwork,|ui|{
                    ui.label(tx("Assombrissement"));
                    ui.horizontal_wrapped(|ui|{
                        for (level,fr,eng) in backdrop::Shade::LEVELS{
                            if choice(ui,if en{eng}else{fr},h.shade==level,false){h.shade=level;}
                        }
                    });
                });
            });
            gap(ui);
            panel.show(ui,|ui|{
                caption(ui,"Fiches et jaquettes","La fiche des films et séries présente la description, la boîte du titre, la lecture et les favoris.");
                let mut covers = !h.hide_artwork;
                if ui.checkbox(&mut covers,tx("Afficher les jaquettes")).changed(){h.hide_artwork = !covers;}
                let mut lookup = !h.no_trailer_search;
                if ui.checkbox(&mut lookup,tx("Chercher les bandes-annonces en ligne")).changed(){h.no_trailer_search = !lookup;}
                if !self.desk.transient && !self.desk.person.child {
                    let t = |fr: &'static str, eng: &'static str| if en { eng } else { fr };
                    ui.weak(t("La recherche en ligne transmet le titre, l’année, les identifiants du film et les noms des interprètes aux services de fiches et de bandes-annonces. La clé TMDB facultative est conservée dans le trousseau de cet appareil.",
                        "Online searches share the title, year, movie IDs and cast names with metadata and trailer services. Your optional TMDB key is stored in this device’s keychain."));
                    ui.horizontal_wrapped(|ui|{
                        let field = ui.add(egui::TextEdit::singleline(&mut self.tmdb_input)
                            .password(true).hint_text(t("Clé API The Movie Database (TMDB)", "The Movie Database API key (TMDB)"))
                            .char_limit(64).desired_width(355. * u));
                        let save = ui.add_enabled(!self.tmdb_input.trim().is_empty(), egui::Button::new(t("Enregistrer", "Save"))).clicked()
                            || field.lost_focus() && ui.input(|i|i.key_pressed(egui::Key::Enter)) && !self.tmdb_input.trim().is_empty();
                        let remove = h.tmdb && ui.button(t("Effacer","Clear")).clicked();
                        if save || remove {
                            let draft = std::mem::take(&mut self.tmdb_input);
                            match storage::save_tmdb((!remove).then_some(draft.as_str())) {
                                Ok(()) => {
                                    h.tmdb = !remove;
                                    self.desk.changed = true;
                                    self.tmdb_status.clear();
                                }
                                Err(e) => self.tmdb_status = e,
                            }
                        }
                        if !self.tmdb_status.is_empty() {
                            ui.label(&self.tmdb_status);
                        } else if h.tmdb {
                            ui.label(t("Clé TMDB enregistrée","TMDB key saved"));
                        }
                    });
                }
                ui.checkbox(&mut h.grid,tx("Affichage en grille"));
                ui.checkbox(&mut h.show_titles,tx("Titres sous les jaquettes"));
                ui.horizontal_wrapped(|ui|{
                    for (n,t) in ["Automatique","DVD","VHS"].iter().enumerate(){
                        if choice(ui,t,n==h.case_format,false){h.case_format=n;}
                    }
                    ui.checkbox(&mut h.collector,tx("Collector"));
                });
            });
            gap(ui);
            panel.show(ui, |ui| {
                caption(
                    ui,
                    "Télécommande à l’écran",
                    "La télécommande dessinée sur le catalogue, et son allure.",
                );
                ui.checkbox(&mut h.remote, tx("Afficher la télécommande virtuelle"));
                ui.horizontal(|ui| {
                    if choice(ui, "Noire tactile", !h.silver_remote, false) {
                        h.silver_remote = false;
                    }
                    if choice(ui, "Aluminium", h.silver_remote, false) {
                        h.silver_remote = true;
                    }
                });
            });
            gap(ui);
            panel.show(ui, |ui| {
                caption(
                    ui,
                    "Apparence par défaut",
                    "Réinitialiser l’apparence de tous les écrans.",
                );
                if choice(ui, "Apparence par défaut", false, false) {
                    reset_appearance(h);
                    self.cycle = Default::default();
                }
            });
        }
        if ui
            .button(desk::translated(self.desk.home.english, "Enregistrer"))
            .clicked()
        {
            self.save_library()
        }
    }
    fn family(&mut self, ui: &mut Ui) {
        ui.heading(desk::translated(
            self.desk.home.english,
            "Profils de la famille",
        ));
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.desk.rename)
                    .char_limit(32)
                    .hint_text(desk::translated(self.desk.home.english, "Nom de ce profil")),
            );
            if ui
                .button(desk::translated(self.desk.home.english, "Renommer"))
                .clicked()
            {
                let old = self.profiles.current().to_string();
                match self.profiles.rename(&self.desk.rename) {
                    Ok(()) => {
                        self.desk.home.people.remove(&old);
                        self.desk.rename.clear();
                        self.save_library()
                    }
                    Err(e) => self.notice = e.into(),
                }
            }
        });
        ui.small(desk::translated(
            self.desk.home.english,
            "Le code parental sert à sortir d’un profil enfant.",
        ));
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.desk.secret)
                    .password(true)
                    .hint_text(desk::translated(self.desk.home.english, "4 à 12 chiffres"))
                    .char_limit(12),
            );
            if ui
                .button(if self.desk.home.lock.is_some() {
                    "Changer le code"
                } else {
                    "Créer un code"
                })
                .clicked()
            {
                match ParentLock::new(&std::mem::take(&mut self.desk.secret)) {
                    Ok(p) => {
                        self.desk.home.lock = Some(p);
                        self.save_library()
                    }
                    Err(e) => self.notice = e.into(),
                }
            }
        });
        if self.desk.home.lock.is_some() {
            ui.small(desk::translated(
                self.desk.home.english,
                "Un enfant n’accède qu’aux titres autorisés depuis la fiche d’un adulte.",
            ));
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.new_profile)
                        .char_limit(32)
                        .hint_text(desk::translated(self.desk.home.english, "Nom de l’enfant")),
                );
                if ui
                    .button(desk::translated(
                        self.desk.home.english,
                        "Ajouter un profil enfant",
                    ))
                    .clicked()
                {
                    let name = std::mem::take(&mut self.new_profile).trim().to_owned();
                    let old = self.profiles.current().to_owned();
                    if self.profiles.get(&name).is_none() && self.profiles.select(&name).is_ok() {
                        self.desk.home.people.insert(
                            name,
                            personal::Person {
                                child: true,
                                ..Default::default()
                            },
                        );
                        let _ = self.profiles.select(&old);
                        self.save_library();
                    } else {
                        self.notice = "Nom invalide, déjà pris ou limite atteinte.".into()
                    }
                }
            });
        }
        let mut remove = None;
        for name in self
            .profiles
            .names()
            .filter(|n| *n != self.profiles.current())
        {
            ui.horizontal(|ui| {
                ui.label(name);
                if let Some(p) = self.desk.home.people.get_mut(name) {
                    if self.desk.home.lock.is_some()
                        && ui
                            .checkbox(
                                &mut p.child,
                                desk::translated(self.desk.home.english, "Enfant"),
                            )
                            .changed()
                    {
                        self.desk.changed = true;
                    }
                    if p.child {
                        ui.label(format!("{} autorisations", p.allowed.len()));
                    }
                }
                if self.desk.pending_delete.as_deref() == Some(name) {
                    if ui
                        .button(desk::translated(
                            self.desk.home.english,
                            "Confirmer la suppression",
                        ))
                        .clicked()
                    {
                        remove = Some(name.to_string());
                    }
                    if ui
                        .button(desk::translated(self.desk.home.english, "Annuler"))
                        .clicked()
                    {
                        self.desk.pending_delete = None;
                    }
                } else if ui
                    .button(desk::translated(self.desk.home.english, "Supprimer"))
                    .clicked()
                {
                    self.desk.pending_delete = Some(name.into());
                }
            });
        }
        if let Some(name) = remove {
            self.profiles.remove(&name);
            self.desk.home.people.remove(&name);
            self.desk.pending_delete = None;
            self.save_library()
        }
    }
    fn sources(&mut self, ui: &mut Ui) {
        if self.desk.store.is_some() || self.import.is_some() {
            ui.spinner();
            return;
        }
        if ui
            .button(desk::translated(self.desk.home.english, "Nouvelle source"))
            .clicked()
        {
            self.loading_form = true;
            self.desk.name.clear();
            self.desk.remember = false;
            self.desk.updating = None;
        }
        if self.desk.transient {
            return;
        }
        #[cfg(target_os = "macos")]
        self.original_source_button(ui);
        for src in self.desk.home.sources.clone() {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{} · {} titres", src.name, src.titles));
                if ui
                    .button(desk::translated(self.desk.home.english, "Ouvrir"))
                    .clicked()
                {
                    self.saved_source(ui.ctx(), src.id.clone())
                }
                let mut startup = self.desk.home.startup == src.id;
                if ui
                    .checkbox(
                        &mut startup,
                        desk::translated(self.desk.home.english, "Au démarrage"),
                    )
                    .changed()
                {
                    self.desk.home.startup = if startup {
                        src.id.clone()
                    } else {
                        String::new()
                    };
                    self.desk.changed = true
                }
                if ui
                    .button(desk::translated(self.desk.home.english, "Modifier"))
                    .clicked()
                {
                    match storage::edit(&src.id) {
                        Ok(source) => {
                            self.desk.name = src.name.clone();
                            self.desk.updating = Some(src.id.clone());
                            self.desk.remember = true;
                            match source {
                                Source::Playlist(p) => {
                                    self.xtream = false;
                                    self.address = p;
                                }
                                Source::Xtream {
                                    server,
                                    username,
                                    password,
                                } => {
                                    self.xtream = true;
                                    self.address = server;
                                    self.user = username;
                                    self.password = password;
                                }
                            }
                            self.loading_form = true;
                        }
                        Err(e) => self.notice = e,
                    }
                }
                let confirm = self.desk.pending_delete.as_deref() == Some(&src.id);
                if ui
                    .button(if confirm {
                        "Confirmer l’oubli"
                    } else {
                        "Oublier"
                    })
                    .clicked()
                {
                    if !confirm {
                        self.desk.pending_delete = Some(src.id.clone());
                        return;
                    }
                    if let Err(e) = storage::forget(&src.id) {
                        self.notice = e;
                        return;
                    }
                    self.desk.home.sources.retain(|s| s.id != src.id);
                    if self.desk.home.startup == src.id {
                        self.desk.home.startup.clear();
                    }
                    if self.source.as_ref().is_some_and(|s| s.id() == src.id) {
                        self.source = None;
                        self.desk.person.active_source.clear();
                        self.desk.transfer = Default::default();
                        self.catalog = Catalog::default();
                        self.guide = None;
                        self.epg = Default::default();
                        self.schedule = None;
                        self.desk.index(&self.catalog);
                        self.go(0);
                    }
                    self.desk.pending_delete = None;
                    self.save_library();
                }
            });
        }
        ui.separator();
        ui.heading(desk::translated(self.desk.home.english, "Guide XMLTV"));
        ui.add(
            egui::TextEdit::singleline(&mut self.desk.guide_url)
                .password(true)
                .hint_text(desk::translated(
                    self.desk.home.english,
                    "URL XMLTV ou fichier local",
                )),
        );
        if ui
            .button(desk::translated(
                self.desk.home.english,
                "Charger pour cette session",
            ))
            .clicked()
        {
            let url = std::mem::take(&mut self.desk.guide_url);
            self.epg.manual = Some(url);
            self.reload_xml(ui.ctx());
        }
        if self.epg.manual.is_some()
            && ui
                .button(self.desk.t("Revenir au guide de la source"))
                .clicked()
        {
            self.epg.manual = None;
            self.guide = None;
            self.reload_xml(ui.ctx());
        }
        if self.epg.xml_error {
            ui.label(
                self.desk
                    .t("Guide indisponible. Les chaînes restent accessibles."),
            );
        }
        if let Some(g) = self.guide.as_ref() {
            ui.label(format!(
                "{} · {}",
                self.desk.t("Guide TV"),
                g.schedules.len()
            ));
        } else if matches!(self.source, Some(Source::Xtream { .. })) {
            ui.label(self.desk.t("Guide Xtream à la demande"));
        }
    }
    fn shelves(&mut self, ui: &mut Ui) {
        ui.heading(desk::translated(
            self.desk.home.english,
            "Listes et collections",
        ));
        ui.add(
            egui::TextEdit::singleline(&mut self.desk.draft)
                .char_limit(60)
                .hint_text(desk::translated(self.desk.home.english, "Nom de la liste")),
        );
        ui.add(
            egui::TextEdit::singleline(&mut self.desk.automatic).hint_text(desk::translated(
                self.desk.home.english,
                "Recherche automatique facultative",
            )),
        );
        egui::ComboBox::from_id_salt("parent")
            .selected_text(if self.desk.group_name.is_empty() {
                "Au premier niveau"
            } else {
                &self.desk.group_name
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(
                    &mut self.desk.group_name,
                    String::new(),
                    "Au premier niveau",
                );
                for s in &self.desk.person.shelves {
                    if s.dock {
                        ui.selectable_value(&mut self.desk.group_name, s.title.clone(), &s.title);
                    }
                }
            });
        ui.horizontal(|ui| {
            for (name, dock) in [("Créer une liste", false), ("Ajouter au dock", true)] {
                if ui.button(name).clicked() {
                    let name = self.desk.draft.clone();
                    let query = self.desk.automatic.clone();
                    let parent = if dock {
                        self.desk.group_name.clone()
                    } else {
                        String::new()
                    };
                    match self.desk.new_shelf(&name, dock, &query, parent) {
                        Ok(_) => {
                            self.desk.draft.clear();
                            self.desk.automatic.clear();
                            self.desk.group_name.clear();
                            self.desk.changed = true
                        }
                        Err(e) => self.notice = e,
                    }
                }
            }
        });
        let mut open = None;
        let mut move_to = None;
        let mut remove = None;
        let mut change_parent = None;
        let parents: Vec<_> = self
            .desk
            .person
            .shelves
            .iter()
            .filter(|s| s.dock)
            .map(|s| s.title.clone())
            .collect();
        for (n, s) in self.desk.person.shelves.iter_mut().enumerate() {
            ui.push_id(n, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.button(&s.title).clicked() {
                        open = Some(n)
                    }
                    self.desk.changed |= ui
                        .checkbox(
                            &mut s.dock,
                            desk::translated(self.desk.home.english, "Dock"),
                        )
                        .changed();
                    if ui
                        .button(desk::translated(self.desk.home.english, "Renommer"))
                        .clicked()
                    {
                        self.desk.shelf_edit = Some((n, s.title.clone()))
                    }
                    if s.dock {
                        let label = art::FOLDERS
                            .iter()
                            .find(|f| f.0 == s.symbol)
                            .map_or("Aperçu des titres", |f| f.1);
                        egui::ComboBox::from_id_salt(("symbol", n))
                            .selected_text(label)
                            .show_ui(ui, |ui| {
                                self.desk.changed |= ui
                                    .selectable_value(
                                        &mut s.symbol,
                                        String::new(),
                                        "Aperçu des titres",
                                    )
                                    .changed();
                                for (symbol, name) in art::FOLDERS {
                                    self.desk.changed |= ui
                                        .selectable_value(&mut s.symbol, symbol.into(), name)
                                        .changed();
                                }
                            });
                        egui::ComboBox::from_id_salt(("parent", n))
                            .selected_text(if s.parent.is_empty() {
                                "Au premier niveau"
                            } else {
                                &s.parent
                            })
                            .show_ui(ui, |ui| {
                                if ui
                                    .button(desk::translated(
                                        self.desk.home.english,
                                        "Au premier niveau",
                                    ))
                                    .clicked()
                                {
                                    change_parent = Some((n, String::new()));
                                    ui.close_menu();
                                }
                                for p in &parents {
                                    if p != &s.title && ui.button(p).clicked() {
                                        change_parent = Some((n, p.clone()));
                                        ui.close_menu();
                                    }
                                }
                            });
                    }
                    if n > 0 && ui.button("↑").clicked() {
                        move_to = Some(n)
                    }
                    if ui
                        .button(desk::translated(self.desk.home.english, "Retirer"))
                        .clicked()
                    {
                        remove = Some(n)
                    }
                });
                ui.collapsing(
                    desk::translated(self.desk.home.english, "Filtres et ordre"),
                    |ui| {
                        if s.smart() {
                            let mut enabled = !s.disabled;
                            if ui
                                .checkbox(
                                    &mut enabled,
                                    desk::translated(
                                        self.desk.home.english,
                                        "Activer la sélection",
                                    ),
                                )
                                .changed()
                            {
                                s.disabled = !enabled;
                                self.desk.changed = true;
                            }
                            ui.horizontal_wrapped(|ui| {
                                for (value, label) in
                                    [("movie", "Films"), ("series", "Séries"), ("live", "Direct")]
                                {
                                    self.desk.changed |= ui
                                        .selectable_value(&mut s.kind, value.into(), label)
                                        .changed();
                                }
                            });
                            ui.horizontal_wrapped(|ui| {
                                for (value, label) in [
                                    ("provider", "Ordre du catalogue"),
                                    ("recent", "Récents"),
                                    ("name", "Nom"),
                                ] {
                                    self.desk.changed |= ui
                                        .selectable_value(&mut s.order, value.into(), label)
                                        .changed();
                                }
                            });
                            let current = &self.desk.person.active_source;
                            ui.horizontal_wrapped(|ui| {
                                self.desk.changed |= ui
                                    .selectable_value(
                                        &mut s.scope,
                                        String::new(),
                                        "Toutes les sources",
                                    )
                                    .changed();
                                if !current.is_empty() {
                                    self.desk.changed |= ui
                                        .selectable_value(
                                            &mut s.scope,
                                            current.clone(),
                                            "Source ouverte",
                                        )
                                        .changed();
                                }
                                if !s.scope.is_empty() && *current != s.scope {
                                    ui.label(desk::translated(
                                        self.desk.home.english,
                                        "Associée à une autre source",
                                    ));
                                }
                            });
                            ui.horizontal_wrapped(|ui| {
                                self.desk.changed |= ui
                                    .add(
                                        egui::TextEdit::singleline(&mut s.genre)
                                            .char_limit(100)
                                            .desired_width(140.)
                                            .hint_text(desk::translated(
                                                self.desk.home.english,
                                                "Genre",
                                            )),
                                    )
                                    .changed();
                                self.desk.changed |= ui
                                    .add(
                                        egui::TextEdit::singleline(&mut s.person)
                                            .char_limit(100)
                                            .desired_width(170.)
                                            .hint_text(desk::translated(
                                                self.desk.home.english,
                                                "Personne dans la fiche",
                                            )),
                                    )
                                    .changed();
                            });
                            ui.horizontal_wrapped(|ui| {
                                ui.label(desk::translated(
                                    self.desk.home.english,
                                    "Durée connue en minutes",
                                ));
                                self.desk.changed |= ui
                                    .add(
                                        egui::DragValue::new(&mut s.min_minutes)
                                            .range(0..=1440)
                                            .prefix("De "),
                                    )
                                    .changed();
                                self.desk.changed |= ui
                                    .add(
                                        egui::DragValue::new(&mut s.max_minutes)
                                            .range(0..=1440)
                                            .prefix("À "),
                                    )
                                    .changed();
                            });
                            ui.collapsing(
                                format!(
                                    "Langues et régions · {}",
                                    if s.languages.is_empty() {
                                        "Toutes".into()
                                    } else {
                                        s.languages.join(", ")
                                    }
                                ),
                                |ui| {
                                    let mut codes: BTreeSet<_> = self
                                        .desk
                                        .codes
                                        .iter()
                                        .copied()
                                        .map(str::to_string)
                                        .collect();
                                    codes.extend(s.languages.iter().cloned());
                                    ui.horizontal_wrapped(|ui| {
                                        for code in codes {
                                            let label = if s.kind == "live" {
                                                dock_core::country_name(&code)
                                            } else {
                                                dock_core::language_name(&code)
                                            };
                                            let mut selected = s.languages.contains(&code);
                                            if ui.checkbox(&mut selected, label).changed() {
                                                if selected {
                                                    s.languages.push(code)
                                                } else {
                                                    s.languages.retain(|v| v != &code)
                                                }
                                                self.desk.changed = true;
                                            }
                                        }
                                    });
                                },
                            );
                            ui.label(desk::translated(self.desk.home.english, "Texte recherché"));
                            self.desk.changed |= ui.text_edit_singleline(&mut s.query).changed();
                            for (label, k) in [
                                ("Tout", "any"),
                                ("À voir", "unseen"),
                                ("En cours", "progress"),
                                ("Vu", "seen"),
                            ] {
                                self.desk.changed |= ui
                                    .selectable_value(&mut s.watched, k.into(), label)
                                    .changed();
                            }
                            ui.horizontal(|ui| {
                                self.desk.changed |= ui
                                    .add(
                                        egui::DragValue::new(&mut s.min_year)
                                            .range(0..=2200)
                                            .prefix("De "),
                                    )
                                    .changed();
                                self.desk.changed |= ui
                                    .add(
                                        egui::DragValue::new(&mut s.max_year)
                                            .range(0..=2200)
                                            .prefix("À "),
                                    )
                                    .changed();
                            });
                        } else {
                            let mut up = None;
                            for (idx, id) in s.items.iter().enumerate() {
                                if let Some(i) = self.desk.by_id.get(id) {
                                    if ui
                                        .button(format!("↑  {}", self.catalog.items[*i].title))
                                        .clicked()
                                        && idx > 0
                                    {
                                        up = Some(idx)
                                    }
                                }
                            }
                            if let Some(i) = up {
                                s.items.swap(i - 1, i);
                                self.desk.changed = true;
                            }
                        }
                    },
                );
            });
        }
        if let Some((n, parent)) = change_parent {
            if self.desk.person.move_shelf(n, parent) {
                self.desk.changed = true
            } else {
                self.notice = "Dossier parent non valide ou plus de quatre niveaux.".into()
            }
        }
        if let Some((n, mut title)) = self.desk.shelf_edit.take() {
            let mut finished = false;
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut title);
                if ui
                    .button(desk::translated(self.desk.home.english, "Valider le nom"))
                    .clicked()
                {
                    if self.desk.person.rename_shelf(n, &title) {
                        self.desk.changed = true;
                        finished = true
                    } else {
                        self.notice = "Choisissez un nom de liste distinct.".into()
                    }
                }
                finished |= ui
                    .button(desk::translated(self.desk.home.english, "Annuler"))
                    .clicked();
            });
            if !finished && remove.is_none() && move_to.is_none() {
                self.desk.shelf_edit = Some((n, title));
            }
        }
        if let Some(n) = open {
            self.open_shelf(n)
        }
        if let Some(n) = move_to {
            self.desk.person.shelves.swap(n - 1, n);
            self.desk.changed = true
        }
        if let Some(n) = remove {
            let old = self.desk.person.shelves.remove(n);
            for s in &mut self.desk.person.shelves {
                if s.parent == old.title {
                    s.parent = old.parent.clone()
                }
            }
            self.desk.changed = true
        }
        ui.separator();
        if ui
            .button(desk::translated(
                self.desk.home.english,
                "Réafficher tous les titres et catégories masqués",
            ))
            .clicked()
        {
            self.epg.permissions_changed(&self.catalog);
            self.desk.person.hidden.clear();
            self.desk.person.hidden_groups.clear();
            self.desk.person.groups_by_source.clear();
            self.desk.home_index(&self.catalog);
            self.filter();
            self.save_library();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_original_dock_looks_persist_without_changing_the_edge_or_magnification() {
        for focus in 0..3 {
            for edge in 0..4 {
                let profile = personal::Home {
                    focus,
                    edge,
                    zoom: 4,
                    ..Default::default()
                };
                let saved = serde_json::to_vec(&profile).unwrap();
                let restored: personal::Home = serde_json::from_slice(&saved).unwrap();
                assert_eq!(
                    (restored.focus, restored.edge, restored.zoom),
                    (focus, edge, 4)
                );
            }
        }
        for word in ["Contour", "Halo", "Soulevé"] {
            assert_ne!(desk::translated(true, word), word);
        }
    }
    #[test]
    fn reset_keeps_profiles_dock_order_and_language() {
        let mut h = personal::Home {
            order: vec![4, 1, 2, 3, 5, 6],
            english: true,
            selection: 5,
            scene: 7,
            theme: 11,
            collector: true,
            display: 2,
            spacing: 2,
            show_titles: true,
            hide_artwork: true,
            ..Default::default()
        };
        h.themes.insert(4, 17);
        h.environments.insert(3, 5);
        h.people.insert("parent".into(), Default::default());
        reset_appearance(&mut h);
        assert!(h.english && h.people.contains_key("parent"));
        assert_eq!(h.order[0], 4);
        assert_eq!(
            (h.grid, h.display, h.spacing, h.show_titles),
            (true, 0, 0, false)
        );
        assert_eq!(h.focus, 1);
        assert_eq!((h.selection, h.theme, h.scene), (0, 0, 0));
        assert!(
            h.themes.is_empty() && h.environments.is_empty() && !h.collector && !h.hide_artwork
        );
    }
}
