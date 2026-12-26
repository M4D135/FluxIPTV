mod session;
mod vlc;
use dock_core::{Catalog, Guide, Item, Kind, MovieInfo, Programme, Source};
use dock_iptv_sdk::Profiles;
use dock_playback::Library;
use eframe::egui::{self, Color32 as Color, Context, Key, RichText, Ui, Vec2};
use session::{now, time, Session};
use std::{
    collections::BTreeSet,
    path::PathBuf,
    sync::mpsc::{channel, Receiver},
    time::{Duration, Instant},
};

const INK: Color = Color::from_rgb(12, 17, 26);
const TILE: Color = Color::from_rgb(23, 32, 46);
const MINT: Color = Color::from_rgb(88, 230, 191);
const MUTED: Color = Color::from_rgb(159, 178, 204);
const KINDS: [(&str, Option<Kind>); 6] = [
    ("Tous", None),
    ("Direct", Some(Kind::Live)),
    ("Films", Some(Kind::Movie)),
    ("Séries", Some(Kind::Series)),
    ("Favoris", None),
    ("Reprendre", None),
];
fn root() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("XDG_DATA_HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(
                if cfg!(target_os = "macos") {
                    "Library/Application Support"
                } else {
                    ".local/share"
                },
            )
        });
    base.join("Dock IPTV Rust")
}
fn fixture() -> Result<String, String> {
    let p = root().join("mire.mp4");
    std::fs::create_dir_all(root())
        .and_then(|_| std::fs::write(&p, include_bytes!("../assets/mire.mp4")))
        .map_err(|_| "Mire inaccessible")?;
    url::Url::from_file_path(p)
        .map(|u| u.into())
        .map_err(|_| "Chemin de mire incorrect".into())
}
fn stamp(ts: i64) -> String {
    chrono::DateTime::from_timestamp(ts, 0)
        .map(|d| {
            d.with_timezone(&chrono::Local)
                .format("%a %H:%M")
                .to_string()
        })
        .unwrap_or_default()
}
fn pill(ui: &mut Ui, label: &str, active: bool) -> bool {
    ui.add(
        egui::Button::new(RichText::new(label).size(15.).color(if active {
            INK
        } else {
            Color::WHITE
        }))
        .min_size(egui::vec2(66., 32.))
        .corner_radius(10)
        .fill(if active { MINT } else { TILE }),
    )
    .clicked()
}
fn task<T: Send + 'static>(
    ctx: &Context,
    job: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Receiver<Result<T, String>> {
    let (tx, rx) = channel();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let _ = tx.send(job());
        ctx.request_repaint();
    });
    rx
}
fn finished<T>(pending: &mut Option<Receiver<Result<T, String>>>) -> Option<Result<T, String>> {
    match pending.as_ref()?.try_recv() {
        Err(std::sync::mpsc::TryRecvError::Empty) => None,
        other => {
            *pending = None;
            Some(other.unwrap_or_else(|_| Err("Tâche interrompue.".into())))
        }
    }
}
type Pending<T> = Option<Receiver<Result<T, String>>>;
#[derive(Default)]
struct Dock {
    source: Option<Source>,
    catalog: Catalog,
    guide: Option<Guide>,
    results: Vec<usize>,
    groups: Vec<String>,
    address: String,
    user: String,
    password: String,
    xtream: bool,
    query: String,
    group: String,
    tab: usize,
    import: Pending<(Source, Catalog)>,
    schedule: Pending<Guide>,
    season: Pending<Vec<Item>>,
    movie: Pending<MovieInfo>,
    metadata: Option<MovieInfo>,
    channel: Pending<Vec<Programme>>,
    programmes: Vec<Programme>,
    episodes: Vec<Item>,
    notice: String,
    selected: Option<usize>,
    loading_form: bool,
    lib: Library,
    profiles: Profiles,
    new_profile: String,
    damaged: bool,
    session: Option<Session>,
    resume: Option<Item>,
    saved: Option<Instant>,
    full: bool,
    sort: bool,
    timer: Option<Instant>,
    playing_episode: Option<usize>,
    autoplay: bool,
    year: u64,
}
impl Dock {
    fn new(ctx: &Context) -> Self {
        ctx.set_visuals(egui::Visuals::dark());
        ctx.style_mut(|s| {
            s.spacing.item_spacing = egui::vec2(10., 10.);
            s.spacing.button_padding = egui::vec2(12., 7.);
            s.visuals.panel_fill = INK;
            s.visuals.extreme_bg_color = TILE;
            s.visuals.selection.bg_fill = Color::from_rgb(24, 103, 91);
            s.visuals.widgets.active.bg_fill = MINT;
            s.visuals.window_fill = INK;
        });
        let loaded = match std::fs::read(root().join("profiles.json")) {
            Ok(raw) => Profiles::decode(&raw),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                Ok(std::fs::read(root().join("library.json"))
                    .ok()
                    .and_then(|bytes| serde_json::from_slice::<Library>(&bytes).ok())
                    .map(Profiles::from)
                    .unwrap_or_default())
            }
            Err(_) => Err("Impossible de lire les profils."),
        };
        let damaged = loaded.is_err();
        let notice = loaded
            .as_ref()
            .err()
            .map(|e| format!("{e} Enregistrement suspendu pour préserver les données."))
            .unwrap_or_default();
        let profiles = loaded.unwrap_or_default();
        Self {
            lib: profiles.library().clone(),
            profiles,
            damaged,
            notice,
            ..Default::default()
        }
    }
    fn save_library(&mut self) {
        if let Some(s) = &self.session {
            s.record(&mut self.lib)
        }
        if self.damaged {
            return;
        }
        self.profiles.update(&self.lib);
        let save = || -> std::io::Result<()> {
            let tmp = root().join(format!("library-{}.tmp", std::process::id()));
            std::fs::create_dir_all(root())?;
            std::fs::write(&tmp, self.profiles.encode()?)?;
            std::fs::rename(tmp, root().join("profiles.json"))
        };
        if save().is_err() {
            self.notice = "Impossible d’enregistrer la progression.".into()
        }
        self.saved = Some(Instant::now());
    }
    fn profile_menu(&mut self, ui: &mut Ui) {
        let mut next = None;
        ui.menu_button(format!("{} ▾", self.profiles.current()), |ui| {
            ui.label("Profils de lecture");
            for name in self.profiles.names() {
                if ui
                    .selectable_label(self.profiles.current() == name, name)
                    .clicked()
                {
                    next = Some(name.to_owned());
                    ui.close_menu();
                }
            }
            ui.separator();
            ui.add(
                egui::TextEdit::singleline(&mut self.new_profile)
                    .char_limit(32)
                    .hint_text("Nouveau profil"),
            );
            if ui.button("Créer ou ouvrir").clicked() {
                next = Some(std::mem::take(&mut self.new_profile));
                ui.close_menu();
            }
            ui.small("Favoris, progression et réglages séparés.");
        });
        if let Some(name) = next {
            self.profiles.update(&self.lib);
            if let Err(e) = self.profiles.select(&name) {
                self.notice = e.into();
                return;
            }
            self.lib = self.profiles.library().clone();
            self.resume = None;
            self.dismiss_details();
            self.filter();
            self.save_library();
        }
    }
    fn begin(&mut self, ctx: &Context, source: Source) {
        self.notice.clear();
        self.import = Some(task(ctx, move || {
            dock_core::load(&source).map(|cat| (source, cat))
        }));
    }
    fn dismiss_details(&mut self) {
        self.selected = None;
        self.episodes.clear();
        self.season = None;
        self.movie = None;
        self.metadata = None;
        self.channel = None;
        self.programmes.clear();
    }
    fn select(&mut self, ctx: &Context, i: usize) {
        self.dismiss_details();
        self.selected = Some(i);
        let Some(src @ Source::Xtream { .. }) = self.source.clone() else {
            return;
        };
        let it = self.catalog.items[i].clone();
        match it.kind {
            Kind::Series if it.url.is_empty() => {
                self.season = Some(task(ctx, move || dock_core::episodes(&src, &it)))
            }
            Kind::Movie => self.movie = Some(task(ctx, move || dock_core::movie_info(&src, &it))),
            Kind::Live => {
                self.channel = Some(task(ctx, move || dock_core::channel_programmes(&src, &it)))
            }
            _ => {}
        }
    }
    fn poll(&mut self, ctx: &Context) {
        if let Some(result) = finished(&mut self.import) {
            match result {
                Err(e) => self.notice = e,
                Ok((source, cat)) => {
                    if cat.items.is_empty() {
                        self.notice = "Liste vide. Le catalogue précédent reste disponible.".into();
                        return;
                    }
                    self.year += 1;
                    self.source = Some(source);
                    self.catalog = cat;
                    self.guide = None;
                    self.schedule = self
                        .catalog
                        .guide_url
                        .clone()
                        .filter(|_| !matches!(self.source, Some(Source::Xtream { .. })))
                        .map(|u| task(ctx, move || dock_core::load_guide(&u)));
                    self.groups = self
                        .catalog
                        .items
                        .iter()
                        .filter(|i| !i.group.is_empty())
                        .map(|i| &i.group)
                        .collect::<BTreeSet<_>>()
                        .into_iter()
                        .cloned()
                        .collect();
                    self.group.clear();
                    self.query.clear();
                    self.tab = 0;
                    self.loading_form = false;
                    self.address.clear();
                    self.user.clear();
                    self.password.clear();
                    self.dismiss_details();
                    self.resume = None;
                    self.playing_episode = None;
                    self.filter();
                }
            }
        }
        if let Some(result) = finished(&mut self.schedule) {
            match result {
                Ok(g) => self.guide = Some(g),
                Err(_) => {
                    self.notice = "Guide indisponible. Les chaînes restent accessibles.".into()
                }
            }
        }
        if let Some(Ok(info)) = finished(&mut self.movie) {
            self.metadata = Some(info);
        }
        if let Some(result) = finished(&mut self.channel) {
            match result {
                Ok(list) => self.programmes = list,
                Err(_) => self.notice = "Pas de programme disponible pour cette chaîne.".into(),
            }
        }
        if let Some(result) = finished(&mut self.season) {
            match result {
                Ok(v) => self.episodes = v,
                Err(e) => self.notice = e,
            }
        }
    }
    fn filter(&mut self) {
        let kind = KINDS[self.tab].1;
        self.results = self.catalog.search(
            &self.query,
            kind,
            (!self.group.is_empty()).then_some(self.group.as_str()),
        );
        self.results.retain(|&i| match self.tab {
            4 => self.lib.favorites.contains(&self.catalog.items[i].id),
            5 => self.lib.resume(&self.catalog.items[i].id) > 0,
            _ => true,
        });
        if self.tab == 5 {
            self.results.sort_by_key(|&i| {
                std::cmp::Reverse(self.lib.history[&self.catalog.items[i].id].seen)
            })
        } else if self.sort {
            self.results
                .sort_by_cached_key(|&i| self.catalog.items[i].title.to_lowercase())
        }
    }
    fn watch(&mut self, ctx: &Context, item: Item, at: u64) {
        self.resume = None;
        match Session::new(ctx, item, &self.lib, at) {
            Ok(s) => {
                self.session = Some(s);
                self.saved = Some(Instant::now());
                self.notice.clear();
            }
            Err(e) => self.notice = e,
        }
    }
    fn play(&mut self, ctx: &Context, item: Item) {
        if item.kind != Kind::Live && self.lib.resume(&item.id) > 0 {
            self.resume = Some(item)
        } else {
            self.watch(ctx, item, 0)
        }
    }
    fn close_video(&mut self, ctx: &Context) {
        self.save_library();
        self.session = None;
        self.timer = None;
        if self.full {
            self.full = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
        }
        if self.tab == 5 {
            self.filter();
        }
    }
    fn show_form(&mut self, ui: &mut Ui) {
        ui.add_space(28.);
        ui.label(RichText::new("Votre bibliothèque").size(31.).strong());
        ui.label(
            RichText::new("Ouvrez une liste ou déposez un fichier M3U dans la fenêtre.")
                .color(MUTED)
                .size(16.),
        );
        ui.add_space(16.);
        ui.horizontal(|ui| {
            if pill(ui, "Liste M3U", !self.xtream) {
                self.xtream = false
            }
            if pill(ui, "Compte Xtream", self.xtream) {
                self.xtream = true
            }
        });
        ui.set_max_width(630.);
        ui.add_space(6.);
        ui.label(if self.xtream {
            "Adresse du serveur"
        } else {
            "Lien ou chemin de la liste"
        });
        let enter = ui
            .add(
                egui::TextEdit::singleline(&mut self.address)
                    .password(!self.xtream)
                    .desired_width(f32::INFINITY)
                    .hint_text("https://…"),
            )
            .lost_focus()
            && ui.input(|i| i.key_pressed(Key::Enter));
        if self.xtream {
            ui.add(
                egui::TextEdit::singleline(&mut self.user)
                    .hint_text("Identifiant")
                    .desired_width(f32::INFINITY),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.password)
                    .password(true)
                    .hint_text("Mot de passe")
                    .desired_width(f32::INFINITY),
            );
        }
        ui.small("La source et ses identifiants restent en mémoire pendant cette session.");
        ui.add_space(8.);
        ui.horizontal(|ui| {
            if self.import.is_some() {
                ui.spinner();
                ui.label("Chargement de la liste…");
                if ui.button("Annuler").clicked() {
                    self.import = None
                }
            } else if pill(ui, "Charger la liste", true) || enter {
                let mut src = Source::parse(&self.address);
                if self.xtream {
                    src = match src {
                        Ok(Source::Playlist(server))
                            if (server.starts_with("https://")
                                || server.starts_with("http://"))
                                && !self.user.is_empty()
                                && !self.password.is_empty() =>
                        {
                            Ok(Source::Xtream {
                                server: server.trim_end_matches('/').to_owned(),
                                username: self.user.clone(),
                                password: self.password.clone(),
                            })
                        }
                        _ => Err("Vérifiez le serveur, l’identifiant et le mot de passe.".into()),
                    };
                }
                match src {
                    Ok(s) => self.begin(ui.ctx(), s),
                    Err(e) => self.notice = e,
                }
            }
            if self.source.is_some() && pill(ui, "Retour", false) {
                self.import = None;
                self.address.clear();
                self.user.clear();
                self.password.clear();
                self.loading_form = false
            }
        });
        ui.add_space(18.);
        ui.separator();
        ui.add_space(10.);
        if pill(ui, "Tester le lecteur avec une mire", false) {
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
                Err(e) => self.notice = e,
            }
        }
    }
    fn browse(&mut self, ui: &mut Ui) {
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            for (i, (name, _)) in KINDS.iter().enumerate() {
                if pill(ui, name, self.tab == i) {
                    self.tab = i;
                    changed = true
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            changed |= ui
                .add(
                    egui::TextEdit::singleline(&mut self.query)
                        .hint_text("Rechercher…")
                        .desired_width(240.),
                )
                .changed();
            egui::ComboBox::from_id_salt("group")
                .selected_text(if self.group.is_empty() {
                    "Tous les groupes"
                } else {
                    &self.group
                })
                .width(210.)
                .show_ui(ui, |ui| {
                    changed |= ui
                        .selectable_value(&mut self.group, String::new(), "Tous les groupes")
                        .changed();
                    egui::ScrollArea::vertical().max_height(280.).show_rows(
                        ui,
                        22.,
                        self.groups.len(),
                        |ui, range| {
                            for i in range {
                                let group = &self.groups[i];
                                if ui.selectable_label(&self.group == group, group).clicked() {
                                    self.group = group.clone();
                                    changed = true;
                                    ui.close_menu();
                                }
                            }
                        },
                    );
                });
            changed |= ui.checkbox(&mut self.sort, "A → Z").changed();
            ui.colored_label(MUTED, format!("{} titres", self.results.len()));
        });
        if changed {
            self.filter()
        }
        ui.add_space(4.);
        let mut selected = None;
        let mut play = None;
        let mut star = None;
        if self.results.is_empty() {
            ui.label("Aucun résultat dans cette sélection.");
        }
        let current = now() as i64;
        egui::ScrollArea::vertical()
            .id_salt(("titles", self.year, self.tab))
            .auto_shrink([false, false])
            .show_rows(ui, 56., self.results.len(), |ui, visible| {
                for n in visible {
                    let i = self.results[n];
                    let item = &self.catalog.items[i];
                    let prog = self.guide.as_ref().and_then(|g| g.current(item, current));
                    let info = prog
                        .map(|p| p.title.as_str())
                        .unwrap_or(item.group.as_str());
                    let pos = self.lib.resume(&item.id);
                    ui.horizontal(|ui| {
                        let favorite = self.lib.favorites.contains(&item.id);
                        if ui
                            .button(
                                RichText::new(if favorite { "★" } else { "☆" })
                                    .size(19.)
                                    .color(if favorite { MINT } else { MUTED }),
                            )
                            .clicked()
                        {
                            star = Some(i)
                        }
                        let width = (ui.available_width() - 126.).max(60.);
                        let (r, response) =
                            ui.allocate_exact_size(Vec2::new(width, 54.), egui::Sense::click());
                        let painter = ui.painter_at(r);
                        painter.rect_filled(
                            r,
                            9,
                            if response.hovered() || response.has_focus() {
                                Color::from_rgb(36, 60, 78)
                            } else {
                                TILE
                            },
                        );
                        for (text, y, size, color) in [
                            (&item.title[..], 8., 16., Color::WHITE),
                            (info, 30., 13., MUTED),
                        ] {
                            painter.text(
                                r.left_top() + egui::vec2(14., y),
                                egui::Align2::LEFT_TOP,
                                text,
                                egui::FontId::proportional(size),
                                color,
                            );
                        }
                        if response.clicked() {
                            selected = Some(i)
                        }
                        let collection = item.kind == Kind::Series && item.url.is_empty();
                        if pill(
                            ui,
                            if collection {
                                "Épisodes"
                            } else if pos > 0 {
                                "Reprendre"
                            } else {
                                "Lire"
                            },
                            false,
                        ) {
                            if collection {
                                selected = Some(i)
                            } else {
                                play = Some(i)
                            }
                        }
                    });
                }
            });
        if let Some(i) = star {
            self.lib.favorite(&self.catalog.items[i].id);
            self.save_library();
            if self.tab == 4 {
                self.filter()
            }
        }
        if let Some(i) = selected {
            self.select(ui.ctx(), i);
        }
        if let Some(i) = play {
            self.playing_episode = None;
            self.play(ui.ctx(), self.catalog.items[i].clone())
        }
        if let Some(i) = self.selected {
            self.details(ui.ctx(), i)
        }
        ui.ctx().request_repaint_after(Duration::from_secs(30));
    }
    fn details(&mut self, ctx: &Context, i: usize) {
        let item = &self.catalog.items[i];
        let mut open = true;
        let mut selected = None;
        let mut next = None;
        egui::Window::new("Fiche")
            .collapsible(false)
            .open(&mut open)
            .default_width(510.)
            .vscroll(true)
            .show(ctx, |ui| {
                ui.heading(&item.title);
                ui.colored_label(MINT, &item.group);
                let desc = self
                    .metadata
                    .as_ref()
                    .map(|m| &m.description)
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&item.description);
                if !desc.is_empty() {
                    ui.label(desc);
                }
                if let Some(m) = &self.metadata {
                    for (label, v) in [
                        ("Titre original", &m.original_title),
                        ("Genre", &m.genre),
                        ("Sortie", &m.release_date),
                        ("Réalisation", &m.director),
                        ("Distribution", &m.cast),
                    ] {
                        if !v.is_empty() {
                            ui.label(format!("{label} · {v}"));
                        }
                    }
                    if let Some(note) = m.rating {
                        ui.colored_label(MINT, format!("Note · {note:.1}"));
                    }
                    if let Some(trailer) = &m.trailer {
                        if trailer.starts_with("https://www.youtube.com/watch?v=") {
                            if ui.button("Bande-annonce sur YouTube ↗").clicked() {
                                ctx.open_url(egui::OpenUrl::new_tab(trailer));
                            }
                        } else if ui.button("Voir la bande-annonce").clicked() {
                            selected = Some(Item {
                                title: format!("Bande-annonce · {}", item.title),
                                url: trailer.clone(),
                                id: format!("trailer-{}", item.id),
                                ..item.clone()
                            });
                        }
                    }
                }
                let urls = self
                    .metadata
                    .as_ref()
                    .map_or(&[][..], |m| m.playback_urls.as_slice());
                if !item.url.is_empty() && pill(ui, "Lire", true) {
                    selected = Some(Item {
                        url: urls.first().unwrap_or(&item.url).clone(),
                        ..item.clone()
                    })
                }
                for (n, url) in urls.iter().enumerate().skip(1) {
                    if ui.button(format!("Essayer le flux {}", n + 1)).clicked() {
                        selected = Some(Item {
                            url: url.clone(),
                            ..item.clone()
                        });
                    }
                }
                if self.season.is_some() || self.movie.is_some() || self.channel.is_some() {
                    ui.spinner();
                }
                if !self.episodes.is_empty() {
                    ui.checkbox(&mut self.autoplay, "Enchaîner les épisodes");
                }
                for (n, ep) in self.episodes.iter().enumerate() {
                    let resume = self.lib.resume(&ep.id);
                    let label = if resume > 0 {
                        format!("{} · {}", ep.title, time(resume))
                    } else {
                        ep.title.clone()
                    };
                    if ui.button(label).clicked() {
                        next = Some(n);
                        selected = Some(ep.clone())
                    }
                }
                if let Some(source) = self.source.as_ref().filter(|_| item.kind == Kind::Live) {
                    let t = now() as i64;
                    let programmes = self
                        .guide
                        .as_ref()
                        .map_or(self.programmes.as_slice(), |g| g.schedule(item));
                    let days = item.catchup.as_ref().map_or(1, |c| c.days.max(1));
                    for p in programmes
                        .iter()
                        .filter(|p| p.end > t - i64::from(days) * 86400)
                        .take(500)
                    {
                        ui.separator();
                        ui.horizontal_wrapped(|ui| {
                            ui.colored_label(
                                if p.start <= t && t < p.end {
                                    MINT
                                } else {
                                    MUTED
                                },
                                stamp(p.start),
                            );
                            ui.strong(&p.title);
                            if let Some(url) = dock_core::replay_url(source, item, p, t) {
                                if ui.button("Revoir").clicked() {
                                    selected = Some(Item {
                                        title: p.title.clone(),
                                        url,
                                        kind: Kind::Movie,
                                        id: format!("{}-{}", item.id, p.start),
                                        ..item.clone()
                                    });
                                }
                            }
                        });
                        if !p.description.is_empty() {
                            ui.label(&p.description);
                        }
                    }
                }
            });
        if !open || ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.dismiss_details();
        }
        if let Some(it) = selected {
            self.playing_episode = next;
            self.play(ctx, it)
        }
    }
}
impl Dock {
    fn cinema(&mut self, ctx: &Context) {
        let s = self.session.as_mut().unwrap();
        let ended = s.update(ctx, &self.lib);
        let expired = self.timer.is_some_and(|t| Instant::now() >= t);
        let mut close = ctx.input(|i| i.key_pressed(Key::Escape)) || ended || expired;
        let mut pause = ctx.input(|i| i.key_pressed(Key::Space));
        let mut full = ctx.input(|i| i.key_pressed(Key::F));
        if ctx.input(|i| i.key_pressed(Key::ArrowLeft)) {
            s.jump(s.position.saturating_sub(15000))
        }
        if ctx.input(|i| i.key_pressed(Key::ArrowRight)) {
            s.jump(s.position + 15000)
        }
        if ctx.input(|i| i.key_pressed(Key::R)) {
            s.sync()
        }
        egui::TopBottomPanel::top("title").show(ctx, |ui| {
            ui.horizontal(|ui| {
                close |= pill(ui, "‹ Retour", false);
                ui.add(
                    egui::Label::new(RichText::new(&s.item.title).strong().size(17.)).truncate(),
                );
            });
        });
        egui::TopBottomPanel::bottom("transport").show(ctx,|ui|{
            ui.add_space(6.);
            if s.duration>0 && !s.live() && s.player.seekable(){
                ui.horizontal(|ui|{
                    ui.monospace(time(s.dragging.unwrap_or(s.position)));
                    let mut pos=s.dragging.unwrap_or(s.position);
                    ui.spacing_mut().slider_width=(ui.available_width()-100.).max(60.);
                    let slider=ui.add(egui::Slider::new(&mut pos,0..=s.duration).show_value(false));
                    if slider.dragged(){s.dragging=Some(pos)}
                    if slider.drag_stopped() || slider.changed() && !slider.dragged(){s.dragging=None;s.jump(pos)}
                    ui.monospace(time(s.duration));
                });
            }
            ui.horizontal_wrapped(|ui|{
                pause|=pill(ui,if s.paused{"Lecture"}else{"Pause"},true);
                if !s.live(){
                    if pill(ui,"−15 s",false){s.jump(s.position.saturating_sub(15000))}
                    if pill(ui,"+15 s",false){s.jump(s.position+15000)}
                    if pill(ui,"Recaler",false){s.sync()}
                }
                ui.label("Son");
                ui.spacing_mut().slider_width=85.;
                if ui.add(egui::Slider::new(&mut self.lib.volume,0..=100)).changed(){s.player.sound(self.lib.volume,self.lib.delay_ms);}
                ui.menu_button("Pistes et réglages",|ui|{
                    for sub in [false,true]{
                        ui.label(if sub{"Sous-titres"}else{"Piste audio"});
                        for (id,name,on) in s.player.tracks(sub){
                            if ui.selectable_label(on,name).clicked(){s.player.select(sub,id);ui.close_menu();}
                        }
                        ui.separator();
                    }
                    ui.label("Décalage audio");
                    if ui.add(egui::Slider::new(&mut self.lib.delay_ms,-3000..=3000).step_by(50.).suffix(" ms")).changed(){
                        s.player.sound(self.lib.volume,self.lib.delay_ms);
                    }
                    if ui.button("Rétablir la synchro").clicked(){
                        self.lib.delay_ms=0;s.player.sound(self.lib.volume,0);s.sync()
                    }
                    if !s.live(){
                        if ui.checkbox(&mut self.lib.enhance,"Contraste renforcé en basse définition").changed(){s.enhanced=self.lib.enhance}
                        ui.horizontal(|ui|{
                            for rate in [0.75,1.,1.25,1.5,2.]{
                                if ui.selectable_label(s.speed==rate,format!("{rate}×")).clicked() && s.player.rate(rate){s.speed=rate;}
                            }
                        });
                    }
                    ui.label("Arrêt automatique");
                    ui.horizontal(|ui|for min in [0,15,30,60,90]{
                        if ui.button(if min==0{"Non".into()}else{format!("{min} min")}).clicked(){
                            self.timer=(min>0).then(||Instant::now()+Duration::from_secs(min*60));ui.close_menu();
                        }
                    });
                });
                if pill(ui,"Diagnostic",s.show_stats){s.show_stats = !s.show_stats}
                full|=pill(ui,"Plein écran",self.full);
            });
            if s.show_stats {
                ui.label(format!("VLC  ·  {} images  ·  {} perdues  ·  {} blocs audio  ·  {} recalages auto  ·  {} reconnexions",
                    s.stats.0,s.stats.2,s.stats.1,s.watch.resyncs,s.attempts));
            }
            if !s.message.is_empty(){ui.label(&s.message);}
            if let Some(t)=self.timer{ui.label(format!("Arrêt dans {}",time(t.saturating_duration_since(Instant::now()).as_millis() as u64)));}
            ui.add_space(4.);
        });
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(Color::BLACK))
            .show(ctx, |ui| {
                ui.centered_and_justified(|ui| {
                    if let Some(tex) = s.texture.as_ref() {
                        let size = tex.size_vec2();
                        let box_size = ui.available_size();
                        let fit = size * (box_size.x / size.x).min(box_size.y / size.y);
                        full |= ui
                            .add(egui::Image::new((tex.id(), fit)).sense(egui::Sense::click()))
                            .double_clicked();
                    } else {
                        ui.spinner();
                    }
                });
            });
        if pause {
            s.pause()
        }
        if full {
            self.full = !self.full;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.full));
        }
        if close {
            let next = if ended && !expired && self.autoplay {
                self.playing_episode
                    .map(|i| i + 1)
                    .filter(|i| *i < self.episodes.len())
            } else {
                None
            };
            self.close_video(ctx);
            if let Some(n) = next {
                self.playing_episode = Some(n);
                self.play(ctx, self.episodes[n].clone());
            }
        } else if self.saved.is_none_or(|t| t.elapsed().as_secs() >= 30) {
            self.save_library();
        }
    }
}
impl eframe::App for Dock {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.poll(ctx);
        if self.session.is_some() {
            self.cinema(ctx);
            return;
        }
        if let Some(path) = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()))
        {
            self.begin(ctx, Source::Playlist(path.to_string_lossy().to_string()));
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(INK).inner_margin(28))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Dock").size(28.).strong());
                    ui.label(RichText::new("IPTV").size(28.).color(MINT).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        self.profile_menu(ui);
                        if let Some(source) = self.source.clone() {
                            if pill(ui, "Changer de source", false) {
                                self.loading_form = true
                            }
                            if self.import.is_some() {
                                ui.spinner();
                            } else if pill(ui, "Actualiser", false) {
                                self.begin(ctx, source);
                            }
                        }
                    });
                });
                ui.separator();
                if !self.notice.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(Color::LIGHT_RED, &self.notice);
                        if ui.button("Fermer").clicked() {
                            self.notice.clear()
                        }
                    });
                }
                if self.source.is_none() || self.loading_form {
                    self.show_form(ui)
                } else {
                    self.browse(ui)
                }
            });
        if let Some(item) = self.resume.clone() {
            let at = self.lib.resume(&item.id);
            egui::Modal::new(egui::Id::new("resume")).show(ctx, |ui| {
                ui.set_max_width(450.);
                ui.heading(&item.title);
                if pill(ui, &format!("Reprendre à {}", time(at)), true) {
                    self.watch(ctx, item.clone(), at)
                }
                if pill(ui, "Depuis le début", false) {
                    self.watch(ctx, item, 0)
                }
                if pill(ui, "Annuler", false) || ctx.input(|i| i.key_pressed(Key::Escape)) {
                    self.resume = None
                }
            });
        }
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.save_library();
    }
}
fn main() -> eframe::Result {
    if std::env::args().nth(1).as_deref() == Some("--verify-playback") {
        let r = fixture().and_then(|u| session::verify(&u));
        if let Err(e) = r {
            eprintln!("{e}");
            std::process::exit(1)
        }
        return Ok(());
    }
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
        .expect("Icône intégrée");
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(icon)
            .with_title("Dock IPTV")
            .with_inner_size([1130., 735.])
            .with_min_inner_size([720., 510.]),
        ..Default::default()
    };
    eframe::run_native(
        "Dock IPTV Rust",
        opts,
        Box::new(|cc| Ok(Box::new(Dock::new(&cc.egui_ctx)))),
    )
}

#[cfg(test)]
#[path = "../tests/unit/interface.rs"]
mod tests;
