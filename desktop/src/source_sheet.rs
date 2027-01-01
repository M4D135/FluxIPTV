//! Desktop counterpart of AddSourceSheet. Each tab has its own draft so
//! switching input methods never puts credentials in another address field.
use super::*;
use dock_core::folder::{Category, Folder};
use egui::{vec2, Align, Id, Layout, Rect, Stroke, StrokeKind};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Mode {
    #[default]
    Xtream,
    Url,
    Local,
}

#[derive(Default)]
pub(super) struct Draft {
    mode: Mode,
    chosen: bool,
    network: bool,
    folder: Folder,
    server: String,
    username: String,
    password: String,
    url: String,
    path: String,
    reveal: bool,
}

impl Draft {
    pub fn edit(source: Source) -> Self {
        if let Source::Playlist(raw) = &source {
            if let Some((folder, network, path)) = Folder::decode(raw) {
                return Self {
                    mode: Mode::Local,
                    chosen: true,
                    network,
                    folder,
                    path: path.into(),
                    ..Default::default()
                };
            }
        }
        match source {
            Source::Xtream {
                server,
                username,
                password,
            } => Self {
                server,
                username,
                password,
                ..Self::default()
            },
            Source::Playlist(url) if url.starts_with("https://") || url.starts_with("http://") => {
                Self {
                    mode: Mode::Url,
                    url,
                    ..Self::default()
                }
            }
            Source::Playlist(path) => Self {
                mode: Mode::Local,
                path,
                ..Self::default()
            },
        }
    }

    pub fn example(which: &str) -> Self {
        Self {
            chosen: which != "add-source",
            mode: match which {
                "m3u" => Mode::Url,
                "file" => Mode::Local,
                _ => Mode::Xtream,
            },
            server: "https://tv.example.org:8080".into(),
            url: "https://tv.example.org/playlist.m3u".into(),
            username: "cinema".into(),
            ..Self::default()
        }
    }

    fn source(&self) -> Result<Source, String> {
        match self.mode {
            Mode::Local => {
                let input = self.path.trim();
                if self.network && (input.starts_with("https://") || input.starts_with("http://")) {
                    return self.folder.source(input, true);
                }
                if std::path::Path::new(input).is_absolute()
                    && !dock_core::media::video_name(input)
                    && !input.to_lowercase().ends_with(".m3u")
                    && !input.to_lowercase().ends_with(".m3u8")
                {
                    return self.folder.source(input, false);
                }
                if input.starts_with("file://")
                    || std::path::Path::new(input).is_absolute()
                    || std::path::Path::new(input).exists()
                {
                    Source::parse(input)
                } else {
                    Err("Sélectionnez un fichier ou un dossier local.".into())
                }
            }
            Mode::Url => Source::parse(&self.url),
            Mode::Xtream => match Source::parse(&self.server)? {
                parsed @ Source::Xtream { .. } => Ok(parsed),
                Source::Playlist(server)
                    if (server.starts_with("https://") || server.starts_with("http://"))
                        && !self.username.trim().is_empty()
                        && !self.password.is_empty() =>
                {
                    Ok(Source::Xtream {
                        server: server.trim_end_matches('/').into(),
                        username: self.username.trim().into(),
                        password: self.password.clone(),
                    })
                }
                _ => Err("Vérifiez le serveur, l’identifiant et le mot de passe.".into()),
            },
        }
    }

    fn unpack_link(&mut self) {
        if let Ok(Source::Xtream {
            server,
            username,
            password,
        }) = Source::parse(&self.server)
        {
            self.server = server;
            self.username = username;
            self.password = password;
            self.reveal = false;
        }
    }
}

fn caption(ui: &mut Ui, title: &str) {
    ui.label(RichText::new(title).font(chrome::bold(14.)));
}

