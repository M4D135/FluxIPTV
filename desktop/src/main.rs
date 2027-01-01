#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod art;
mod assets;
mod backdrop;
mod case;
mod cast;
mod catalog_keys;
mod catalog_ui;
mod chrome;
mod clarity;
mod desk;
mod engine;
mod epg;
#[cfg(target_os = "macos")]
mod external;
mod file_picker;
mod grouping;
mod history;
mod home;
mod ink;
mod liquid;
mod live;
mod login;
mod library;
mod loading;
mod magnifier;
mod media;
mod multitrack;
#[cfg(target_os = "macos")]
mod original;
mod personal;
mod player_ui;
mod preview;
mod preview_scenes;
mod quick;
mod recovery;
mod release;
mod remote;
mod retro;
mod series;
mod session;
mod sleep;
mod settings;
mod skins;
mod source_refresh;
mod source_sheet;
mod startup;
mod vibe;
mod storage;
mod studio;
mod trailer;
mod transfer;
mod type_line;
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
    local_media("mire.mp4", include_bytes!("../assets/mire.mp4"))
}
fn local_media(name: &str, bytes: &[u8]) -> Result<String, String> {
    let p = root().join(name);
    std::fs::create_dir_all(root())
        .and_then(|_| std::fs::write(&p, bytes))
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
    startup: Option<startup::Screen>,
    liquid: Option<liquid::Glass>,
    ink: Option<ink::Ink>,
    desk: desk::Desk,
    source: Option<Source>,
    catalog: Catalog,
    guide: Option<Guide>,
    results: Vec<usize>,

    draft: source_sheet::Draft,
    query: String,
    group: String,
    tab: usize,
    release: release::Versions,
    import: Pending<(Source, Catalog)>,
    refresh: source_refresh::Refresh,
    prompt: login::Prompt,
    epg: epg::Schedules,
    schedule: Pending<Guide>,
    season: Pending<(Vec<Item>, Option<String>)>,
    movie: Pending<MovieInfo>,
    metadata: Option<MovieInfo>,
    episodes: Vec<Item>,
    notice: String,
    selected: Option<usize>,
    loading_form: bool,
    lib: Library,
    profiles: Profiles,
    new_profile: String,
    damaged: bool,
    session: Option<Session>,
    preview: preview::Preview,
    resume: Option<Item>,
    saved: Option<Instant>,
    full: bool,
    mini: Option<player_ui::Window>,
    sort: bool,
    priority: usize,
    timer: Option<Instant>,
    player_settings: bool,
    sleep_minutes: u64,
    sleep_episodes: usize,
    remaining_episodes: Option<usize>,
    playing_episode: Option<usize>,
    episode_picker: Option<series::Browser>,
    series: series::Browser,
    studio: studio::Studio,
    cycle: studio::Cycle,
    remote: remote::Remote,
    trailer: trailer::Trailer,
    tmdb_input: String,
    tmdb_status: String,
    versions: dock_core::versions::Versions,
    year: u64,
}
#[cfg(windows)]
fn taskbar_icon(cc: &eframe::CreationContext<'_>) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        LoadImageW, SendMessageW, ICON_BIG, IMAGE_ICON, LR_DEFAULTSIZE, LR_SHARED, WM_SETICON,
    };
    let Ok(handle) = cc.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(window) = handle.as_raw() else {
        return;
    };
    let Some(instance) = window.hinstance else {
        return;
    };
    // winit sets the small title-bar icon. Use the same group from the PE
    // for the Windows taskbar and Alt+Tab. Shared icons belong to the OS.
    unsafe {
        let icon = LoadImageW(
            instance.get() as _,
            1usize as _,
            IMAGE_ICON,
            0,
            0,
            LR_DEFAULTSIZE | LR_SHARED,
        );
        if !icon.is_null() {
            SendMessageW(window.hwnd.get() as _, WM_SETICON, ICON_BIG as _, icon as _);
        }
    }
}

fn desktop_fonts() -> egui::FontDefinitions {
    // Match the system fonts used by the original Mac and Electron clients.
    // Always register a bold family, even on a minimal Linux installation.
    #[cfg(target_os = "macos")]
    let faces = [(
        "/System/Library/Fonts/SFNS.ttf",
        "/System/Library/Fonts/HelveticaNeue.ttc",
        1,
    )];
    #[cfg(windows)]
    let faces = [
        (
            r"C:\Windows\Fonts\arial.ttf",
            r"C:\Windows\Fonts\arialbd.ttf",
            0,
        ),
        (
            r"C:\Windows\Fonts\segoeui.ttf",
            r"C:\Windows\Fonts\segoeuib.ttf",
            0,
        ),
    ];
    #[cfg(not(any(windows, target_os = "macos")))]
    let faces = [
        (
            "/usr/share/fonts/truetype/liberation2/LiberationSans-Regular.ttf",
            "/usr/share/fonts/truetype/liberation2/LiberationSans-Bold.ttf",
            0,
        ),
        (
            "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
            0,
        ),
        (
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
            0,
        ),
    ];
    let mut fonts = egui::FontDefinitions::default();
    let mut heavy = Vec::new();
    for (plain, bold, index) in faces {
        let Ok(bytes) = std::fs::read(plain) else {
            continue;
        };
        fonts
            .font_data
            .insert("ui".into(), egui::FontData::from_owned(bytes).into());
        fonts
            .families
            .get_mut(&egui::FontFamily::Proportional)
            .unwrap()
            .insert(0, "ui".into());
        if let Ok(bytes) = std::fs::read(bold) {
            let mut font = egui::FontData::from_owned(bytes);
            font.index = index;
            fonts.font_data.insert("heavy".into(), font.into());
            heavy.push("heavy".into());
        }
        break;
    }
    heavy.extend(
        fonts.families[&egui::FontFamily::Proportional]
            .iter()
            .cloned(),
    );
    fonts
        .families
        .insert(egui::FontFamily::Name("heavy".into()), heavy);
    fonts
}
impl Dock {
    fn new(ctx: &Context) -> Self {
        // Test harnesses and the demo never load the user's profile.
        Self::with_profile(ctx, true, Ok(Default::default()), desktop_fonts())
    }