fn field(ui: &mut Ui, id: &str, text: &mut String, hint: &str, secret: bool) -> egui::Response {
    let v = ui.visuals_mut();
    v.extreme_bg_color = Color::from_black_alpha(91);
    v.widgets.inactive.bg_stroke = Stroke::new(1., Color::from_white_alpha(43));
    v.widgets.inactive.corner_radius = 8.into();
    v.widgets.active.corner_radius = 8.into();
    v.widgets.hovered.corner_radius = 8.into();
    v.selection.stroke = Stroke::new(1.5, Color::from_rgb(86, 211, 247));
    ui.add(
        egui::TextEdit::singleline(text)
            .id(Id::new(id))
            .hint_text(RichText::new(hint).color(Color::from_gray(145)))
            .font(egui::FontId::proportional(16.))
            .margin(egui::Margin::symmetric(11, 8))
            .password(secret)
            .desired_width(f32::INFINITY),
    )
}

fn submitted(ui: &Ui, field: &egui::Response) -> bool {
    field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
}

fn server_icon(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(35.), egui::Sense::hover());
    let cyan = Color::from_rgb(79, 222, 252);
    let p = ui.painter();
    for y in [-8., 8.] {
        let c = r.center() + vec2(0., y);
        p.rect_stroke(
            Rect::from_center_size(c, vec2(33., 13.)),
            4.,
            Stroke::new(2., cyan),
            StrokeKind::Inside,
        );
        p.circle_filled(c + vec2(-10., 0.), 1.8, cyan);
        p.line_segment(
            [c + vec2(0., 0.), c + vec2(10., 0.)],
            Stroke::new(1.8, cyan),
        );
    }
}

fn action(ui: &mut Ui, text: &str, tint: Color, active: bool) -> bool {
    ui.add_enabled(
        active,
        egui::Button::new(
            RichText::new(text)
                .font(chrome::bold(14.))
                .color(Color::from_rgb(8, 19, 30)),
        )
        .min_size(vec2(82., 34.))
        .fill(tint)
        .corner_radius(10.),
    )
    .clicked()
}

fn tabs(ui: &mut Ui, current: &mut Mode, en: bool) -> bool {
    let before = *current;
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.), egui::Sense::hover());
    ui.painter()
        .rect_filled(r, 10., Color::from_black_alpha(96));
    let choices = [
        (Mode::Xtream, "Xtream Codes"),
        (Mode::Url, if en { "M3U URL" } else { "URL M3U" }),
        (
            Mode::Local,
            if en { "Local files" } else { "Fichiers locaux" },
        ),
    ];
    for (n, (mode, label)) in choices.into_iter().enumerate() {
        let width = (r.width() - 6.) / 3.;
        let item = Rect::from_min_size(r.min + vec2(3. + width * n as f32, 3.), vec2(width, 30.));
        let res = ui
            .interact(item, ui.id().with(("source-tab", n)), egui::Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        res.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::SelectableLabel,
                ui.is_enabled(),
                *current == mode,
                label,
            )
        });
        if res.clicked() {
            *current = mode;
        }
        let selected = *current == mode;
        if selected || res.hovered() || res.has_focus() {
            ui.painter().rect_filled(
                item,
                8.,
                Color::from_white_alpha(if selected { 51 } else { 20 }),
            );
            ui.painter().rect_stroke(
                item,
                8.,
                Stroke::new(1., Color::from_white_alpha(46)),
                StrokeKind::Inside,
            );
        }
        let font = if selected {
            chrome::bold(14.)
        } else {
            egui::FontId::proportional(14.)
        };
        ui.painter().text(
            item.center(),
            egui::Align2::CENTER_CENTER,
            label,
            font,
            if selected {
                Color::WHITE
            } else {
                Color::from_gray(211)
            },
        );
    }
    before != *current
}

impl Dock {
    fn source_menu(&mut self, ctx: &Context) {
        let r = ctx.screen_rect();
        let en = self.desk.home.english;
        let t = |fr: &'static str, other: &'static str| if en { other } else { fr };
        let u = chrome::unit(r.size()).max(0.65);
        let narrow = r.width() < 860.;
        let w = if narrow {
            r.width() - 36.
        } else {
            (r.width() * 0.5).min(955. * u)
        };
        let h = (858. * u).min(r.height() - if narrow { 104. } else { 65. });
        let pane = Rect::from_center_size(
            r.center()
                + vec2(
                    if narrow { 0. } else { r.width() * 0.174 },
                    if narrow { 30. } else { 0. },
                ),
            vec2(w, h),
        );
        let p = ctx.layer_painter(egui::LayerId::background());
        p.rect_filled(r, 0., Color::from_black_alpha(112));
        if !self.desk.home.disable_glass {
            liquid::Glass::plate(self.liquid.as_ref(), &p, pane, 42. * u);
        }
        p.rect_filled(
            pane,
            42. * u,
            Color::from_rgba_unmultiplied(25, 33, 48, 207),
        );
        p.rect_stroke(
            pane,
            42. * u,
            Stroke::new(1., Color::from_white_alpha(55)),
            StrokeKind::Inside,
        );
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx,|ui|{
            let title=t("Ajouter une source","Add a source");
            if narrow{
                p.text(egui::pos2(24.,38.),egui::Align2::LEFT_CENTER,title,chrome::bold(26.),Color::WHITE);
            }else{
                p.text(r.min+vec2(72.,59.)*u,egui::Align2::LEFT_CENTER,"D O C K   P L A Y E R",chrome::bold(21.*u),Color::WHITE);
                let x=r.left()+r.width()*0.067;
                let intro=Rect::from_min_max(egui::pos2(x,r.top()+r.height()*0.25),egui::pos2(pane.left()-25.,r.bottom()-32.));
                ui.scope_builder(egui::UiBuilder::new().max_rect(intro),|ui|{
                    server_icon(ui);
                    ui.add_space(28.*u);
                    ui.label(RichText::new(title).font(chrome::bold((52.*u).min(intro.width()/9.8))));
                    ui.label(RichText::new(t("Choisissez où se trouvent vos vidéos.","Choose where your videos are stored.")).size(27.*u));
                    ui.label(RichText::new(t("Vibe Player les classe dans votre bibliothèque sans déplacer les fichiers.","Vibe Player organises your library without moving any files.")).size(24.*u).color(Color::from_gray(212)));
                    ui.add_space(24.*u);
                    if ui.button(t("Profils et sauvegarde","Profiles and backup")).clicked(){self.back();self.desk.settings=6;self.go(6)}
                });
            }
            let bounds=pane.shrink2(vec2(38.,32.)*u);
            ui.scope_builder(egui::UiBuilder::new().max_rect(bounds),|ui|{
                ui.set_clip_rect(bounds);
                egui::ScrollArea::vertical().id_salt("library-sources").auto_shrink([false,false]).show(ui,|ui|{
                    ui.spacing_mut().item_spacing.y=14.*u;
                    for (n,(glyph,fr,caption,eng,sub)) in [
                        (79,"Fichier ou dossier","Parcourir le stockage de cet appareil","File or folder","Browse this device"),
                        (89,"Disque USB","Ouvrir un disque ou une clé connectée","USB drive","Open a connected drive"),
                        (96,"Réseau local","NAS, dossier partagé ou serveur WebDAV","Local network","NAS, shared folder or WebDAV server"),
                        (100,"Lien vidéo ou liste M3U","Ouvrir une adresse ou un fichier de liste","Video link or M3U playlist","Open a URL or playlist file"),
                        (103,"Compte Xtream","Utiliser les identifiants de votre fournisseur","Xtream account","Sign in with your provider"),
                    ].into_iter().enumerate(){
                        if n==0||n==3 {
                            if n==3{ui.add_space(22.*u);}
                            let heading=if n==0 {t("BIBLIOTHÈQUE","LIBRARY")}else{t("AUTRES SOURCES","OTHER SOURCES")};
                            ui.label(RichText::new(heading).font(chrome::bold(18.*u)).color(if n==0{MINT}else{MUTED}));
                        }
                        let (card,resp)=ui.allocate_exact_size(vec2(ui.available_width(),(111.*u).max(64.)),egui::Sense::click());
                        let label=t(fr,eng);
                        resp.widget_info(||egui::WidgetInfo::labeled(egui::WidgetType::Button,true,label));
                        let focus=resp.has_focus()||resp.hovered()||n==0&&ctx.memory(|m|m.focused().is_none())&&!pane.contains(ctx.pointer_hover_pos().unwrap_or_default());
                        let fill=if focus{Color::from_gray(249)}else{Color::from_white_alpha(19)};
                        let ink=if focus{Color::from_rgb(12,21,32)}else{Color::WHITE};
                        let paint=ui.painter();
                        paint.rect_filled(card,23.*u,fill);
                        let mid=card.left_center();
                        let icon=mid+vec2(57.*u,0.);
                        let cyan=if focus{Color::from_rgb(9,124,153)}else{Color::from_rgb(84,224,255)};
                        paint.rect_filled(Rect::from_center_size(icon,Vec2::splat(70.*u)),17.*u,cyan.gamma_multiply(0.14));
                        if let Some((id,_))=self.desk.art.symbol(ctx,glyph){
                            paint.image(id,Rect::from_center_size(icon,Vec2::splat(36.*u)),Rect::from_min_max(egui::Pos2::ZERO,egui::pos2(1.,1.)),cyan);
                        }
                        let clip=paint.with_clip_rect(paint.clip_rect().intersect(card.shrink2(vec2(44.*u,0.))));
                        clip.text(mid+vec2(120.,-16.)*u,egui::Align2::LEFT_CENTER,label,chrome::bold(27.*u),ink);
                        clip.text(mid+vec2(120.,18.)*u,egui::Align2::LEFT_CENTER,t(caption,sub),egui::FontId::proportional(20.*u),ink.gamma_multiply(0.86));
                        paint.text(card.right_center()-vec2(32.*u,0.),egui::Align2::CENTER_CENTER,"›",chrome::bold(34.*u),ink);
                        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked(){
                            self.draft=Draft{chosen:true,mode:match n {3=>Mode::Url,4=>Mode::Xtream,_=>Mode::Local},network:n==2,..Default::default()};
                            if n==1{
                                match file_picker::pick(true){ Ok(Some(path))=>self.draft.path=path,Ok(None)=>(),Err(e)=>self.notice=e }
                            }
                        }
                    }
                    ui.horizontal_wrapped(|ui|{
                        if ui.button(t("Retour","Back")).clicked(){self.back()}
                        if narrow&&ui.button(t("Profils et sauvegarde","Profiles and backup")).clicked(){self.back();self.desk.settings=6;self.go(6)}
                        if self.source.is_none() && ui.button(t("Démonstration","Demo")).clicked(){self.back();self.demo(ctx)}
                    });
                });
            });
        });
    }

    pub(super) fn source_sheet(&mut self, ctx: &Context) {
        if self.desk.updating.is_none() && !self.draft.chosen && self.import.is_none() {
            return self.source_menu(ctx);
        }
        let screen = ctx.screen_rect();
        let height = match self.draft.mode {
            Mode::Xtream => 690.,
            Mode::Url => 486.,
            Mode::Local => 692.,
        };
        let size = vec2(680., height).min(screen.size() - Vec2::splat(26.));
        let rect = Rect::from_center_size(screen.center(), size);
        let painter = ctx.layer_painter(egui::LayerId::background());
        painter.rect_filled(screen, 0., Color::from_black_alpha(64));
        if self.desk.home.disable_glass {
            painter.rect_filled(rect, 26., Color::from_rgb(14, 19, 30));
        } else {
            liquid::Glass::plate(self.liquid.as_ref(), &painter, rect, 26.);
        }
        painter.rect_filled(rect, 26., Color::from_rgba_unmultiplied(14, 19, 30, 192));
        painter.rect_stroke(
            rect,
            26.,
            Stroke::new(1., Color::from_white_alpha(65)),
            StrokeKind::Inside,
        );
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let bounds = rect.shrink2(vec2(if size.x < 515. { 16. } else { 26. }, 18.));
                ui.scope_builder(egui::UiBuilder::new().max_rect(bounds), |ui| {
                    ui.set_clip_rect(bounds);
                    egui::ScrollArea::vertical()
                        .id_salt("source-fields")
                        .auto_shrink([false, false])
                        .show(ui, |ui| self.show_form(ui));
                });
            });
    }

    pub(super) fn show_form(&mut self, ui: &mut Ui) {
        let en = self.desk.home.english;
        let t = |fr: &'static str, other: &'static str| if en { other } else { fr };
        let editing = self.desk.updating.is_some();
        let busy = self.import.is_some();
        let mut submit = false;
        ui.style_mut()
            .text_styles
            .insert(egui::TextStyle::Small, egui::FontId::proportional(13.));
        ui.style_mut()
            .text_styles
            .insert(egui::TextStyle::Button, egui::FontId::proportional(14.));
        ui.spacing_mut().item_spacing = vec2(10., 6.);
        ui.add_space(5.);
        ui.horizontal(|ui| {
            server_icon(ui);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.;
                let title = if editing {
                    t("Modifier la source", "Edit source")
                } else {
                    t("Ajouter à la bibliothèque", "Add to library")
                };
                ui.label(RichText::new(title).font(chrome::bold(23.)));
                ui.label(
                    RichText::new(t(
                        "Ouvrez un dossier, une vidéo ou une liste de lecture.",
                        "Open a folder, video or playlist.",
                    ))
                    .size(14.)
                    .color(MUTED),
                );
            });
        });
        ui.add_space(9.);
        ui.add_enabled_ui(!busy, |ui| {
            let draft = &mut self.draft;
            if !editing {
                if tabs(ui, &mut draft.mode, en) {
                    draft.reveal = false;
                    self.notice.clear();
                    ui.memory_mut(|m| {
                        m.request_focus(Id::new(match draft.mode {
                            Mode::Xtream => "server",
                            Mode::Url => "playlist",
                            Mode::Local => "local-path",
                        }))
                    });
                }
                ui.add_space(6.);
            }
            ui.separator();
            ui.add_space(4.);
            caption(
                ui,
                t("Nom de la source (facultatif)", "Source name (optional)"),
            );
            let name = field(
                ui,
                "source-name",
                &mut self.desk.name,
                t("Ex. Mon abonnement", "My subscription"),
                false,
            );
            if name.changed() {
                self.desk.name.truncate(
                    self.desk
                        .name
                        .char_indices()
                        .nth(45)
                        .map_or(self.desk.name.len(), |(n, _)| n),
                );
            }
            ui.add_space(5.);
            match draft.mode {
                Mode::Xtream => {
                    ui.horizontal(|ui| {
                        caption(ui, t("Serveur", "Server"));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .button(
                                    RichText::new(t("Coller un lien Xtream", "Paste Xtream link"))
                                        .size(14.),
                                )
                                .clicked()
                            {
                                use egui::text::{CCursor, CCursorRange};
                                let id = Id::new("server");
                                let mut state =
                                    egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
                                state.cursor.set_char_range(Some(CCursorRange::two(
                                    CCursor::new(0),
                                    CCursor::new(draft.server.chars().count()),
                                )));
                                state.store(ui.ctx(), id);
                                ui.memory_mut(|m| m.request_focus(id));
                                ui.ctx()
                                    .send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                            }
                        });
                    });
                    let server = field(
                        ui,
                        "server",
                        &mut draft.server,
                        "https://tv.example.org:8080",
                        false,
                    );
                    let pasted = server.changed()
                        && ui
                            .input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))));
                    if pasted || submitted(ui, &server) {
                        draft.unpack_link();
                        ui.memory_mut(|m| m.request_focus(Id::new("username")));
                    }
                    ui.small(t(
                        "Adresse complète, avec le port si nécessaire. HTTPS par défaut.",
                        "Include the port if needed. Defaults to HTTPS.",
                    ));
                    ui.add_space(4.);
                    caption(ui, t("Identifiant", "Username"));
                    let user = field(
                        ui,
                        "username",
                        &mut draft.username,
                        t("Votre identifiant", "Your username"),
                        false,
                    );
                    if submitted(ui, &user) {
                        ui.memory_mut(|m| m.request_focus(Id::new("source-password")));
                    }
                    ui.add_space(5.);
                    caption(ui, t("Mot de passe", "Password"));
                    ui.horizontal(|ui| {
                        let width = ui.available_width() - 100.;
                        let pass = ui
                            .allocate_ui(vec2(width, 35.), |ui| {
                                field(
                                    ui,
                                    "source-password",
                                    &mut draft.password,
                                    t("Votre mot de passe", "Your password"),
                                    !draft.reveal,
                                )
                            })
                            .inner;
                        submit = submitted(ui, &pass);
                        let label = if draft.reveal {
                            t("Masquer", "Hide")
                        } else {
                            t("Afficher", "Show")
                        };
                        if ui
                            .add_sized([88., 34.], egui::Button::new(label).corner_radius(8.))
                            .clicked()
                        {
                            draft.reveal = !draft.reveal;
                            pass.request_focus();
                        }
                    });
                }
                Mode::Url => {
                    caption(
                        ui,
                        t(
                            "URL de la playlist M3U ou de la vidéo",
                            "Playlist or video URL",
                        ),
                    );
                    let r = field(
                        ui,
                        "playlist",
                        &mut draft.url,
                        "https://tv.example.org/playlist.m3u",
                        false,
                    );
                    submit = submitted(ui, &r);
                }
                Mode::Local => {
                    if draft.network {
                        caption(
                            ui,
                            t(
                                "Dossier réseau monté ou URL WebDAV",
                                "Mounted share or WebDAV URL",
                            ),
                        );
                        ui.small(t(
                            "Serveur WebDAV en lecture libre, par exemple https://nas.local/films/",
                            "Public WebDAV folder, e.g. https://nas.local/movies/",
                        ));
                    } else {
                        caption(
                            ui,
                            t(
                                "Fichier vidéo, liste M3U ou dossier",
                                "Video, M3U playlist or folder",
                            ),
                        );
                    }
                    let r = field(
                        ui,
                        "local-path",
                        &mut draft.path,
                        t(
                            "Déposez un fichier ou indiquez son chemin",
                            "Drop a file or enter its path",
                        ),
                        false,
                    );
                    submit = submitted(ui, &r);
                    ui.horizontal_wrapped(|ui| {
                        for (folder, label) in [
                            (false, t("Parcourir…", "Browse…")),
                            (true, t("Choisir un dossier…", "Choose folder…")),
                        ] {
                            if ui.button(label).clicked() {
                                match file_picker::pick(folder) {
                                    Ok(Some(path)) => {
                                        draft.path = path;
                                        self.notice.clear();
                                    }
                                    Err(msg) => self.notice = msg,
                                    Ok(None) => (),
                                }
                            }
                        }
                    });
                    ui.small(t(
                        "Les disques USB et les partages réseau montés sont acceptés.",
                        "USB drives and mounted network shares are supported.",
                    ));
                    caption(ui, t("Classer ce dossier", "Organise this folder"));
                    ui.horizontal_wrapped(|ui| {
                        for (category, name) in [
                            (Category::Film, t("Films", "Movies")),
                            (Category::Series, t("Séries", "Series")),
                            (Category::Personal, t("Vidéos personnelles", "Home videos")),
                        ] {
                            ui.selectable_value(&mut draft.folder.category, category, name);
                        }
                    });
                    ui.checkbox(
                        &mut draft.folder.recursive,
                        t("Inclure les sous-dossiers", "Include subfolders"),
                    );
                }
            }
            ui.add_space(9.);
            if !self.desk.transient || self.desk.preview_path.is_some() {
                ui.add_enabled(
                    !self.desk.transient && !editing,
                    egui::Checkbox::new(
                        &mut self.desk.remember,
                        t(
                            "Mémoriser dans le coffre système et chiffrer le catalogue",
                            "Store in the system vault and encrypt the catalogue",
                        ),
                    ),
                );
            }
            if !self.desk.remember {
                ui.small(t(
                    "Source conservée uniquement pour cette session.",
                    "This source is kept only for this session.",
                ));
            }
        });
        if !self.notice.is_empty() {
            ui.colored_label(Color::LIGHT_RED, &self.notice);
        }
        ui.add_space(7.);
        ui.separator();
        ui.add_space(5.);
        let mut cancel = false;
        ui.horizontal(|ui| {
            let cancel_label = if busy {
                t("Interrompre", "Stop")
            } else {
                t("Annuler", "Cancel")
            };
            cancel = action(ui, cancel_label, Color::from_rgb(255, 131, 117), true);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if busy {
                    ui.spinner();
                    ui.label(t("Chargement de la liste…", "Loading playlist…"));
                } else {
                    let label = if editing {
                        t("Vérifier et enregistrer", "Verify and save")
                    } else {
                        t("Vérifier et ajouter", "Verify and add")
                    };
                    let ready = match self.draft.mode {
                        Mode::Xtream => !self.draft.server.trim().is_empty(),
                        Mode::Url => !self.draft.url.trim().is_empty(),
                        Mode::Local => !self.draft.path.trim().is_empty(),
                    };
                    submit |= action(ui, label, Color::from_rgb(99, 228, 185), ready);
                }
            });
        });
        if cancel {
            if busy {
                self.import = None;
            } else if !editing {
                self.draft.chosen = false;
                self.draft.reveal = false;
                self.notice.clear();
            } else {
                self.back();
            }
            return;
        }
        if submit && !busy {
            match self.draft.source() {
                Ok(src) => self.begin(ui.ctx(), src),
                Err(message) => self.notice = message,
            }
        }
        ui.add_space(4.);
        ui.add_enabled_ui(self.import.is_none(), |ui| {
            #[cfg(target_os = "macos")]
            self.original_source_button(ui);
            if ui
                .link(t(
                    "Tester le lecteur avec une mire",
                    "Test playback with a reference clip",
                ))
                .clicked()
            {
                match fixture() {
                    Ok(url) => self.watch(
                        ui.ctx(),
                        Item {
                            title: "Mire vidéo".into(),
                            id: "local-mire".into(),
                            kind: Kind::Movie,
                            url,
                            ..Default::default()
                        },
                        0,
                    ),
                    Err(message) => self.notice = message,
                }
            }
        });
        ui.add_space(8.);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn xtream_link_restores_visible_server_and_separate_credentials() {
        let mut d = Draft {
            server:
                "https://tv.example.org:8080/proxy/get.php?username=cinema&password=sample%2Ftext"
                    .into(),
            reveal: true,
            ..Default::default()
        };
        d.unpack_link();
        assert_eq!(d.server, "https://tv.example.org:8080/proxy");
        assert_eq!(d.username, "cinema");
        assert!(!d.reveal);
        assert!(matches!(d.source(),Ok(Source::Xtream{password,..}) if password=="sample/text"));
    }
    #[test]
    fn saved_webdav_folder_reopens_with_its_options() {
        let folder = Folder {
            category: Category::Film,
            recursive: true,
        };
        let original = folder.source("https://nas.local/share/", true).unwrap();
        let draft = Draft::edit(original.clone());
        assert_eq!(draft.folder, folder);
        assert!(draft.network);
        assert_eq!(draft.source().unwrap().id(), original.id());
        assert!(folder
            .source("https://account:sample@nas.local/share/", true)
            .is_err());
    }
    #[test]
    fn draft_modes_are_independent() {
        let mut d = Draft::example("source");
        assert!(d.source().is_err());
        d.password = "example".into();
        let xtream = d.source().unwrap();
        d.mode = Mode::Url;
        assert!(matches!(d.source(),Ok(Source::Playlist(p)) if p==d.url));
        d.mode = Mode::Local;
        assert!(d.source().is_err());
        let local = std::env::temp_dir().join("playlist.m3u");
        d.path = local.to_string_lossy().into();
        assert!(matches!(d.source(),Ok(Source::Playlist(p)) if p==d.path));
        d.mode = Mode::Xtream;
        assert_eq!(d.source().unwrap().id(), xtream.id());
        assert!(!Draft::edit(xtream).reveal);
    }
    #[test]
    fn labels_render_the_list_address_and_hide_only_the_secret() {
        let ctx = egui::Context::default();
        let output = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                field(
                    ui,
                    "list",
                    &mut "https://tv.example.org/list.m3u".into(),
                    "",
                    false,
                );
                field(ui, "user", &mut "sample-user".into(), "", false);
                field(ui, "pass", &mut "sample-pass".into(), "", true);
            });
        });
        let result = output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some(t.galley.text()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join(" ");
        assert!(result.contains("list.m3u") && result.contains("sample-user"));
        assert!(!result.contains("sample-pass"));
    }
}