    fn with_profile(
        ctx: &Context,
        transient: bool,
        loaded: Result<(Profiles, personal::Home), &'static str>,
        fonts: egui::FontDefinitions,
    ) -> Self {
        ctx.set_theme(egui::Theme::Dark);
        ctx.set_visuals(egui::Visuals::dark());
        ctx.set_fonts(fonts);
        ctx.style_mut(|s| {
            s.spacing.item_spacing = egui::vec2(10., 10.);
            s.spacing.button_padding = egui::vec2(12., 7.);
            s.visuals.override_text_color = Some(Color::WHITE);
            s.visuals.panel_fill = INK;
            s.visuals.extreme_bg_color = TILE;
            s.visuals.selection.bg_fill = Color::from_rgb(24, 103, 91);
            s.visuals.widgets.active.bg_fill = MINT;
            s.visuals.window_fill = INK;
        });
        let damaged = loaded.is_err();
        let notice = loaded
            .as_ref()
            .err()
            .map(|e| format!("{e} Accès suspendu pour préserver les données."))
            .unwrap_or_default();
        let (profiles, mut home) = loaded.unwrap_or_default();
        if home.device_language {
            home.english = settings::device_english();
        }
        if home.order.iter().copied().collect::<BTreeSet<_>>() != (1..=6).collect()
            || home.order.len() != 6
        {
            home.order = (1..=6).collect();
            home.back_mode = 3;
            home.grid = true;
            home.zoom = 2;
            home.focus = 1;
            home.auto_preview = true;
            home.preview_delay = 1;
        }
        let person = home
            .people
            .get(profiles.current())
            .cloned()
            .unwrap_or_default();
        let mut d = Self {
            sleep_minutes: 30,
            sleep_episodes: 1,
            lib: profiles.library().clone(),
            profiles,
            damaged,
            notice,
            desk: desk::Desk {
                home,
                person,
                transient,
                bar: true,
                ..Default::default()
            },
            ..Default::default()
        };
        ctx.set_zoom_factor(d.desk.person.scale.clamp(100, 160) as f32 / 100.);
        #[cfg(target_os = "macos")]
        if std::env::args().nth(1).as_deref() == Some("--verify-original-epg") {
            d.desk.home.auto_preview = false;
            d.desk.person.still = true;
            d.desk.preview_path = std::env::args_os().nth(2).map(PathBuf::from);
            return d;
        }
        if !cfg!(test) && transient {
            if std::env::args().nth(1).as_deref() == Some("--preview") {
                if let Some(
                    mode @ ("studio" | "studio-en" | "studio-full" | "fonds" | "fonds-en"
                    | "fonds-full"),
                ) = std::env::args().nth(4).as_deref()
                {
                    d.desk.home.english = mode.ends_with("-en");
                    d.studio.demo(&d.desk.home, mode.starts_with("studio"));
                    if mode.ends_with("-full") {
                        d.studio.fullscreen();
                    }
                }
                if std::env::args().nth(4).as_deref() == Some("remote") {
                    d.desk.home.remote = true;
                }
                d.desk.preview_path = std::env::args_os().nth(2).map(PathBuf::from);
                d.desk.person.still = !d.studio.open;
                if let Some((theme, edge)) = std::env::args()
                    .nth(4)
                    .and_then(|mode| {
                        let (t, e) = mode.strip_prefix("theme-")?.split_once('-')?;
                        Some((t.parse::<usize>().ok()?, e.parse::<usize>().ok()?))
                    })
                    .filter(|(t, e)| *t < desk::THEMES.len() && *e < 4)
                {
                    d.desk.home.theme = theme;
                    d.desk.home.edge = edge;
                    d.desk.home.hide_bar = false;
                }
                match std::env::args().nth(4).as_deref() {
                    Some("group-year") => d.desk.home.grouping = grouping::By::Year,
                    Some("group-letter") => d.desk.home.grouping = grouping::By::Letter,
                    Some("group-genre") => d.desk.home.grouping = grouping::By::Genre,
                    Some("compact") => d.desk.home.compact = true,
                    Some("wide") => d.desk.home.display = 2,
                    Some("list") => d.desk.home.grid = false,
                    Some("large") => d.desk.home.display = 1,
                    Some("airy") => d.desk.home.spacing = 1,
                    Some("spaced") => d.desk.home.spacing = 2,
                    Some("names") => d.desk.home.show_titles = true,
                    Some("wide-compact") => {d.desk.home.display = 2;d.desk.home.compact = true;}
                    Some("list-compact") => {d.desk.home.grid = false;d.desk.home.compact = true;}
                    Some("shade-strong") => d.desk.home.shade = backdrop::Shade::Strong,
                    Some("shade-none") => d.desk.home.shade = backdrop::Shade::None,
                    Some("studio-phosphor") => d.studio.preview_theme(&d.desk.home,14),
                    Some("studio-store") => d.studio.open_shelf(&d.desk.home,false),
                    Some("horizontal") => {
                        d.desk.home.spacing = 2;
                        d.desk.home.horizontal = true;
                    }
                    _ => {}
                }
                d.desk.settings = match std::env::args().nth(4).as_deref() {
                    Some("sources") => 4,
                    Some("dock-settings") => 2,
                    Some("video-settings" | "keys-settings-pages") => 0,
                    Some("remote-settings") => 8,
                    Some("audio-settings") => 10,
                    Some("library-settings") => 3,
                    Some("live-settings") => 9,
                    Some("versions" | "keys-settings-dock") => 11,
                    Some("shade" | "keys-settings") => 7,
                    Some("transfer") => 6,
                    _ => 1,
                };
                if let Some(
                    mode @ ("home-films" | "home-series" | "home-resume" | "home-ring"
                    | "home-lift" | "home-halo"),
                ) = std::env::args().nth(4).as_deref()
                {
                    d.desk.keys = matches!(mode, "home-ring" | "home-halo" | "home-lift");
                    d.desk.home.focus = match mode {
                        "home-ring" => 0,
                        "home-halo" => 1,
                        "home-lift" => 2,
                        _ => d.desk.home.focus,
                    };
                    d.desk.focus = if mode == "home-series" { 2 } else { 1 };
                    d.desk.person.still = false;
                    d.desk.lens_preview = Some(d.desk.focus as f32);
                }
                d.desk.home.auto_preview =
                    matches!(std::env::args().nth(4).as_deref(), Some("live"));
                d.desk.preview_play = matches!(
                    std::env::args().nth(4).as_deref(),
                    Some("video-settings" | "keys-player" | "player-banner" | "keys-zap" | "keys-episode-banner" | "player-episode-paused" | "play" | "delayed" | "zap" | "languages" | "live-play" | "guide-play" | "episodes")
                );
                d.desk.preview_detail = matches!(
                    std::env::args().nth(4).as_deref(),
                    Some("keys-episode-banner" | "player-episode-paused" | "series-episode-detail" | "detail" | "cast" | "back" | "trailer" | "collector" | "vhs" | "episodes")
                );
                d.desk.preview_space = std::env::args()
                    .nth(3)
                    .and_then(|n| n.parse::<usize>().ok())
                    .unwrap_or_default()
                    .min(9);
            }
            if d.desk.preview_path.is_some()
                && matches!(
                    std::env::args().nth(4).as_deref(),
                    Some("source" | "m3u" | "file" | "add-source")
                )
            {
                d.loading_form = true;
                d.draft = source_sheet::Draft::example(&std::env::args().nth(4).unwrap());
            } else {
                d.demo(ctx)
            }
        } else if !damaged && !d.desk.home.startup.is_empty() {
            d.saved_source(ctx, d.desk.home.startup.clone())
        } else if !damaged && !transient && !d.desk.person.child && d.desk.home.sources.is_empty() {
            d.loading_form = true;
            d.desk.bar = false;
        }
        d
    }
    fn save_library(&mut self) {
        if let Some(s) = &self.session {
            s.record(&mut self.lib)
        }
        if self.damaged {
            return;
        }
        let mut stored = self.lib.clone();
        if let Some(volume) = self.desk.muted {
            stored.volume = volume;
        }
        self.profiles.update(&stored);
        self.desk
            .home
            .people
            .insert(self.profiles.current().into(), self.desk.person.clone());
        self.desk.library(&self.lib);
        self.home_selections();
        self.refresh_rail();
        self.desk.changed = false;
        if !self.desk.transient && storage::persist(&self.profiles, &self.desk.home).is_err() {
            self.notice = "Impossible d’enregistrer la progression.".into()
        }
        self.saved = Some(Instant::now());
    }
    fn switch(&mut self, name: &str, authorized: bool) {
        self.tmdb_input.clear();
        self.tmdb_status.clear();
        if name.trim() == self.profiles.current() {
            return;
        }
        if self.desk.person.child && !authorized {
            self.desk.secret.clear();
            self.desk.unlock = Some(name.into());
            return;
        }
        self.save_library();
        if let Err(e) = self.profiles.select(name) {
            self.notice = e.into();
            return;
        }
        self.epg.permissions_changed(&self.catalog);
        self.desk.guide_url.clear();
        self.release = Default::default();
        self.lib = self.profiles.library().clone();
        let home = std::mem::take(&mut self.desk.home);
        let person = home
            .people
            .get(self.profiles.current())
            .cloned()
            .unwrap_or_default();
        let store = self.desk.store.take();
        self.desk = desk::Desk {
            home,
            person,
            store,
            transient: self.desk.transient,
            bar: true,
            ..Default::default()
        };
        self.desk.person.active_source = self.source.as_ref().map(Source::id).unwrap_or_default();
        self.desk.index(&self.catalog);
        self.draft = Default::default();
        self.new_profile.clear();
        self.notice.clear();
        self.loading_form = false;
        self.import = None;
        self.refresh.cancel();
        self.tab = 0;
        self.query.clear();
        self.group.clear();
        self.go(0);
        self.save_library();
    }
    fn profile_menu(&mut self, ui: &mut Ui) {
        let mut next = None;
        ui.menu_button(format!("{} ▾", self.profiles.current()), |ui| {
            ui.label(desk::translated(
                self.desk.home.english,
                "Profils de lecture",
            ));
            for name in self.profiles.names() {
                if ui
                    .selectable_label(self.profiles.current() == name, name)
                    .clicked()
                {
                    next = Some(name.to_owned());
                    ui.close_menu();
                }
            }
            if self.desk.person.child {
                return;
            }
            ui.separator();
            ui.add(
                egui::TextEdit::singleline(&mut self.new_profile)
                    .char_limit(32)
                    .hint_text(desk::translated(self.desk.home.english, "Nouveau profil")),
            );
            if ui
                .button(desk::translated(self.desk.home.english, "Créer ou ouvrir"))
                .clicked()
            {
                next = Some(std::mem::take(&mut self.new_profile));
                ui.close_menu();
            }
            ui.small(desk::translated(
                self.desk.home.english,
                "Favoris, progression et réglages séparés.",
            ));
        });
        if let Some(name) = next {
            self.switch(&name, false)
        }
    }
    fn saved_source(&mut self, ctx: &Context, id: String) {
        if self.desk.store.is_some() || self.import.is_some() {
            return;
        }
        self.desk.remember = false;
        self.desk.updating = None;
        self.prompt = Default::default();
        self.open_saved(ctx, id);
    }
    fn dismiss_details(&mut self) {
        self.desk.full_description = false;
        self.desk.sleeve = Default::default();
        self.series = Default::default();
        self.trailer = Default::default();
        self.playing_episode = None;
        self.selected = None;
        self.episodes.clear();
        self.season = None;
        self.movie = None;
        self.metadata = None;
    }
    fn select(&mut self, ctx: &Context, i: usize) {
        if !self
            .catalog
            .items
            .get(i)
            .is_some_and(|it| self.desk.person.permits(it))
        {
            return;
        }
        self.dismiss_details();
        self.selected = Some(i);
        if self.catalog.items[i].id == "demo-series" {
            self.episodes = (0..192)
                .map(|n| Item {
                    id: format!("demo-series:episode:{n}"),
                    title: format!("Épisode {}", n % 16 + 1),
                    group: format!("Les saisons · Saison {}", n / 16 + 1),
                    kind: Kind::Episode,
                    logo: format!("demo-landscape-{}", (n + 2) % 3),
                    description: "Épisode de démonstration locale.".into(),
                    ..self.catalog.items[i].clone()
                })
                .collect();
        }
        let Some(src @ Source::Xtream { .. }) = self.source.clone() else {
            return;
        };
        let it = self.catalog.items[i].clone();
        match it.kind {
            Kind::Series if it.url.is_empty() => {
                self.season = Some(task(ctx, move || dock_core::episodes_with_trailer(&src, &it)))
            }
            Kind::Movie => self.movie = Some(task(ctx, move || dock_core::movie_info(&src, &it))),
            _ => {}
        }
    }
    fn poll(&mut self, ctx: &Context) {
        self.poll_guide(ctx);
        if self.session.is_some() {
            return;
        }
        self.poll_transfer();
        if let Some(res) = finished(&mut self.desk.store) {
            match res {
                Ok(()) => {
                    if let Some(source) = &self.source {
                        self.desk.home.stored(
                            source,
                            &self.desk.name,
                            self.catalog.items.len(),
                            self.refresh.updating_saved,
                        );
                        self.desk.name.clear();
                        self.save_library()
                    }
                }
                Err(e) => self.notice = e,
            }
        }
        if let Some(result) = self.poll_import() {
            match result {
                Err(e) => self.notice = e,
                Ok((source, cat)) => {
                    self.year += 1;
                    let refresh = self.source.as_ref().is_some_and(|s| s.id() == source.id());
                    let previous = refresh.then(|| self.place());
                    if self.desk.remember && !self.desk.transient && self.desk.store.is_none() {
                        let src = source.clone();
                        let data = cat.clone();
                        let updating = self.refresh.updating_saved;
                        self.desk.store = Some(task(ctx, move || {
                            if updating {
                                storage::update(&src, &data)
                            } else {
                                storage::save(&src, &data)
                            }
                        }));
                    }
                    self.desk.remember = false;
                    self.desk.updating = None;
                    if self.desk.transient
                        && self.desk.preview_space == 5
                        && !refresh
                        && matches!(&source,Source::Playlist(v) if v=="demo")
                    {
                        for item in cat.items.iter().take(5) {
                            self.lib.favorites.insert(item.id.clone());
                        }
                    }
                    self.desk.person.active_source = source.id();
                    self.desk.transfer = Default::default();
                    engine::prepare_local(&cat.items[0].url);
                    self.desk.index(&cat);
                    self.desk.library(&self.lib);
                    self.source = Some(source);
                    self.versions = dock_core::versions::Versions::new(&cat);
                    self.catalog = cat;
                    self.desk.rail = Default::default();
                    self.home_selections();
                    self.refresh_rail();
                    self.guide = None;
                    self.epg = Default::default();
                    self.reload_xml(ctx);
                    self.loading_form = false;
                    self.draft = Default::default();
                    self.dismiss_details();
                    self.resume = None;
                    self.playing_episode = None;
                    if let Some(loc) = previous {
                        self.enter(loc)
                    } else {
                        self.desk.space = 0;
                        self.tab = 0;
                        self.group.clear();
                        self.query.clear();
                        self.go(if self.catalog.items.first().is_some_and(|item|item.kind==Kind::Series && item.id.starts_with("video:")) {
                            3
                        } else if dock_core::media::video_library(&self.catalog) {
                            2
                        } else {
                            self.desk.preview_space
                        });
                        if self.desk.preview_path.is_some() {
                            self.preview_scene(ctx, &std::env::args().nth(4).unwrap_or_default());
                        }
                        if self.desk.preview_path.is_some() && self.desk.preview_space == 5
                            && std::env::args().nth(4).as_deref() == Some("lists")
                        {
                            for (name, id) in [("Cinéma du soir", 0), ("À voir en famille", 1)] {
                                self.desk.person.shelves.push(personal::Shelf {
                                    title: name.into(),
                                    kind: "movie".into(),
                                    items: vec![format!("demo-movie-{id}")],
                                    ..Default::default()
                                });
                            }
                            self.open_shelf(0);
                        }
                        if self.desk.preview_path.is_some() && self.desk.preview_space == 2 {
                            if let Some(mode @ ("filters" | "organize")) = std::env::args().nth(4).as_deref() {
                                self.desk.locale = ["en".into(), "fr".into()].into();
                                self.desk.remember_locale();
                                self.desk.organizing = mode == "organize";
                                self.desk.edit_preferences(|prefs| prefs.pin("FR - DRAME".into()));
                                self.filter();
                            }
                        }
                        if self.desk.preview_path.is_some() && self.desk.preview_space == 7 {
                            self.preview_listing(
                                std::env::args().nth(4).as_deref().unwrap_or_default(),
                            );
                        }
                        if self.desk.preview_path.is_some()
                            && std::env::args().nth(4).as_deref() == Some("pages")
                            && self.results.len() > 1
                        {
                            self.desk.cursor = 1;
                        }
                        if self.desk.preview_path.is_some()
                            && matches!(
                                std::env::args().nth(4).as_deref(),
                                Some("dock" | "fan" | "home-resume")
                            )
                        {
                            // Same titles as CatalogUISmoke's full dock, including the first
                            // episode of season 3 and episode 15 of season 12.
                            self.desk.person.pinned = [
                                "demo-live-0",
                                "demo-movie-1",
                                "demo-series",
                                "demo-series:episode:32",
                                "demo-series:episode:190",
                            ]
                            .map(str::to_string)
                            .into();
                            for (episode, label) in [(32, "S3"), (190, "S12·E15")] {
                                self.desk
                                    .person
                                    .episode_labels
                                    .insert(format!("demo-series:episode:{episode}"), label.into());
                            }
                            self.lib.favorite("demo-live-0");
                            self.lib.record("demo-movie-4", 2520000, 6480000, 3);
                            history::visit(&mut self.lib, "demo-live-5", 2);
                            self.desk.library(&self.lib);
                            self.desk.person.shelves.push(personal::Shelf {
                                title: "Favoris".into(),
                                items: [3, 0, 2, 5, 8].map(|n| format!("demo-movie-{n}")).into(),
                                dock: true,
                                ..Default::default()
                            });
                            self.home_selections();
                            self.refresh_rail();
                            if std::env::args().nth(4).as_deref() == Some("fan") {
                                self.desk.rail.chosen = Some(5)
                            }
                        }
                        if self.desk.preview_detail {
                            if let Some(&i) = self.results.first() {
                                self.select(ctx, i);
                                if self.catalog.items[i].id == "demo-series" {
                                    let length = 42 * 60_000;
                                    self.lib.record(&self.episodes[0].id, length, length, 1);
                                    self.lib.record(
                                        &self.episodes[1].id,
                                        length * 36 / 100,
                                        length,
                                        2,
                                    );
                                    let mode = std::env::args().nth(4).unwrap_or_default();
                                    if mode == "series-episode-detail" {
                                        self.series.target = Some((self.episodes[189].id.clone(), false));
                                    } else if self.desk.preview_play {
                                        self.lib.volume = 0;
                                        self.episode(ctx, 176);
                                        if mode != "player-episode-paused" {
                                            let cursor = if mode == "episodes" { 161 } else { 177 };
                                            self.episode_picker = Some(series::Browser::for_playback(&self.episodes,cursor,&self.lib));
                                            self.desk.flyout = series::banner::ID;
                                        }
                                    }
                                }
                                if let Some(action @ ("collector" | "vhs")) =
                                    std::env::args().nth(4).as_deref()
                                {
                                    self.desk.home.collector = action == "collector";
                                    self.desk.home.case_format =
                                        if action == "vhs" { 2 } else { 1 };
                                    self.desk.sleeve.three_quarters();
                                }
                                if std::env::args().nth(4).as_deref() == Some("trailer") {
                                    self.desk.sleeve.show_back();
                                    let item = &self.catalog.items[i];
                                    self.trailer.stream = Some(item.url.clone());
                                    self.trailer
                                        .start(ctx, item, item.url.clone(), &self.lib, 500);
                                }
                                if std::env::args().nth(4).as_deref() == Some("back") {
                                    self.desk.sleeve.flip()
                                }
                            }
                        } else if self.desk.preview_play {
                            if let Some(&i) = self.results.first() {
                                let mode = std::env::args().nth(4).unwrap_or_default();
                                let i = if mode == "keys-zap" { self.results.get(1).copied().unwrap_or(i) } else { i };
                                let mut it = self.catalog.items[i].clone();
                                if mode == "delayed" {
                                    it.url = "dock-demo://transport".into();
                                }
                                self.lib.volume = 0;
                                self.watch(ctx, it, 0);
                                self.desk.channel_bar = mode == "zap";
                                self.player_settings = mode == "video-settings";
                                self.desk.show_channel = matches!(mode.as_str(), "keys-zap" | "player-banner");
                                if mode == "keys-player" { self.desk.transport_focus = Some(33); }
                                if mode == "guide-play" {
                                    self.guide = Some(epg::sample(&self.catalog));
                                    self.desk.flyout = 91;
                                }
                                if mode == "languages" {
                                    self.desk.flyout = 33
                                }
                            }
                        }
                    }
                }
            }
        }
        self.poll_refresh(ctx);
        if let Some(Ok(mut info)) = finished(&mut self.movie) {
            if let Some(extra) = self.metadata.take() {
                dock_core::enrichment::merge(&mut info, extra);
            }
            self.metadata = Some(info);
        }
        if let Some(result) = finished(&mut self.season) {
            match result {
                Ok((v, trailer)) => {
                    if let Some(url) = trailer {
                        self.metadata.get_or_insert_with(Default::default).trailer = Some(url);
                    }
                    if let Some(i) = self.selected {
                        self.desk.person.observe(&self.catalog.items[i].id, &v);
                        self.desk.changed = true;
                    }
                    self.episodes = v;
                    trailer::fill_episodes(&mut self.episodes, &self.trailer.extra);
                }
                Err(e) => self.notice = e,
            }
        }
    }
    fn filter(&mut self) {
        self.epg.close_panel();
        let kind = if self.desk.space == 5 {
            KINDS[self.desk.favorite_kind.min(3)].1
        } else {
            KINDS[self.tab].1
        };
        let sh = self
            .desk
            .shelf
            .and_then(|n| self.desk.person.shelves.get(n));
        let history = history::History::from(&self.lib);
        let slot = self.desk.locale_slot();
        let mut totals = std::collections::BTreeMap::new();
        let mut groups = grouping::Groups::default();
        let by = self.desk.home.grouping.for_space(self.desk.space);
        self.results = self.catalog.search(&self.query, kind, None);
        self.desk.subset = [0; 3];
        self.results.retain(|&i| {
            let it = &self.catalog.items[i];
            if !self.desk.person.permits(it) {
                return false;
            }
            if let Some(s) = sh {
                if !s.available(&self.desk.person.active_source)
                    || !s.language(self.desk.codes.get(i).copied())
                    || !s.accepts(it, &self.lib)
                {
                    return false;
                }
            } else if self.tab == 4 && !self.lib.favorites.contains(&it.id)
                || self.tab == 5 && history.progress(&it.id).is_none()
                || self.desk.space == 9 && !history.has(&it.id)
            {
                return false;
            }
            let code = self.desk.codes.get(i).copied().unwrap_or("unclassified");
            let matches_locale = self.desk.locale.is_empty() || self.desk.locale.contains(code);
            self.desk.subset[0] += usize::from(matches_locale);
            self.desk.subset[1] += usize::from(self.lib.favorites.contains(&it.id));
            self.desk.subset[2] += usize::from(history.progress(&it.id).is_some());
            if self.desk.scope == 1 && !self.lib.favorites.contains(&it.id)
                || self.desk.scope == 2 && history.progress(&it.id).is_none()
            {
                return false;
            }
            if slot.is_none() {
                *totals.entry(code).or_insert(0) += 1;
            }
            // Favorites and Continue Watching stay complete under a catalog filter.
            if self.desk.scope == 0 && !matches_locale {
                return false;
            }
            groups.include(by, it, &self.group)
        });
        self.desk.totals = match slot {
            Some(i) => self.desk.catalog_totals[i]
                .iter()
                .map(|(&code, &n)| (code, n))
                .collect(),
            None => totals.into_iter().collect(),
        };
        let mut rows = groups.finish(by, self.desk.home.source_order, self.desk.home.english);
        if by == grouping::By::Provider {
            if let Some(prefs) = slot.and_then(|i| self.desk.preferences(i)) {
                prefs.arrange(&mut rows);
            }
        }
        self.desk.filtered_groups = rows;
        self.desk.category = self
            .desk
            .filtered_groups
            .iter()
            .position(|r| r.key == self.group)
            .map_or(0, |i| i + 1);
        if self.tab == 5 || self.desk.space == 9 || sh.is_some_and(|s| s.order == "recent") {
            self.results.sort_by_key(|&i| {
                std::cmp::Reverse(history.order(&self.catalog.items[i].id, self.tab == 5))
            })
        } else if self.sort || sh.is_some_and(|s| s.order == "name") {
            self.results.sort_by_cached_key(|&i| {
                self.desk
                    .person
                    .caption(&self.catalog.items[i])
                    .to_lowercase()
            })
        } else if self.priority > 0 && sh.is_none() && matches!(self.desk.space, 1..=3 | 7) {
            self.results.sort_by_key(|&i| {
                let item = &self.catalog.items[i];
                std::cmp::Reverse(match self.priority {
                    1 => item.added_on,
                    2 => item
                        .year
                        .or_else(|| dock_core::discovery::year(&item.title)),
                    _ => item.rating_milli,
                })
            });
        } else if let Some(sh) = sh.filter(|s| !s.items.is_empty()) {
            let order: std::collections::HashMap<_, _> =
                sh.items.iter().enumerate().map(|(n, id)| (id, n)).collect();
            self.results.sort_by_key(|&i| {
                order
                    .get(&self.catalog.items[i].id)
                    .copied()
                    .unwrap_or(usize::MAX)
            });
        }
        self.desk.cursor = 0;
        self.desk.jump = true;
    }
    fn watch(&mut self, ctx: &Context, item: Item, at: u64) {
        self.resume = None;
        self.desk.flyout = 0;
        self.desk.transport_focus = None;
        self.desk.show_channel = item.kind == Kind::Live && self.session.is_some();
        self.desk.stay = Some(Instant::now());
        self.desk.channels = Default::default();
        self.desk.dial = Default::default();
        self.desk.channel_bar = false;
        if item.kind == Kind::Live {
            self.desk.playing_group = self
                .results
                .iter()
                .copied()
                .filter(|&i| {
                    self.catalog.items[i].kind == Kind::Live
                        && self.desk.person.permits(&self.catalog.items[i])
                })
                .collect();
            if !self
                .desk
                .playing_group
                .iter()
                .any(|&i| self.catalog.items[i].id == item.id)
            {
                self.desk.playing_group = self
                    .catalog
                    .items
                    .iter()
                    .enumerate()
                    .filter_map(|(i, it)| {
                        (it.kind == Kind::Live && self.desk.person.permits(it)).then_some(i)
                    })
                    .collect();
            }
            self.desk.zap_cursor = self
                .desk
                .playing_group
                .iter()
                .position(|&i| self.catalog.items[i].id == item.id)
                .unwrap_or_default();
        }
        let reuse = if item.id.starts_with("trailer-") {
            self.trailer
                .session
                .take()
                .filter(|clip| clip.item.id == item.id && clip.item.url == item.url)
        } else {
            self.preview.promote(&item, &self.lib)
        };
        self.trailer.session = None;
        let alternates: Vec<_> = self
            .selected
            .filter(|&i| self.catalog.items[i].id == item.id)
            .and(self.metadata.as_ref())
            .into_iter()
            .flat_map(|m| &m.playback_urls)
            .filter(|v| **v != item.url)
            .take(2)
            .cloned()
            .collect();
        self.session = None;
        match reuse.map_or_else(
            || {
                Session::with_mode(
                    ctx,
                    item,
                    &self.lib,
                    at,
                    self.desk.home.cache,
                    self.desk.home.live_history,
                )
            },
            Ok,
        ) {
            Ok(mut s) => {
                s.recovery.replay = recovery::origin(&self.catalog, &s.item, &self.desk.person);
                s.alternates = alternates;
                s.detail = self.desk.home.detail;
                self.session = Some(s);
                self.saved = Some(Instant::now());
                self.notice.clear();
            }
            Err(e) => self.notice = e,
        }
    }
    fn play(&mut self, ctx: &Context, item: Item) {
        let at = if item.kind == Kind::Live { 0 } else { self.lib.resume(&item.id) };
        if at > 0 && !self.desk.person.no_resume_prompt {
            self.resume = Some(item)
        } else {
            self.watch(ctx, item, at)
        }
    }
    fn close_video(&mut self, ctx: &Context) {
        if let Some(previous) = self.mini.take() {
            self.full = previous.restore(ctx);
        }
        self.save_library();
        if let Some(s) = self.session.as_ref() {
            self.desk.diagnosis=format!("Dernière lecture · {} images affichées · {} perdues · {} reconnexions · {} recalages",s.stats.0,s.stats.2,s.attempts,s.watch.resyncs);
        }
        self.session = None;
        if let Some(v) = self.desk.muted.take() {
            self.lib.volume = v;
        }
        self.cancel_sleep();
        self.player_settings = false;
        if self.full {
            self.full = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
        }
        if matches!(self.tab, 4 | 5) || self.desk.space == 9 || self.desk.scope > 0 {
            self.filter();
        }
    }
    fn details(&mut self, ctx: &Context, i: usize) {
        let mut other = None;

        if !self.desk.sleeve.back() {
            if let Some(s) = self.trailer.session.as_mut().filter(|s| !s.paused) {
                s.pause();
            }
        }
        let item = &self.catalog.items[i];
        let mut open = true;
        let mut selected = None;
        let region = ctx.screen_rect();
        let u = chrome::unit(region.size());
        let w = region.width();
        let h = region.height();
        let fullscreen = item.kind != Kind::Live;
        let demo = item.id == "demo-movie-0";
        let names = if demo {
            cast::demo(self.desk.preview_path.is_some() && std::env::args().nth(4).as_deref() == Some("cast"))
        } else {
            self.metadata.as_ref().map_or_else(Vec::new, |m| chrome::names(&m.cast, 120))
        };
        let strip = (fullscreen && !names.is_empty()).then(|| cast::Strip::new(region));
        let panel_height = strip.as_ref().map_or(h - 125. * u, |row| {
            row.bounds.top() - region.top() - 51. * u
        });
        let year = catalog_ui::release_year(item).map(|y| y.to_string());
        let date = self
            .metadata
            .as_ref()
            .map(|m| m.release_date.as_str())
            .filter(|s| !s.is_empty())
            .or(year.as_deref());
        let release = date.unwrap_or(&item.title);
        let mut frame = egui::Window::new("Fiche")
            .id(egui::Id::new(("detail", i, self.year)))
            .collapsible(false)
            .resizable(false)
            .vscroll(true)
            .title_bar(false);
        if fullscreen {
            frame = frame
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .fixed_pos(region.min + egui::vec2(34., 39.) * u)
                .fixed_size(egui::vec2(w * 0.36, panel_height))
                .frame(egui::Frame::NONE);
            let p = ctx.layer_painter(egui::LayerId::background());
            // A fiche opened from home or favourites uses the selected film's own artwork.
            if !self.desk.person.contrast && !self.desk.home.hide_artwork {
                let key = item
                    .id
                    .strip_prefix("demo-movie-")
                    .and_then(|v| v.parse::<usize>().ok())
                    .map(|n| format!("demo-landscape-{}", n % 3));
                if let Some(texture) = self.desk.art.get(
                    ctx,
                    key.as_deref().unwrap_or_else(|| {
                        if self.trailer.extra.backdrop.is_empty() {
                            &item.logo
                        } else {
                            &self.trailer.extra.backdrop
                        }
                    }),
                ) {
                    art::paint(&p, region, texture, true);
                }
            }
            chrome::detail_shade(&p, region);
            let summary = if self.desk.person.spoiler {
                ""
            } else {
                self.metadata
                    .as_ref()
                    .map(|m| m.description.as_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&item.description)
            };
            self.desk.sleeve.paint(
                &p,
                case::Artwork {
                    format: self.desk.home.case_format,
                    collector: self.desk.home.collector,
                    motion: self
                        .trailer
                        .session
                        .as_ref()
                        .and_then(|s| s.texture.as_ref())
                        .map(|t| (t.id(), t.size_vec2())),
                    title: self.desk.person.caption(item),
                    summary,
                    release,
                    image: if self.desk.home.hide_artwork {
                        None
                    } else {
                        self.desk.art.get(
                            ctx,
                            if item.logo.is_empty() {
                                &self.trailer.extra.art
                            } else {
                                &item.logo
                            },
                        )
                    },
                },
                strip.as_ref().map_or(region, |row| row.cover_screen(region)),
            );
            let hint = if self.desk.home.english {
                "Arrows to choose  ·  Select to open  ·  Play to watch  ·  Back to close"
            } else {
                "Directions : choisir  ·  Valider : ouvrir  ·  Lecture : regarder  ·  Retour : fermer"
            };
            p.text(
                egui::pos2(w * 0.5, h - 48. * u),
                egui::Align2::CENTER_CENTER,
                hint,
                egui::FontId::proportional(22. * u),
                Color::WHITE.gamma_multiply(0.7),
            );
        } else {
            frame = frame
                .default_width(w.min(590.))
                .anchor(egui::Align2::CENTER_CENTER, [0., 0.]);
        }
        frame.show(ctx, |ui| {
            ui.set_width(if fullscreen { w * 0.355 } else { w.min(580.) });
            ui.spacing_mut().item_spacing = Vec2::splat(9. * u);
            ui.horizontal(|ui| {
                if chrome::detail_key(ui, &mut self.desk.art, 7, "Retour", Color::WHITE, true) {
                    open = false
                }
                ui.add_space(11. * u);
                if let Some(tex) = self.desk.art.symbol(
                    ctx,
                    match item.kind {
                        Kind::Movie => 2,
                        Kind::Live => 1,
                        _ => 3,
                    },
                ) {
                    let r = ui.allocate_space(Vec2::splat(23. * u)).1;
                    ui.painter().image(
                        tex.0,
                        r,
                        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                        Color::from_rgb(255, 199, 127),
                    );
                }
                ui.label(
                    RichText::new(self.desk.t(match item.kind {
                        Kind::Movie => "CINÉMA",
                        Kind::Live => "TÉLÉVISION",
                        _ => "SÉRIES",
                    }))
                    .font(chrome::bold(19. * u))
                    .extra_letter_spacing(1.3)
                    .color(Color::WHITE.gamma_multiply(0.88)),
                );
            });
            let title = self.desk.person.caption(item).to_owned();
            let title = title.as_str();
            // The film column shares its height with the crew and cast strip.
            // At that width the Swift layout compresses its title to the 60% floor.
            let nominal = if names.is_empty() { 53. } else { 31.8 };
            let name =
                ui.painter()
                    .layout_no_wrap(title.into(), chrome::bold(nominal * u), Color::WHITE);
            let title_size = (nominal * u * ui.available_width() / name.size().x.max(1.))
                .clamp(31.8 * u, nominal * u);
            ui.add(
                egui::Label::new(
                    RichText::new(title)
                        .font(chrome::bold(title_size))
                        .extra_letter_spacing(-0.45),
                )
                .truncate(),
            );
            if item.logo.starts_with("demo-film-") && item.id.starts_with("demo-movie-") {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 11. * u;
                    for (s, symbol) in [
                        (release, Some(41)),
                        ("1 h 48", Some(42)),
                        ("Aventure", None),
                        ("Drame", None),
                    ] {
                        chrome::fact_chip(ui, &mut self.desk.art, s, symbol, u);
                    }
                });
            } else if let Some(info) = self.metadata.as_ref() {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 11. * u;
                    chrome::fact_chip(
                        ui,
                        &mut self.desk.art,
                        &chrome::release_label(date.unwrap_or_default(), self.desk.home.english),
                        Some(41),
                        u,
                    );
                    chrome::fact_chip(
                        ui,
                        &mut self.desk.art,
                        &chrome::title_duration(&info.duration),
                        Some(42),
                        u,
                    );
                    if let Some(note) = info.rating.filter(|n| *n > 0.) {
                        let mut rating = format!("{note:.1}");
                        if !self.desk.home.english {
                            rating = rating.replace('.', ",")
                        }
                        chrome::fact_chip(ui, &mut self.desk.art, &rating, Some(5), u);
                    }
                    chrome::fact_chip(
                        ui,
                        &mut self.desk.art,
                        &chrome::names(&info.country, 2).join(", "),
                        Some(16),
                        u,
                    );
                    let genres = if info.genre.trim().is_empty() {
                        item.genre.as_deref().unwrap_or("")
                    } else {
                        &info.genre
                    };
                    for genre in chrome::names(genres, 5) {
                        chrome::fact_chip(ui, &mut self.desk.art, genre, None, u)
                    }
                });
            } else if date.is_some() || !item.group.is_empty() || item.genre.is_some() {
                ui.horizontal_wrapped(|ui| {
                    if let Some(year) = date {
                        chrome::fact_chip(ui, &mut self.desk.art, year, Some(41), u);
                    }
                    if let Some(genres) = item.genre.as_deref() {
                        for genre in chrome::names(genres, 5) {
                            chrome::fact_chip(ui, &mut self.desk.art, genre, None, u);
                        }
                    } else if !item.group.is_empty() {
                        chrome::fact_chip(ui, &mut self.desk.art, &item.group, None, u);
                    }
                });
            }
            let urls = self
                .metadata
                .as_ref()
                .map_or(&[][..], |m| m.playback_urls.as_slice());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 12. * u;
                if !item.url.is_empty()
                    && (chrome::detail_key(ui, &mut self.desk.art, 11, "Lire", Color::WHITE, true)
                        || ctx.input(|i| i.key_pressed(Key::Space) || i.key_pressed(Key::Enter))
                            && !ctx.wants_keyboard_input()
                            && !self.desk.full_description
                            && self.desk.manage.is_none()
                            && self.resume.is_none())
                {
                    selected = Some(Item {
                        url: urls.first().unwrap_or(&item.url).clone(),
                        ..item.clone()
                    });
                }
                let favorite = self.lib.favorites.contains(&item.id);
                if chrome::detail_key(
                    ui,
                    &mut self.desk.art,
                    if favorite { 5 } else { 35 },
                    "Favoris, listes et dock",
                    Color::GOLD,
                    true,
                ) {
                    self.desk.manage = Some(i);
                    self.desk.edit_title = self.desk.person.caption(item).into();
                }
                if chrome::detail_key(
                    ui,
                    &mut self.desk.art,
                    72,
                    "Description complète",
                    Color::WHITE,
                    !self.desk.person.spoiler,
                ) {
                    self.desk.full_description = true;
                }
                if matches!(item.kind, Kind::Movie | Kind::Series) {
                    if let Some(clip) = self.trailer.control(
                        ui,
                        &mut self.desk,
                        item,
                        self.metadata.as_ref(),
                        &self.lib,
                        None,
                    ) {
                        selected = Some(clip);
                    }
                }
                if chrome::detail_key(
                    ui,
                    &mut self.desk.art,
                    29,
                    "Ma bibliothèque",
                    Color::WHITE,
                    true,
                ) {
                    self.desk.manage = Some(i);
                    self.desk.edit_title = self.desk.person.caption(item).into();
                }
            });
            if let Some(s) = &mut self.trailer.session {
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button(if s.paused {
                            "Reprendre au verso"
                        } else {
                            "Pause"
                        })
                        .clicked()
                    {
                        self.desk.sleeve.show_back();
                        s.pause();
                    }
                    if ui
                        .button(desk::translated(
                            self.desk.home.english,
                            "Voir la bande-annonce",
                        ))
                        .clicked()
                    {
                        selected = Some(s.item.clone());
                    }
                });
            }
            if !self.trailer.message.is_empty() {
                ui.label(&self.trailer.message);
            }
            for j in self.versions.others(i) {
                if let Some(version) = self
                    .catalog
                    .items
                    .get(j)
                    .filter(|v| self.desk.person.permits(v))
                {
                    if ui
                        .button(format!("Autre version · {}", version.title))
                        .clicked()
                    {
                        other = Some(j)
                    }
                }
            }
            if fullscreen {
                if let Some(b) = self.lib.history.get(&item.id).filter(|b| {
                    b.length > 0
                        && (self.lib.resume(&item.id) > 0 || b.at >= b.length - b.length / 50)
                }) {
                    let fraction = (b.at as f32 / b.length as f32).min(1.);
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::ProgressBar::new(fraction)
                                .desired_width(295. * u)
                                .desired_height(10. * u)
                                .fill(Color::from_rgb(255, 195, 124)),
                        );
                        let state = if self.lib.resume(&item.id) > 0 {
                            format!("{} · {:.0} %", self.desk.t("À reprendre"), fraction * 100.)
                        } else {
                            format!("✓ {}", self.desk.t("Vu"))
                        };
                        ui.label(RichText::new(state).size(19. * u).color(Color::LIGHT_GRAY));
                    });
                }
            }
            ui.separator();
            if item.kind == Kind::Series {
                if ui
                    .selectable_label(
                        self.desk.person.followed.contains_key(&item.id),
                        "Suivre cette série",
                    )
                    .clicked()
                {
                    if self.desk.person.followed.remove(&item.id).is_none() {
                        self.desk.person.followed.insert(
                            item.id.clone(),
                            self.episodes.iter().map(|e| e.id.clone()).collect(),
                        );
                    } else {
                        self.desk.person.acknowledge(&item.id);
                    }
                    self.desk.changed = true;
                }
                if self.desk.person.fresh.contains(&item.id)
                    && ui
                        .button(desk::translated(
                            self.desk.home.english,
                            "Nouveaux épisodes · marquer comme consultés",
                        ))
                        .clicked()
                {
                    self.desk.person.acknowledge(&item.id);
                    self.desk.changed = true;
                }
            }

            let desc = self
                .metadata
                .as_ref()
                .map(|m| &m.description)
                .filter(|s| !s.is_empty())
                .unwrap_or(&item.description);
            let info = self.metadata.as_ref();
            let director = if demo {
                "Alexandre Laurent"
            } else {
                info.map_or("", |m| m.director.as_str())
            };
            let crew_height = if demo { 67. } else if director.is_empty() { 0. } else { 36. };
            let crew_top = ui.min_rect().top() + panel_height - crew_height * u;
            if !self.desk.person.spoiler && (fullscreen || !desc.is_empty()) {
                ui.add_space(-6. * u);
                ui.spacing_mut().item_spacing.y = 5. * u;
                ui.label(
                    RichText::new("SYNOPSIS")
                        .font(chrome::bold(19. * u))
                        .extra_letter_spacing(1.3)
                        .color(Color::WHITE.gamma_multiply(0.82)),
                );
                let synopsis = if desc.is_empty() {
                    self.desk.t("Aucune description fournie pour ce titre.")
                } else {
                    desc
                };
                let mut job = egui::text::LayoutJob::simple(
                    synopsis.into(),
                    egui::FontId::proportional(25. * u),
                    Color::WHITE.gamma_multiply(0.94),
                    ui.available_width(),
                );
                job.sections[0].format.line_height = Some(33. * u);
                let limit = if strip.is_some() { crew_top - 10. * u } else { h - 150. * u };
                job.wrap.max_rows = (((limit - ui.cursor().min.y) / (33. * u)).floor()
                    as usize)
                    .max(if strip.is_some() { 1 } else { 3 });
                if ui
                    .add(egui::Label::new(job).sense(egui::Sense::click()))
                    .clicked()
                {
                    self.desk.full_description = true;
                }
            }
            if let Some(info) =
                info.filter(|m| !m.original_title.is_empty() && m.original_title != title)
            {
                ui.label(format!(
                    "{} · {}",
                    self.desk.t("Titre original"),
                    info.original_title
                ));
            }
            if !director.is_empty() {
                let top = if strip.is_some() { crew_top } else { h * 0.84 };
                ui.add_space((top - ui.cursor().min.y).max(6. * u));
                ui.spacing_mut().item_spacing.y = 6. * u;
                for (kind, name) in [
                    ("Réalisation", director),
                    ("Production", if demo { "Marion Dumas" } else { "" }),
                ] {
                    if name.is_empty() {
                        continue;
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(self.desk.t(kind))
                                .size(20. * u)
                                .color(Color::LIGHT_GRAY),
                        );
                        ui.label(RichText::new(name).size(20. * u));
                    });
                }
            }
            if !fullscreen && !names.is_empty() {
                ui.label(format!("{} · {}", self.desk.t("DISTRIBUTION"), names.join(", ")));
            }
            for (n, url) in urls.iter().enumerate().skip(1) {
                if ui.button(format!("Essayer le flux {}", n + 1)).clicked() {
                    selected = Some(Item {
                        url: url.clone(),
                        ..item.clone()
                    });
                }
            }
            if self.season.is_some() || self.movie.is_some() || self.epg.loading(item) {
                ui.spinner();
            }
            if let Some(source) = self.source.as_ref().filter(|_| item.kind == Kind::Live) {
                let t = now() as i64;
                let programmes = self.epg.rows(self.guide.as_ref(), item);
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
                            if ui
                                .button(desk::translated(self.desk.home.english, "Revoir"))
                                .clicked()
                            {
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
        if let Some(row) = strip {
            let enabled = open && !self.desk.full_description && self.desk.manage.is_none() && self.resume.is_none();
            row.show(
                ctx,
                egui::Id::new(("cast", i, self.year)),
                &mut self.desk,
                &names,
                (!demo).then_some(&self.trailer.extra),
                enabled,
            );
        }
        if open && self.desk.full_description {
            let desc = self
                .metadata
                .as_ref()
                .map(|m| m.description.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or(&item.description);
            if chrome::description_screen(
                ctx,
                &mut self.desk.art,
                self.desk.person.caption(item),
                if desc.is_empty() {
                    "Aucune description fournie pour ce titre."
                } else {
                    desc
                },
                self.desk.home.english,
            ) {
                self.desk.full_description = false;
            }
            return;
        }
        if !open
            || ctx.input(|i| i.key_pressed(Key::Escape))
                && self.desk.manage.is_none()
                && self.resume.is_none()
        {
            self.dismiss_details();
        }
        if let Some(n) = other {
            self.select(ctx, n);
            return;
        }
        if let Some(it) = selected {
            self.playing_episode = None;
            self.play(ctx, it)
        }
    }
}
impl Dock {
    fn cinema(&mut self, ctx: &Context) {
        self.desk.art.poll(ctx);
        let s = self.session.as_mut().unwrap();
        let ended = s.update(ctx, &self.lib);
        let finished_episode = ended && s.item.kind == Kind::Episode;
        if self.sleep_due(Instant::now(), finished_episode) {
            self.close_video(ctx);
            return;
        }
        let toggle = !ctx.wants_keyboard_input() && ctx.input(|i| i.key_pressed(Key::S));
        if toggle && (self.player_settings || (self.desk.flyout == 0 && !self.desk.channel_bar)) {
            self.player_settings = !self.player_settings;
            self.desk.settings = 0;
            self.desk.stay = Some(Instant::now());
        }
        if self.player_settings && !ended && self.session.as_ref().is_some_and(|s| !s.error) {
            self.playback_settings(ctx);
            return;
        }
        self.player_settings = false;
        let s = self.session.as_mut().unwrap();
        if self.desk.preview_play && s.item.kind == Kind::Episode && s.texture.is_some() && !s.paused && s.position > 0 {
            s.pause();
        }
        #[cfg(target_os = "macos")]
        if let Some(receive) = &s.recovery.external {
            match receive.try_recv() {
                Ok(true) => {
                    self.close_video(ctx);
                    return;
                }
                Ok(false) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    s.recovery.external = None;
                    s.message = if self.desk.home.english {
                        "Could not open this stream in VLC."
                    } else {
                        "Impossible d’ouvrir le flux dans VLC."
                    }
                    .into();
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    // Ignore repeated confirmations until AppKit responds.
                    if ctx.input(|i| i.key_pressed(Key::Escape)) {
                        self.close_video(ctx);
                    }
                    return;
                }
            }
        }
        if s.stats.0 >= 5 || s.position > 0 {
            s.restore_tracks(&self.desk.person);
        }
        let (pt, activity) = ctx.input(|i| {
            (
                i.pointer.hover_pos(),
                i.pointer.any_down() || !i.keys_down.is_empty() || i.raw_scroll_delta != Vec2::ZERO,
            )
        });
        if activity || pt != self.desk.pointer {
            self.desk.stay = Some(Instant::now());
        }
        let episode = self.playing_episode.filter(|&n| {
            s.item.kind == Kind::Episode
                && self.episodes.get(n).is_some_and(|e| e.id == s.item.id)
        });
        if self.desk.flyout == series::banner::ID && episode.is_none() {
            self.desk.flyout = 0;
        }
        if episode.is_some() && self.desk.flyout == 0 && !ctx.wants_keyboard_input()
            && (ctx.input(|i| i.key_pressed(Key::E) || i.key_pressed(Key::ArrowUp))
                || pt.is_some_and(|p| p.x <= 14.)
                    && self.desk.pointer.is_none_or(|p| p.x > 14.))
        {
            self.desk.flyout = series::banner::ID;
            self.episode_picker = None;
        }
        if s.live()
            && self.desk.flyout == 0
            && pt.is_some_and(|p| p.x <= 4.)
            && pt != self.desk.pointer
        {
            self.desk.channel_bar = true;
        }
        self.desk.pointer = pt;
        let idle = self.desk.stay.map_or(0, |t| t.elapsed().as_secs());
        if idle >= 12 {
            self.desk.channel_bar = false;
        }
        let mut switch = if s.live()
            && !self.desk.channel_bar
            && self.desk.flyout == 0
            && !ctx.wants_keyboard_input()
        {
            self.desk
                .dial
                .input(ctx, &self.desk.playing_group, &self.catalog)
        } else {
            self.desk.dial = Default::default();
            None
        };
        if self.desk.flyout == 91
            && !self.epg.panel_open()
            && ctx.input(|i| i.modifiers.command && i.key_pressed(Key::F))
        {
            self.epg.open_search();
        }
        let seek_seconds = self.desk.home.seek_seconds();
        let seek_ms = u64::from(seek_seconds) * 1000;
        let guide_panel = self.desk.flyout == 91 && self.epg.panel_open();
        let escape = !guide_panel && ctx.input(|i| i.key_pressed(Key::Escape));
        if !guide_panel
            && ctx.input(|i| i.key_pressed(Key::O))
            && !ctx.wants_keyboard_input()
            && !self.desk.channel_bar
        {
            self.desk.flyout = if self.desk.flyout == 6 { 0 } else { 6 };
        }
        let options = self.desk.flyout != 0;
        if escape {
            self.desk.flyout = 0;
        }
        let in_list = self.desk.channel_bar;
        // Tab (or Up on demand) enters the controls. While there, arrows
        // move the ring and Enter activates the button, without seeking.
        if s.live() && !in_list && !options && !ctx.wants_keyboard_input() {
            if ctx.input(|i| i.key_pressed(Key::I)) {
                self.desk.show_channel = !self.desk.show_channel;
            } else if activity || idle>=3 {
                self.desk.show_channel = false;
            }
        }
        let mut transport_move = 0;
        let mut transport_activate = false;
        if !in_list && !options && !ctx.wants_keyboard_input() {
            if ctx.input(|i| i.pointer.any_pressed()) {
                self.desk.transport_focus = None;
            }
            ctx.input_mut(|i| {
                let plain = egui::Modifiers::NONE;
                if i.consume_key(plain,Key::Tab) || (!s.live() && i.consume_key(plain,Key::ArrowUp)) {
                    self.desk.transport_focus = Some(if s.paused {11} else {12});
                }
                if self.desk.transport_focus.is_some() {
                    if i.consume_key(plain, Key::ArrowDown) {
                        self.desk.transport_focus = None;
                    } else {
                        transport_move = i.consume_key(plain, Key::ArrowRight) as isize - i.consume_key(plain, Key::ArrowLeft) as isize;
                        transport_activate = i.consume_key(plain, Key::Enter);
                    }
                }
            });
        }

        let mut retry = false;
        let mut step = 0;
        if s.live() {
            if !ctx.wants_keyboard_input() && !in_list && !options {
                if ctx.input(|i| {
                    i.key_pressed(Key::J) || i.modifiers.shift && i.key_pressed(Key::ArrowLeft)
                }) {
                    s.tune(ctx, s.position.saturating_sub(seek_ms), self.lib.volume);
                } else if ctx.input(|i| i.key_pressed(Key::L) || i.key_pressed(Key::ArrowRight)) {
                    s.tune(ctx, s.position.saturating_add(seek_ms), self.lib.volume);
                } else if ctx.input(|i| i.key_pressed(Key::End)) {
                    s.tune(ctx, u64::MAX, self.lib.volume);
                }
            }
            if !options
                && ctx.input(|i| !i.modifiers.shift && i.key_pressed(Key::ArrowLeft))
                && !ctx.wants_keyboard_input()
            {
                self.desk.channel_bar = true;
            }
            step = ctx.input(|i| {
                i.key_pressed(Key::ArrowDown) as isize - i.key_pressed(Key::ArrowUp) as isize
            });
            if options || s.error && !self.desk.channel_bar {
                step = 0;
            }
            if self.desk.channel_bar {
                if escape {
                    self.desk.channel_bar = false;
                } else {
                    switch = player_ui::channels(
                        ctx,
                        &mut self.desk,
                        &self.catalog,
                        &self.lib,
                        step,
                        !in_list,
                    );
                    step = 0;
                }
            }
        }
        if !guide_panel
            && ctx.input(|i| i.key_pressed(Key::M))
            && !ctx.wants_keyboard_input()
            && !in_list
        {
            if let Some(volume) = self.desk.muted.take() {
                self.lib.volume = volume;
            } else {
                self.desk.muted = Some(self.lib.volume);
                self.lib.volume = 0;
            }
            s.player.sound(self.lib.volume, self.lib.delay_ms);
        }
        let mut close = (escape && !in_list && !options) || ended;
        let mut pause = !s.error
            && !ctx.wants_keyboard_input()
            && ctx.input(|i| {
                (i.key_pressed(Key::Space) || i.key_pressed(Key::Enter)) && !in_list && !options
            });
        let mut full = !guide_panel
            && !in_list
            && !ctx.wants_keyboard_input()
            && ctx.input(|i| i.key_pressed(Key::F));
        if !s.live() && !options && !ctx.wants_keyboard_input() && ctx.input(|i| i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::J)) {
            s.jump(s.position.saturating_sub(seek_ms))
        }
        if !s.live() && !options && !ctx.wants_keyboard_input() && ctx.input(|i| i.key_pressed(Key::ArrowRight) || i.key_pressed(Key::L)) {
            s.jump(s.position.saturating_add(seek_ms))
        }
        if !in_list && !options && ctx.input(|i| i.key_pressed(Key::R)) {
            s.sync()
        }
        let visible = options
            || self.desk.transport_focus.is_some()
            || self.desk.preview_play
            || idle < 3
            || s.error
            || s.paused
            || s.texture.is_none()
            || s.show_stats
            || s.dragging.is_some()
            || ctx.memory(|m| m.any_popup_open());
        let mut toggle_mini = !guide_panel
            && !in_list
            && !ctx.wants_keyboard_input()
            && ctx.input(|i| i.key_pressed(Key::P));
        let mut next_episode = None;
        let mut banner_play = None;
        let mut sleep_choice = None;
        if self.desk.flyout != 33 {
            ctx.data_mut(|d| d.remove::<(usize, usize)>(egui::Id::new("tracks-focus")));
        }
        if self.desk.flyout == series::banner::ID {
            if let (Some(n), Some(show)) = (episode, self.selected.and_then(|i| self.catalog.items.get(i))) {
                if idle >= 12 || !self.desk.person.permits(show) {
                    self.desk.flyout = 0;
                } else {
                    let picker = self.episode_picker.get_or_insert_with(|| {
                        series::Browser::for_playback(&self.episodes, n, &self.lib)
                    });
                    banner_play = picker.banner(
                        ctx, &mut self.desk, &mut self.lib, &self.episodes, show, (n, s.position, s.duration),
                    );
                }
            } else {
                self.desk.flyout = 0;
            }
        } else if self.desk.show_channel && s.live() && visible && !self.desk.channel_bar && !options {
            let programme=self.epg.current(self.guide.as_ref(),&s.item,now() as i64);
            player_ui::channel_banner(ctx,&mut self.desk,&s.item,programme);
        } else if visible && !self.desk.channel_bar && self.desk.flyout != 91 {
            let item_selected = self
                .selected
                .and_then(|i| self.catalog.items.get(i))
                .is_some_and(|it| it.id == s.item.id);
            let meta = player_ui::title_line(
                s,
                self.metadata.as_ref().filter(|_| item_selected),
                self.desk.zap_cursor,
            );
            let (quit, expand, small) = chrome::playback_overlay(
                ctx,
                &s.item.title,
                &meta,
                s.live().then_some(s.item.logo.as_str()),
                self.mini.is_some(),
                self.full,
                &mut self.desk,
            );
            close |= quit;
            full |= expand;
            toggle_mini |= small;
            if self.desk.flyout == 33 {
                player_ui::tracks(ctx, s, &mut self.desk);
            } else if self.desk.flyout == 17 && s.live() {
                player_ui::programmes(
                    ctx,
                    &mut self.desk,
                    &self.catalog,
                    self.guide.as_ref(),
                    &mut self.epg,
                    self.source.as_ref(),
                );
            } else if self.desk.flyout != 91 {
                let unit = chrome::unit(ctx.screen_rect().size());
                egui::Area::new(egui::Id::new("transport")).order(egui::Order::Foreground).movable(false).anchor(egui::Align2::CENTER_BOTTOM,egui::vec2(0.,-56.*unit)).show(ctx,|ui|{
            let en=self.desk.home.english;
            let delayed=s.window();
            let live=s.live();
            let mut keys=vec![];
            if live{
                keys.extend([9,91,0,38]);
                if delayed.is_some(){keys.push(31);}
            }else{
                if episode.is_some(){keys.extend([9,0,38]);}
                keys.push(31);
            }
            keys.push(if s.paused{11}else{12});
            if live {
                if delayed.is_some(){keys.push(27);}
                keys.push(37);
            } else {
                keys.push(32);
                if s.recovery.replay.is_some(){keys.push(27);}
                if episode.is_some(){keys.push(37);}
            }
            let fav=self.lib.favorites.contains(&s.item.id);
            keys.extend([0,if fav {5}else{35},33,92,if self.desk.muted.is_some(){93}else{14}]);
            let (width,button)=player_ui::transport_size(&keys,unit,ctx.screen_rect().width());
            ui.set_width(width);
            ui.spacing_mut().item_spacing=egui::vec2(0.,11.*unit);
            player_ui::timeline(ui,s,self.lib.volume,unit,en);
            if let Some((first,edge,joins))=delayed{
                if s.show_stats {ui.label(format!("Réserve {} · {} raccords",time(edge-first),joins));}
            }
            if let Some(id) = self.desk.transport_focus {
                self.desk.transport_focus = player_ui::next_action(&keys, id, transport_move);
            }
            let pressed = player_ui::transport(ui,&mut self.desk,&keys,button,live,seek_seconds);
            if let Some(action)=pressed.or(self.desk.transport_focus.filter(|_| transport_activate)){
                match action{
                    9 if episode.is_some()=>{self.episode_picker=None;self.desk.flyout=series::banner::ID;},
                    9=>self.desk.channel_bar=true,
                    38|37=>{
                        let delta=if action==38{-1}else{1};
                        if let Some(current)=episode{
                            next_episode=current.checked_add_signed(delta).filter(|i|*i<self.episodes.len());
                        }else{step=delta;}
                    }
                    31 if live=>s.tune(ctx,s.position.saturating_sub(seek_ms),self.lib.volume),
                    31=>s.jump(s.position.saturating_sub(seek_ms)),
                    32=>s.jump(s.position.saturating_add(seek_ms)),
                    27 if live=>s.tune(ctx,u64::MAX,self.lib.volume),
                    27=>switch=recovery::origin(&self.catalog,&s.item,&self.desk.person),
                    11|12=>pause=true,
                    5|35=>{self.lib.favorite(&s.item.id);self.desk.changed=true;},
                    14|93=>{
                        if let Some(volume)=self.desk.muted.take(){self.lib.volume=volume;}
                        else{self.desk.muted=Some(self.lib.volume);self.lib.volume=0;}
                        s.player.sound(self.lib.volume,self.lib.delay_ms);
                    }
                    other=>{
                        let id=if other==92{6}else{other};
                        self.desk.flyout=if self.desk.flyout==id{0}else{id};
                    }
                }
            }
            if self.desk.flyout!=0&&self.desk.flyout!=33&&self.desk.flyout!=series::banner::ID{
                let id=self.desk.flyout;
                egui::Window::new(match id{33=>"Langues",14=>"Son",_=>"Réglages"}).id(egui::Id::new("player_options")).anchor(egui::Align2::CENTER_CENTER,[0.,-30.]).collapsible(false).vscroll(true).max_height(ctx.screen_rect().height()*0.5).show(ctx,|ui|{
                    if id==14 || id==6{
                        ui.label(if en {"Volume"} else {"Volume sonore"});
                        ui.spacing_mut().slider_width=220.;
                        if ui.add(egui::Slider::new(&mut self.lib.volume,0..=100)).changed(){self.desk.muted=None;s.player.sound(self.lib.volume,self.lib.delay_ms);}
                    }
                    if id==6{
                    if ui.button(if self.mini.is_some(){"Rétablir la fenêtre (P)"}else{"Mini-lecteur (P)"}).clicked(){toggle_mini=true;self.desk.flyout=0;}
                    ui.label(desk::translated(self.desk.home.english,"Décalage audio"));
                    if ui.add(egui::Slider::new(&mut self.lib.delay_ms,-3000..=3000).step_by(50.).suffix(" ms")).changed(){
                        s.player.sound(self.lib.volume,self.lib.delay_ms);
                    }
                    if ui.button(desk::translated(self.desk.home.english,"Rétablir la synchro")).clicked(){
                        self.lib.delay_ms=0;s.player.sound(self.lib.volume,0);s.sync()
                    }
                    if !s.live(){
                        if ui.checkbox(&mut self.lib.enhance,desk::translated(self.desk.home.english,"Contraste renforcé en basse définition")).changed(){s.enhanced=self.lib.enhance}
                        if ui.checkbox(&mut self.desk.home.detail,desk::translated(self.desk.home.english,"Netteté douce en basse définition")).changed(){s.detail=self.desk.home.detail}
                        ui.horizontal(|ui|{
                            for rate in [0.75,1.,1.25,1.5,2.]{
                                if ui.selectable_label(s.speed==rate,format!("{rate}×")).clicked() && s.player.rate(rate){s.speed=rate;}
                            }
                        });
                    }
                    if ui.button(if en { "Playback settings and timer (S)" } else { "Réglages vidéo et minuterie (S)" }).clicked() {
                        self.desk.flyout = 0;
                        self.desk.settings = 0;
                        self.player_settings = true;
                    }
                    ui.label(desk::translated(self.desk.home.english,"Arrêt automatique"));
                    ui.horizontal(|ui|for min in [0,15,30,60,90]{
                        if ui.button(if min==0{"Non".into()}else{format!("{min} min")}).clicked(){
                            sleep_choice=Some(min);self.desk.flyout=0;
                        }
                    });
                                    if pill(ui,"Diagnostic",s.show_stats){s.show_stats = !s.show_stats;}
                    if !s.live()&&pill(ui,"Recaler",false){s.sync()}
                    }
                    if ui.button(desk::translated(self.desk.home.english,"Fermer")).clicked(){self.desk.flyout=0;}
                });
            }
            if s.show_stats {
                ui.label(format!("{}  ·  {} images  ·  {} perdues  ·  {} blocs audio  ·  {} recalages auto  ·  {} reconnexions",
                    s.player.engine(),s.stats.0,s.stats.2,s.stats.1,s.watch.resyncs,s.attempts));
            }
            if !s.message.is_empty(){ui.label(&s.message);}
            if let Some(t)=self.timer{ui.label(format!("{} {}",if en {"Stop in"}else{"Arrêt dans"},time(t.saturating_duration_since(Instant::now()).as_millis() as u64)));}
            if let Some(n)=self.remaining_episodes{ui.label(format!("{} {n}",if en {"Episodes left"}else{"Épisodes restants"}));}
            ui.add_space(4.);
        });
            }
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let p = ctx.layer_painter(egui::LayerId::background());
                let region = ctx.screen_rect();
                p.rect_filled(region, 0, Color::BLACK);
                if let Some(tex) = s.texture.as_ref() {
                    // The bundled cinema backdrop fills the demonstration window like the
                    // original. Never crop an actual programme to match the viewport.
                    let theatre = s.item.id.starts_with("demo-") && s.item.url.ends_with("mkv");
                    art::paint(&p, region, (tex.id(), tex.size_vec2()), theatre);
                    full |= ui
                        .interact(ui.max_rect(), egui::Id::new("screen"), egui::Sense::click())
                        .double_clicked();
                } else {
                    if let Some(scene) = self.desk.art.get(ctx, "films-1") {
                        art::paint(&p, region, scene, true);
                    }
                    ui.centered_and_justified(|ui| ui.spinner());
                }
                if visible || self.desk.channel_bar {
                    chrome::shade(
                        &p,
                        region,
                        false,
                        &[(0., 184), (0.21, 0), (0.70, 0), (1., 189)],
                    );
                }
            });
        if s.error && !close && !self.desk.channel_bar && self.desk.flyout == 0 && switch.is_none()
        {
            let options =
                s.recovery
                    .options(&self.catalog, &self.versions, &s.item, &self.desk.person);
            let live = s.live();
            #[cfg(target_os = "macos")]
            let external = external::variants(
                &s.item,
                &s.alternates,
                self.desk.person.child,
                self.desk.home.english,
            );
            #[cfg(not(target_os = "macos"))]
            let external = Vec::new();
            if let Some(choice) = recovery::failure(
                ctx,
                &mut s.recovery.focus,
                &options,
                &self.catalog,
                self.desk.home.english,
                (&s.message, live),
                &external,
            ) {
                #[cfg(target_os = "macos")]
                if let Some((address, _)) = choice
                    .checked_sub(options.len() + 1)
                    .and_then(|n| external.get(n))
                {
                    s.record(&mut self.lib);
                    match external::request(ctx, address, self.desk.home.english) {
                        Ok(receive) => s.recovery.external = Some(receive),
                        Err(reason) => s.message = reason.to_owned(),
                    }
                    return;
                }
                if choice == 0 {
                    retry = true;
                } else if let Some(&index) = options.get(choice - 1) {
                    let next = self.catalog.items[index].clone();
                    let mut recovery = std::mem::take(&mut s.recovery);
                    s.record(&mut self.lib);
                    let at = recovery.position(
                        &self.lib,
                        &s.item,
                        &next,
                        s.retry_position(),
                        s.duration,
                    );
                    self.session = None;
                    self.watch(ctx, next, at);
                    if let Some(session) = &mut self.session {
                        session.recovery = recovery;
                    }
                    return;
                }
            }
        }
        if step != 0 && !self.desk.playing_group.is_empty() {
            self.desk.zap_cursor = (self.desk.zap_cursor as isize + step)
                .rem_euclid(self.desk.playing_group.len() as isize)
                as usize;
            switch = Some(self.desk.playing_group[self.desk.zap_cursor])
        }
        if let Some((n, at)) = banner_play {
            if let Some(item) = self.choose_episode(n) {
                self.save_library();
                self.watch(ctx, item, at);
            }
            return;
        }
        if let Some(n) = next_episode {
            self.switch_episode(ctx, n);
            return;
        }
        if retry || switch.is_some() {
            let (item, at) = switch.map_or_else(
                || (s.item.clone(), s.retry_position()),
                |i| (self.catalog.items[i].clone(), 0),
            );
            let recovery = retry.then(|| std::mem::take(&mut s.recovery));
            let keep = self.desk.channel_bar;
            let channels = std::mem::take(&mut self.desk.channels);
            s.record(&mut self.lib);
            self.session = None;
            self.watch(ctx, item, at);
            if let (Some(session), Some(recovery)) = (&mut self.session, recovery) {
                session.recovery = recovery;
            }
            self.desk.channel_bar = keep;
            if keep {
                self.desk.channels = channels;
            }
            return;
        }
        if pause {
            s.pause()
        }
        if let Some(minutes) = sleep_choice {
            self.set_sleep_minutes(minutes);
        }
        if (toggle_mini || full) && !close {
            if let Some(previous) = self.mini.take() {
                self.full = previous.restore(ctx);
                if full && self.full {
                    full = false;
                }
            } else if toggle_mini {
                self.mini = Some(player_ui::Window::shrink(ctx, self.full));
                self.full = false;
                full = false;
            }
        }
        if full && !close {
            self.full = !self.full;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.full));
        }
        if close {
            let next = if ended && self.desk.person.autoplay {
                self.playing_episode
                    .map(|i| i + 1)
                    .filter(|i| *i < self.episodes.len())
            } else {
                None
            };
            if let Some(n) = next {
                self.switch_episode(ctx, n);
            } else {
                self.close_video(ctx);
            }
        } else if self.saved.is_none_or(|t| t.elapsed().as_secs() >= 30) {
            self.save_library();
        }
        if !close && self.desk.flyout == 91 && self.session.as_ref().is_some_and(|s| s.live()) {
            self.player_guide(ctx);
        } else {
            self.epg.player_cursor = None;
            self.epg.close_panel();
        }
    }
}
impl eframe::App for Dock {
    fn raw_input_hook(&mut self, _: &Context, raw: &mut egui::RawInput) {
        // A preview captures one requested navigation state. Keystrokes and
        // clicks arriving while the new window opens belong to the desktop.
        if self.desk.preview_path.is_some() {
            raw.events
                .retain(|e| matches!(e, egui::Event::Screenshot { .. }));
            raw.modifiers = egui::Modifiers::NONE;
            raw.dropped_files.clear();
        } else {
            self.remote.inject(raw)
        }
    }
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        if self.startup.is_some() && self.loading_profile(ctx, _frame.gl().map(AsRef::as_ref)) {
            return;
        }
        engine::prefer(self.desk.home.engine);
        self.poll(ctx);
        if self.confirm_provider(ctx) {
            return;
        }
        if self.pending_account(ctx) || (self.startup.is_some() && self.loading_catalog(ctx)) {
            return;
        }
        #[cfg(target_os = "macos")]
        if self.trailer.embedded(
            ctx,
            _frame,
            std::env::args().nth(1).as_deref() == Some("--verify-embed"),
            self.desk.home.english,
        ) {
            return;
        }
        if let Some(path) = &self.desk.preview_path {
            if (self.startup.is_some() || self.loading_form || !self.catalog.items.is_empty()) && !self.desk.preview_sent {
                // Loading time varies independently of mouse activity. Only
                // capture playback once the app has presented a decoded frame.
                let elapsed = self
                    .desk
                    .preview_started
                    .get_or_insert_with(Instant::now)
                    .elapsed();
                let ready = !self.desk.preview_play
                    || self.session.as_ref().is_some_and(|s| {
                        s.texture.is_some() && !s.error && (s.live() || s.duration > 0)
                    });
                if !ready && elapsed > Duration::from_secs(20) {
                    eprintln!("Capture annulée, le lecteur n’a pas présenté d’image exploitable.");
                    std::process::exit(1);
                }
                if self.desk.preview_waiting_wall && elapsed > Duration::from_secs(20) {
                    eprintln!("Capture annulée, le fond des réglages n’a pas été chargé.");
                    std::process::exit(1);
                }
                let settle = if self.desk.preview_play || self.studio.open || self.desk.preview_detail {
                    Duration::from_secs(2)
                } else {
                    Duration::from_millis(950)
                };
                if ready && !self.desk.preview_waiting_wall && elapsed >= settle {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
                    self.desk.preview_sent = true
                }
                ctx.request_repaint_after(Duration::from_millis(100));
            }
            for e in ctx.input(|i| i.events.clone()) {
                if let egui::Event::Screenshot { image, .. } = e {
                    let pixels: Vec<_> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
                    if image::save_buffer(
                        path,
                        &pixels,
                        image.width() as u32,
                        image.height() as u32,
                        image::ColorType::Rgba8,
                    )
                    .is_err()
                    {
                        eprintln!("Échec de l’écriture de la capture.");
                        std::process::exit(1);
                    }
                    if let Some(chart @ ("contrast" | "spectrum"))=std::env::args().nth(4).as_deref() {
                        match ink::check_chart(&image,chart=="spectrum") {
                            Ok((n,min))=>println!("{n} glyphes contrôlés, contraste minimal {min:.3}"),
                            Err(message)=>{eprintln!("{message}");std::process::exit(1);}
                        }
                    }
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            if let Some(screen) = &self.startup {
                screen.preview(ctx);
                return;
            }
        }
        if self.desk.preview_path.is_some() && self.loading_fixture(ctx) {
            return;
        }
        if self.desk.home.remote
            && self.desk.unlock.is_none()
            && self.remote.panel(
                ctx,
                self.session.is_some(),
                self.desk.home.english,
                self.desk.home.silver_remote,
            )
        {
            self.desk.home.remote = false;
            self.save_library();
        }
        if self.session.is_some() {
            if !ctx.wants_keyboard_input() && ctx.input(|i| i.key_pressed(Key::Home)) {
                self.close_video(ctx);
                self.go(0);
                return;
            }
            self.cinema(ctx);
            return;
        }
        if self.damaged {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.heading(desk::translated(self.desk.home.english, "Vibe Player"));
                ui.label(&self.notice);
            });
            return;
        }
        if !self.desk.person.child && self.desk.store.is_none() && self.import.is_none() {
            if let Some(path) =
                ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()))
            {
                self.desk.remember = false;
                self.begin(ctx, Source::Playlist(path.to_string_lossy().to_string()));
            }
        }
        self.preview.visible = None;
        if self.studio.open {
            self.update_preview(ctx);
            self.studio_page(ctx);
            return;
        }
        if let Some(item) = self.selected.and_then(|i| self.catalog.items.get(i)) {
            self.trailer.poll(
                ctx,
                &self.lib,
                &mut self.metadata,
                &mut self.episodes,
                self.desk.home.english,
                &item.description,
            );
        }
        if self.desk.preview_path.is_some() {
            if let Some(chart @ ("contrast" | "spectrum"))=std::env::args().nth(4).as_deref() {
                ink::chart(ctx,chart=="spectrum");
                return;
            }
        }
        self.update_offer(ctx);
        self.wallpaper(ctx);
        if !chrome::locale_picker_open(ctx) {
            self.shortcuts(ctx);
        }
        if self.loading_form && !self.desk.person.child {
            self.source_sheet(ctx);
            return;
        }
        let detail = self
            .selected
            .is_some_and(|i| self.catalog.items[i].kind != Kind::Live);
        let expanded = self.desk.space == 7 && self.epg.expanded;
        if !self.loading_form && !detail && !expanded {
            self.draw_dock(ctx)
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.inner_margin(egui::Margin {
                left: 23,
                right: 23,
                top: 23,
                bottom: 0,
            }))
            .show(ctx, |ui| {
                if detail {
                    if !self.episodes.is_empty() {
                        self.series_page(ui, self.selected.unwrap());
                        return;
                    }
                    if self.desk.manage.is_none() && self.resume.is_none() {
                        self.desk.sleeve.interact(ui, self.desk.person.still)
                    }
                    return;
                }
                if self.desk.space == 0 && !self.loading_form {
                    if !self.notice.is_empty() {
                        ui.colored_label(Color::LIGHT_RED, &self.notice);
                    }
                    self.home_page(ui);
                    return;
                }
                if !self.loading_form && self.desk.space == 6 {
                    self.settings(ui);
                    return;
                }
                if !self.loading_form && self.desk.space == 5 {
                    self.stars(ui);
                    return;
                }
                if expanded {
                    self.timeline(ui,chrome::unit(ctx.screen_rect().size()));
                    return;
                }
                if !self.loading_form && matches!(self.desk.space, 1..=3 | 7) {
                    self.catalog_screen(ui);
                    return;
                }
                ui.horizontal(|ui| {
                    if (self.desk.space != 0 || self.loading_form) && pill(ui, "‹ Retour", false)
                    {
                        self.back()
                    }
                    if ui
                        .link(
                            RichText::new("Vibe Player")
                                .size(23.)
                                .color(self.desk.accent())
                                .strong(),
                        )
                        .clicked()
                    {
                        self.go(0)
                    }
                    if !self.loading_form {
                        ui.heading(self.desk.t(desk::NAMES[self.desk.space]));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        self.profile_menu(ui);
                        if !self.desk.person.child && !self.loading_form {
                            if self.import.is_some() || self.desk.store.is_some() {
                                ui.spinner();
                            } else if self.source.is_some()
                                && ui
                                    .button(desk::translated(self.desk.home.english, "Actualiser"))
                                    .clicked()
                            {
                                self.refresh_active(ctx)
                            }
                        }
                    });
                });
                ui.separator();
                if !self.notice.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(Color::LIGHT_RED, &self.notice);
                        if ui
                            .button(desk::translated(self.desk.home.english, "Fermer"))
                            .clicked()
                        {
                            self.notice.clear()
                        }
                    });
                }
                if self.desk.space == 6 {
                    self.settings(ui)
                } else {
                    self.browse(ui)
                }
            });
        if let Some(i) = self.selected.filter(|_| self.episodes.is_empty()) {
            self.details(ctx, i)
        }
        self.quick_actions(ctx);
        if let Some(i) = self.desk.manage {
            self.manage(ctx, i)
        }
        if self.desk.map && matches!(self.desk.space,1..=3) {
            self.zone_map(ctx);
        } else if self.desk.map {
            egui::Area::new(egui::Id::new("map"))
                .anchor(egui::Align2::CENTER_CENTER, [0., 0.])
                .show(ctx, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.heading(desk::translated(self.desk.home.english, "Plan de l’écran"));
                        ui.label(desk::translated(
                            self.desk.home.english,
                            "↑  Recherche     ←  Colonne     →  Contenu     ↓  Dock",
                        ));
                        ui.label(desk::translated(
                            self.desk.home.english,
                            "Entrée pour fermer · Échap pour revenir",
                        ));
                    });
                });
        }
        self.update_preview(ctx);
        self.lock_modal(ctx);
        if self.desk.changed {
            self.save_library()
        }
        if let Some(item) = self.resume.clone() {
            let at = self.lib.resume(&item.id);
            egui::Modal::new(egui::Id::new("resume")).show(ctx, |ui| {
                ui.set_max_width(450.);
                ui.heading(self.desk.person.caption(&item));
                if pill(ui, &format!("Reprendre à {}", time(at)), true) {
                    self.watch(ctx, item.clone(), at)
                }
                if pill(ui, "Depuis le début", false) {
                    self.watch(ctx, item, 0)
                }
                if pill(ui, "Annuler", false) || ctx.input(|i| i.key_pressed(Key::Escape)) {
                    self.resume = None;
                    self.cancel_sleep();
                }
            });
        }
    }
    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        if let (Some(text),Some(gl))=(self.ink.take(),gl){text.destroy(gl);}
        if let (Some(surface), Some(gl)) = (self.liquid.take(), gl) {
            surface.destroy(gl);
        }
        if self.startup.is_none() {
            self.save_library();
        }
        #[cfg(windows)]
        self.release.restart();
    }
}
fn main() -> eframe::Result {
    #[cfg(windows)]
    if std::env::args().nth(1).as_deref()==Some("--verify-update") {
        std::process::exit(if release::windows::verify_package(){0}else{1});
    }
    if std::env::args().nth(1).as_deref() == Some("--verify-public-metadata") {
        if let Err(message) = trailer::verify_public_metadata() {
            eprintln!("{message}");
            std::process::exit(1);
        }
        return Ok(());
    }
    if std::env::args().nth(1).as_deref() == Some("--verify-tracks") {
        if let Err(message) = multitrack::fixture().and_then(|u| multitrack::verify(&u)) {
            eprintln!("{message}");
            std::process::exit(1);
        }
        return Ok(());
    }
    if let Some(flag @ ("--verify-engines" | "--verify-engines-silent" | "--verify-engines-cpu" | "--verify-engines-mixed")) =
        std::env::args().nth(1).as_deref()
    {
        let silent = flag == "--verify-engines-silent";
        let check = match std::env::args_os().nth(2) {
            Some(_) if silent => Err("Mode sans sortie audio réservé aux mires internes.".into()),
            Some(film) => engine::compare(film.as_ref(), flag == "--verify-engines-mixed"),
            None if matches!(flag, "--verify-engines-cpu" | "--verify-engines-mixed") => Err("Indiquez un fichier vidéo local.".into()),
            None => fixture().and_then(|movie| engine::verify(&movie, &multitrack::fixture()?, silent)),
        };
        if let Err(message) = check {
            eprintln!("{message}");
            std::process::exit(1);
        }
        return Ok(());
    }
    if std::env::args().nth(1).as_deref() == Some("--verify-timeshift") {
        if let Err(message) = live::verify() {
            eprintln!("{message}");
            std::process::exit(1);
        }
        return Ok(());
    }
    if std::env::args().nth(1).as_deref() == Some("--verify-playback") {
        let r = fixture().and_then(|u| {
            session::verify(&u)?;
            preview::verify(u)
        });
        if let Err(e) = r {
            eprintln!("{e}");
            std::process::exit(1)
        }
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    let check = if std::env::args().nth(1).as_deref() == Some("--verify-original-epg") {
        match original::verify() {
            Ok(data) if std::env::args_os().nth(2).is_some() => Some(data),
            Ok(_) => return Ok(()),
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(1);
            }
        }
    } else {
        None
    };
    let icon = std::sync::Arc::new(
        eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
            .expect("Icône intégrée"),
    );
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(icon.clone())
            .with_title("Vibe Player")
            .with_active(!matches!(
                std::env::args().nth(1).as_deref(),
                Some("--preview" | "--verify-embed" | "--verify-original-epg")
            ))
            .with_inner_size(if std::env::args().nth(1).as_deref()==Some("--preview") && std::env::args().nth(4).as_deref()==Some("permanent") {
                [1024.,576.]
            } else if cfg!(target_os = "macos") || std::env::args().nth(1).as_deref()==Some("--preview") {
                [1440., 900.]
            } else {
                [1280., 820.]
            })
            .with_min_inner_size([720., 510.]),
        ..Default::default()
    };
    eframe::run_native(
        "Vibe Player",
        opts,
        Box::new(move |cc| {
            #[cfg(windows)]
            taskbar_icon(cc);
            if let Some(boot) = startup::launch(&cc.egui_ctx, &icon) {
                return Ok(Box::new(boot));
            }
            let mut dock = Dock::new(&cc.egui_ctx);
            dock.liquid = cc.gl.as_deref().and_then(liquid::Glass::new);
            dock.ink = cc.gl.as_deref().and_then(|gl| ink::Ink::install(&cc.egui_ctx,gl));
            #[cfg(target_os = "macos")]
            if let Some((catalog, guide)) = check {
                let mut live = dock;
                live.desk.index(&catalog);
                live.catalog = catalog;
                live.guide = Some(guide);
                live.go(7);
                live.loading_form = false;
                return Ok(Box::new(live));
            }
            Ok(Box::new(dock))
        }),
    )
}

#[cfg(test)]
#[path = "../tests/unit/interface.rs"]
mod tests;
