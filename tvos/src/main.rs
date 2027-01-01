#![allow(unused_unsafe)]
#[macro_use]
mod apple;
#[path = "../../playback/vibe.rs"]
mod video_vibe;
mod vibe;
mod actions;
mod artwork;
mod assignment;
mod banner_ink;
mod catalog_flow;
mod catalogue;
mod cinema;
mod controls;
mod demo;
mod desk;
mod desktop;
mod detail;
mod enhancement;
mod episodes;
mod facet_picker;
mod fan;
#[cfg(target_abi = "sim")]
mod gallery_check;
#[cfg(target_abi = "sim")]
mod grid_check;
mod guide_grid;
#[cfg(target_abi = "sim")]
mod guide_probe;
mod inspector;
mod loading;
#[cfg(target_abi = "sim")]
mod media_probe;
mod panels;
mod player;
mod presentation;
mod remote;
mod settings;
mod sidebar;
#[cfg(target_abi = "sim")]
mod sidebar_check;
mod sleeve;
mod source;
mod studio;
mod surface;
mod transport_input;
mod vault;
mod zapping;
use apple::*;
use desk::{Desk, Panel};
use dock_core::{Catalog, Guide, Item, Kind, MovieInfo, Programme, Source};
use dock_tv::*;
use player::{duration, Player, Status};
use std::cell::{Cell, RefCell};
use std::sync::{
    mpsc::{channel, Receiver, TryRecvError},
    Arc,
};
use std::time::Instant;
use vault::Persist;

thread_local! {
    static APP:RefCell<Option<Tv>>=const{RefCell::new(None)};
    static FOCUS:Cell<Obj>=const{Cell::new(NIL)};
}
fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
const PAGE: usize = 10;
const TABS: [&str; 9] = [
    "Recherche",
    "Télévision",
    "Films",
    "Séries",
    "Favoris",
    "Récents",
    "À reprendre",
    "Déjà vus",
    "Épinglés",
];
const ENGINES: [&str; 3] = ["Automatique", "Apple AVPlayer", "VLC"];
const INK: u32 = 0xf1f6ff;
const MUTE: u32 = 0xadbeda;
const MINT: u32 = 0x68e4d3;
type LoadedCatalog = (
    catalog_cache::List,
    Index,
    std::collections::HashMap<String, String>,
);
enum Reply {
    Loaded(vault::Saved, String, Result<Box<LoadedCatalog>, String>),
    Guide(Result<Guide, String>),
    Channel(Vec<Programme>),
    Episodes(Result<Vec<Item>, String>),
    Found(Results, isize),
}
struct Tv {
    launched: Instant,
    _window: Obj,
    root: Obj,
    canvas: Obj,
    focus: Obj,
    fields: [Obj; 5],
    menu: Obj,
    status: Obj,
    cursor_view: Obj,
    zone_label: Obj,
    banner: Obj,
    subhead: Obj,
    wall: Obj,
    buttons: Vec<(isize, Obj)>,
    desk: Desk,
    layout: desktop::Layout,
    art: artwork::Artwork,
    focused_tag: isize,
    note: String,
    catalog: Arc<Catalog>,
    index: Arc<Index>,
    matches: Vec<usize>,
    source: Option<Source>,
    legacy: Option<String>,
    source_id: String,
    source_name: String,
    save_source: bool,
    sources: vault::Directory,
    storage: catalog_flow::Storage,
    guide_override: Option<String>,
    pending: Option<Receiver<Reply>>,
    fetch_info: Option<Receiver<Option<MovieInfo>>>,
    metadata: Option<MovieInfo>,
    sleeve: sleeve::Sleeve,
    selection: usize,
    episodes: Vec<Item>,
    episode: Option<usize>,
    guide: epg::Schedules,
    program: usize,
    grid: guide_grid::Grid,
    replay: Option<Item>,
    player: Option<Player>,
    vibe: Option<vibe::Screen>,
    preview: Option<player::Preview>,
    preview_target: Option<(Instant, usize, Obj)>,
    cinema: cinema::Cinema,
    library: Library,
    smoke: bool,
    smoke_vlc: bool,
    recorded: bool,
}
fn task(f: impl FnOnce() -> Reply + Send + 'static) -> Receiver<Reply> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx
}
impl Tv {
    fn new(window: Obj, root: Obj) -> Self {
        let menu = remote::install(root,window);
        let smoke = arg("--test-video");
        Self {
            launched: Instant::now(),
            _window: window,
            root,
            menu,
            canvas: NIL,
            focus: NIL,
            fields: [NIL; 5],
            status: NIL,
            cursor_view: NIL,
            zone_label: NIL,
            banner: NIL,
            subhead: NIL,
            wall: NIL,
            buttons: vec![],
            desk: Desk::default(),
            layout: Default::default(),
            art: Default::default(),
            focused_tag: 0,
            note: String::new(),
            catalog: Default::default(),
            index: Default::default(),
            matches: vec![],
            source: None,
            legacy: None,
            source_id: String::new(),
            source_name: String::new(),
            save_source: true,
            storage: Default::default(),
            sources: if testing() {
                Default::default()
            } else {
                vault::Directory::load()
            },
            guide_override: None,
            pending: None,
            fetch_info: None,
            metadata: None,
            sleeve: Default::default(),
            selection: 0,
            episodes: vec![],
            episode: None,
            guide: Default::default(),
            program: 0,
            grid: Default::default(),
            replay: None,
            player: None,
            vibe: None,
            preview: None,
            preview_target: None,
            cinema: Default::default(),
            library: if testing() {
                Library::default()
            } else {
                vault::defaults("library.v1").unwrap_or_default()
            },
            smoke,
            smoke_vlc: arg("--vlc"),
            recorded: false,
        }
    }
    fn demo(&mut self) {
        let names = demo::MOVIES;
        let items = demo::items();
        self.pending = None;
        self.legacy = None;
        self.source = None;
        self.source_name = "Catalogue local de démonstration".into();
        self.source_id = "demo".into();
        self.guide_override = None;
        let c = Catalog {
            items,
            guide_url: None,
        };
        let index = Index::from_catalog(&c, &self.source_id);
        self.install(c, index);
        let mut guide = Guide::default();
        let base = now() - 300;
        guide.schedules.insert(
            "studio".into(),
            names
                .iter()
                .enumerate()
                .map(|(i, title)| {
                    let start = base + (i as i64 - 3) * 1800;
                    Programme {
                        start,
                        end: start + 1800,
                        title: title.to_string(),
                        category: "Cinéma".into(),
                        description: if i < 4 {
                            demo::SUMMARY.into()
                        } else {
                            String::new()
                        },
                    }
                })
                .collect(),
        );
        self.guide.install_xml(guide, now());
    }

    fn install(&mut self, c: Catalog, index: Index) {
        self.storage.reset();
        self.desk = Desk::default();
        self.desk.cursor = Point { x: 960., y: 540. };
        self.desk.theme_space = 6;
        self.desk.counts = index.kind_count;
        self.matches = if self.library.child || !self.library.hidden.is_empty() {
            c.items
                .iter()
                .enumerate()
                .filter(|(_, i)| self.library.permits(&self.source_id, i))
                .map(|(i, _)| i)
                .collect()
        } else {
            (0..c.items.len()).collect()
        };
        self.catalog = Arc::new(c);
        self.index = Arc::new(index);
        self.guide = Default::default();
        self.grid = Default::default();
        self.cinema.guide_task = None;
        self.replay = None;
        self.episodes.clear();
        self.episode = None;
        self.fetch_info = None;
        self.metadata = None;
        self.sleeve = Default::default();
        self.art.clear();
        self.cinema.logos.clear();
        if dock_core::media::video_library(&self.catalog) {
            self.switch(12);
        } else {
            self.home();
        }
    }
    fn result(&mut self, r: Reply) {
        self.note.clear();
        match r {
            Reply::Loaded(entry, id, Ok(loaded)) => {
                let (list, index, ids) = *loaded;
                self.legacy = entry.legacy.clone();
                if let Some(old) = self.legacy.as_deref() {
                    if self.library.migrate(old, &id, &ids) {
                        self.persist()
                    }
                }
                let remember = self.save_source
                    && self
                        .sources
                        .upsert(entry.clone(), self.desk.source_edit.take());
                if self.save_source && !remember {
                    self.note="Liste ouverte sans sauvegarde. Vérifiez le trousseau ou le nombre de sources.".into();
                } else if list.origin == catalog_cache::Origin::Offline {
                    self.note =
                        "Serveur indisponible. Dernière liste conservée sur cette Apple TV.".into();
                }
                self.source_id = id;
                self.source = Some(entry.source);
                self.source_name = entry.name;
                self.guide_override = entry.guide;
                self.install(list.catalog, index);
                self.storage.update(list.origin, list.saved);
                if remember && list.origin == catalog_cache::Origin::Provider {
                    if let Some(cache) = self.sources.active().and_then(vault::Saved::cache) {
                        self.storage
                            .queue(self.source_id.clone(), cache, self.catalog.clone());
                    }
                }
            }
            Reply::Found(result, tag) => {
                // The old focused tag is relative to the *previous* list.
                // Restore from the saved item even on synchronous tab changes.
                self.focused_tag = 0;
                self.desk.result_counts = result.counts;
                self.desk.sidebar_counts = result.sidebar;
                self.matches = result.matches;
                self.desk.groups = result.groups;
                self.refresh_groups();
                if let Some(selected) = &self.desk.group {
                    self.desk.sidebar_start = self
                        .desk
                        .groups
                        .iter()
                        .position(|g| &g.0 == selected)
                        .unwrap_or_default();
                } else if let Some(list) = self.desk.list {
                    self.desk.sidebar_start = list;
                }
                self.desk.facets = result.facets;
                let focus = if self.matches.is_empty() {
                    self.desk.first = 0;
                    self.desk.browse_item = None;
                    self.desk.remembered_tag = 100;
                    29
                } else if (100..desk::BROWSE_TILE_END).contains(&tag) {
                    if self
                        .desk
                        .browse_item
                        .is_none_or(|id| !self.matches.contains(&id))
                    {
                        let slot = (tag - 100) as usize;
                        let idx = (self.desk.first + slot).min(self.matches.len() - 1);
                        self.desk.browse_item = Some(self.matches[idx]);
                    }
                    self.sync_browse_window(true)
                } else {
                    self.sync_browse_window(false);
                    tag
                };
                self.draw(focus);
            }
            Reply::Guide(Ok(g)) => {
                self.guide.install_xml(g, now());
                self.open_guide()
            }
            Reply::Channel(rows) => {
                self.guide.install_channel(self.selection, rows, now());
                self.open_guide()
            }
            Reply::Episodes(Ok(rows)) if !rows.is_empty() => {
                if let Some(old) = self.legacy.as_deref() {
                    let ids = migrated_ids(old, &self.source_id, &rows, &self.library.references());
                    if self.library.migrate(old, &self.source_id, &ids) {
                        self.persist()
                    }
                }
                self.episodes = rows;
                let id = self.catalog_key();
                let focus = self
                    .desk
                    .shortcut
                    .take()
                    .or_else(|| self.library.last_episode.get(&id).cloned());
                let n = focus
                    .and_then(|id| {
                        self.episodes
                            .iter()
                            .position(|v| item_key(&self.source_id, v) == id)
                    })
                    .unwrap_or(0);
                self.desk.seasons = seasons(&self.episodes);
                self.select_clip(n);
                self.go(Panel::Episodes, 50);
            }
            other => {
                self.note = match other {
                    Reply::Guide(Err(error)) => {
                        if epg::asks_to_wait(&error) {
                            self.guide.refused(now())
                        }
                        self.note = "Guide indisponible. Le direct reste accessible.".into();
                        return self.open_guide();
                    }
                    Reply::Episodes(_) => "Aucun épisode accessible.",
                    _ => "Liste inaccessible. Vérifiez le serveur et vos identifiants.",
                }
                .into();
                self.draw(self.desk.last_tag);
            }
        }
    }
    fn item(&self) -> &Item {
        self.desk
            .trailer
            .as_ref()
            .or(self.replay.as_ref())
            .or_else(|| self.episode.and_then(|i| self.episodes.get(i)))
            .unwrap_or_else(|| &self.catalog.items[self.selection])
    }
    fn catalog_key(&self) -> String {
        self.index.keys[self.selection].clone()
    }
    fn schedule_for(&self, id: usize) -> &[Programme] {
        self.catalog
            .items
            .get(id)
            .map(|item| self.guide.rows(id, item))
            .unwrap_or_default()
    }
    fn schedule(&self) -> &[Programme] {
        self.schedule_for(self.selection)
    }
    fn fresh_guide(&self) -> bool {
        self.catalog
            .items
            .get(self.selection)
            .is_some_and(|item| self.guide.fresh(self.selection, item, now()))
    }
    // A development launch can exercise an already accessible live channel
    // without exporting its URL or adding it to the viewer's recent history.
    fn probe_live(&mut self) {
        let Some(query) =
            std::env::args().find_map(|s| s.strip_prefix("--probe-live=").map(String::from))
        else {
            return;
        };
        self.recorded = true;
        let terms = dock_core::discovery::fold(&query);
        let tokens: Vec<_> = terms.split('+').filter(|s| !s.is_empty()).collect();
        let wanted = std::env::args()
            .find_map(|s| s.strip_prefix("--variant=")?.parse::<usize>().ok())
            .unwrap_or_default();
        let mut matches = self.catalog.items.iter().enumerate().filter(|(_, item)| {
            if item.kind != Kind::Live
                || tokens.is_empty()
                || !self.library.permits(&self.source_id, item)
            {
                return false;
            }
            let name = dock_core::discovery::fold(&item.title);
            tokens.iter().all(|word| {
                name.split(|c: char| !c.is_alphanumeric())
                    .any(|s| s == *word)
            })
        });
        let Some((id, _)) = matches.nth(wanted) else {
            eprintln!("DP PROBE found=0");
            return;
        };
        eprintln!("DP PROBE found=1 more={}", matches.count());
        self.open_title(id, true);
    }
    fn tick(&mut self) {
        player::drain_retired();
        if self.vibe.is_some(){return}
        #[cfg(target_abi="sim")]
        if arg("--test-vibe") && !self.recorded {
            self.recorded=true;
            self.selection=0;
            self.library.engine=0;
            self.library.data.enhance=false;
            self.start_video(true);
            assert!(self.vibe.is_some(),"Démarrage Vibe Lib attendu");
            return
        }
        #[cfg(target_abi = "sim")]
        if arg("--test-grille") || arg("--test-dock-order") {
            return self.grid_check_tick();
        }
        #[cfg(target_abi = "sim")]
        if arg("--test-gallery") {
            return self.gallery_check();
        }
        self.cache_tick();
        if !self.recorded
            && self.source.is_some()
            && self.desk.screen == Panel::Home
            && self.pending.is_none()
            && self.player.is_none()
            && arg("--trace-live")
        {
            self.probe_live();
        }
        #[cfg(target_abi = "sim")]
        if arg("--test-epg")
            && arg("--play-replay")
            && self.desk.screen == Panel::Detail
            && self.replay.is_some()
            && self.player.is_none()
            && !self.recorded
        {
            self.select(50);
            return;
        }
        if arg("--test-focus") {
            self.test_focus();
        }
        // The trailer stops when UIKit deactivates the app. A user can only
        // open a title after activation, so the test must wait for it too.
        #[cfg(target_abi = "sim")]
        if self.desk.screen == Panel::Home && !self.recorded && arg("--test-trailer") {
            let state =
                send!(o!(class("UIApplication"),"sharedApplication"),"applicationState";isize);
            if state == 0 {
                eprintln!("PASS ouverture de la fiche après activation de la scène tvOS");
                self.recorded = true;
                self.sleeve_check();
            } else {
                eprintln!("ATTENTE activation de la scène tvOS état {state}");
            }
            return;
        }
        #[cfg(target_abi = "sim")]
        if self.desk.screen == Panel::Home && !self.recorded && arg("--test-episode-player") {
            self.recorded = true;
            self.switch(13);
            self.select(100);
            self.select(50);
            self.select_clip(7);
            self.start_video(true);
            return;
        }
        if self.desk.screen == Panel::Home
            && !self.recorded
            && (arg("--test-window")
                || arg("--test-transport")
                || arg("--test-live")
                || arg("--test-zap")
                || arg("--test-zapping-list"))
        {
            self.recorded = true;
            if arg("--test-window") {
                self.library.engine = 1;
            }
            if arg("--test-transport") {
                self.library.engine = 2;
            }
            self.switch(11);
            self.select(100);
            return;
        }
        if arg("--test-preview") && !self.recorded {
            if self.desk.screen == Panel::Home {
                self.library.engine = if arg("--vlc") { 2 } else { 1 };
                self.library.settings.preview = 1;
                self.switch(11);
                return;
            }
            if let Some(preview) = self.preview.as_ref().filter(|v| v.ready()) {
                self.recorded = true;
                let old = preview.decoder;
                self.focus_tag(11);
                self.focus_tag(100);
                assert!(self.preview.as_ref().is_some_and(|p| p.decoder == old));
                eprintln!("PASS maintien de l’aperçu en quittant et retrouvant une chaîne");
                self.select(100);
                assert!(self.player.as_ref().is_some_and(|p| p.same_decoder(old)));
                eprintln!("PASS transfert du même décodeur de l’aperçu au direct");
                return;
            }
        }
        if self.cinema.waiting {
            self.open_route();
            return;
        }
        if self.smoke && self.player.is_none() && self.desk.screen == Panel::Home && !self.recorded
        {
            self.selection = 0;
            self.begin_test_video();
        }
        if self.pending.is_some() && loading::is_list(&self.note) && self.storage.take_counts() {
            self.draw(40);
        }
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(r) => {
                    self.pending = None;
                    self.result(r);
                }
                Err(TryRecvError::Disconnected) => {
                    self.pending = None;
                    self.note = "Chargement interrompu.".into();
                    self.draw(self.desk.last_tag)
                }
                _ => {}
            }
        }
        if let Some(rx) = &self.fetch_info {
            match rx.try_recv() {
                Ok(info) => {
                    self.fetch_info = None;
                    self.metadata = info;
                    if self.player.is_none()
                        && matches!(self.desk.screen, Panel::Detail | Panel::Case)
                    {
                        self.draw(self.focused_tag)
                    }
                }
                Err(TryRecvError::Disconnected) => self.fetch_info = None,
                _ => {}
            }
        }
        if self.player.is_some() {
            self.playback_tick();
            return;
        }
        self.guide_tick();
        self.art.tick();
        self.tick_desktop();
        self.sleeve_tick();
        if let Some((at, id, button)) = self.preview_target {
            if at.elapsed().as_secs() >= self.library.settings.preview_seconds() {
                self.preview_target = None;
                self.preview = player::Preview::start(
                    &self.catalog.items[id],
                    button,
                    &self.library.settings,
                    self.library.engine,
                );
                if self.preview.as_mut().is_some_and(player::Preview::prepare) {
                    self.schedule_resume();
                }
            }
        }
    }
    fn memory_text(&self) -> &'static str {
        if self.save_source {
            "Mémoriser dans le trousseau ✓"
        } else {
            "Ne pas enregistrer"
        }
    }
    fn persist(&mut self) {
        if !testing() && !probing() && !self.library.save() {
            self.notice("Préférences trop volumineuses. Sauvegarde suspendue.");
        }
    }
    fn notice(&mut self, text: &str) {
        self.note = text.into();
        v!(self.status,"setText:",Obj=>ui(text));
    }
    fn setup(&mut self) {
        language_choice(None);
        self.desk.screen = Panel::Connect;
        if testing() {
            #[cfg(target_abi = "sim")]
            if arg("--test-en-overlay") {
                language_choice(Some(1));
                assert!(language::english());
                assert_eq!(language::caption("Arrêt dans 00:31"), "Stopping in 00:31");
            }
            if arg("--test-nodock") {
                self.library.settings.edge = 4;
            }
            self.demo();
            #[cfg(target_abi = "sim")]
            if arg("--test-library-sources") || arg("--test-library-folder") {
                self.select(290);
                if arg("--test-library-folder") {
                    self.select(3200);
                    self.select(3204);
                    self.select(3207);
                }
                return;
            }
            #[cfg(target_abi = "sim")]
            if arg("--test-assignment") {
                return self.check_assignment();
            }
            #[cfg(target_abi = "sim")]
            if arg("--test-panoramas") {
                return artwork::check_scenes(self);
            }
            #[cfg(target_abi = "sim")]
            if arg("--test-artwork-lifetime") {
                return artwork::check_delivery(self);
            }
            #[cfg(target_abi = "sim")]
            if arg("--test-shelf") {
                let tag = if arg("--movies") {
                    12
                } else if arg("--series") {
                    13
                } else if arg("--pins") {
                    for i in [13, 0, 1, 14, 15] {
                        self.library.toggle_pin(self.index.keys[i].clone());
                    }
                    self.library.data.favorite(&self.index.keys[13]);
                    self.home();
                    for shortcut in 500..505 {
                        assert!(!self.control(shortcut).is_null());
                    }
                    11
                } else {
                    10
                };
                self.focus_tag(tag);
                assert_eq!(self.focused_tag, tag);
                eprintln!("PASS accueil, rubrique {tag}");
                return;
            }
            #[cfg(target_abi = "sim")]
            if arg("--test-organize")
                || arg("--test-column-scroll")
                || arg("--test-list-order")
                || arg("--test-languages")
                || arg("--test-countries")
            {
                return self.check_sidebar();
            }
            #[cfg(target_abi = "sim")]
            if arg("--test-ink") {
                return self.probe_ink();
            }
            #[cfg(target_abi = "sim")]
            if arg("--test-epg") {
                return self.exercise_guide();
            }
            #[cfg(target_abi = "sim")]
            if arg("--test-dock-material") {
                return self.probe_dock_material();
            }
            #[cfg(target_abi = "sim")]
            if arg("--test-classic") || arg("--test-glass") {
                let mut legacy = serde_json::to_value(&self.library).unwrap();
                legacy["settings"]["liquid_glass"] = true.into();
                self.library = Library::from_json(&legacy.to_string()).unwrap();
                self.home();
                assert!(self.layout.plate.is_some_and(|r| r.h == 218.));
                assert_eq!(self.dock_tags(), [9, 12, 13, 11, 10, 14, 16]);
                assert!(!serde_json::to_string(&self.library)
                    .unwrap()
                    .contains("liquid_glass"));
                eprintln!("PASS ancienne préférence supprimée, bibliothèque, six destinations et hauteur 218");
                if arg("--dock-settings") {
                    self.switch(16);
                    self.desk.section = 3;
                    self.draw(803);
                    assert!(self.control(244).is_null());
                    assert!(!self.control(241).is_null());
                    eprintln!("PASS réglages du dock sans ancien sélecteur");
                }
            }
            if arg("--test-english") {
                self.switch(16);
                self.desk.section = 1;
                self.draw(801);
                self.select(831);
                assert!(language::english());
                assert_eq!(language::text("Réglages"), "Settings");
                eprintln!("PASS langue anglaise par commande de la rubrique Apparence");
                if arg("--back-fr") {
                    self.select(832);
                    assert!(!language::english());
                    eprintln!("PASS retour au français");
                }
            }
            #[cfg(target_abi = "sim")]
            if arg("--test-studio-art") || arg("--test-studio-dock") {
                self.switch(16);
                self.desk.section = 1;
                self.draw(841);
                self.select(841);
                self.select(2011);
                self.select(2060);
                self.select(2061);
                self.select(2062);
                self.select(2200);
                self.select(2202);
                self.select(2170);
                self.select(2176);
                self.select(2178);
                self.select(2002);
                assert!(self.desk.studio.full);
                self.back();
                assert!(!self.desk.studio.full);
                let plan = self.library.settings.plan(1).unwrap();
                assert_eq!(plan.pictures, ["tv-2", "tv-3", "tv-1"]);
                assert_eq!(plan.interval, 15);
                assert!(plan.shuffle && plan.cut);
                assert!(self.library.settings.plan(2).is_none());
                eprintln!(
                    "PASS Studio diaporama ordonné, aléatoire, 15 s, coupe, plein écran et retour"
                );
                if arg("--test-studio-dock") {
                    self.select(2001);
                    self.select(2151);
                    self.select(2151);
                    self.select(2118);
                    assert_eq!(self.theme().0, "Ambre");
                    self.select(2020);
                    assert_eq!(self.theme().0, THEMES[0].0);
                    self.select(2117);
                    assert_eq!(self.theme().0, "Art déco");
                    eprintln!("PASS Studio choix de thème par écran et retour au thème global");
                }
            }
            #[cfg(target_abi = "sim")]
            if arg("--test-cards") {
                // Compact cards may fit all twelve sample films without scrolling.
                if arg("--long-library") {
                    self.install_rich_offline_fixture();
                }
                self.switch(16);
                self.desk.section = 1;
                self.draw(801);
                let (tag, look) = if arg("--large") {
                    (865, CatalogLook::Large)
                } else if arg("--wide") {
                    (866, CatalogLook::Wide)
                } else if arg("--list") {
                    (867, CatalogLook::List)
                } else {
                    (864, CatalogLook::Sleeves)
                };
                for choice in [tag, 869] {
                    self.focus_tag(choice);
                    assert_eq!(self.focused_tag, choice);
                    self.select(choice);
                }
                assert_eq!(self.library.settings.look, look);
                assert!(self.library.settings.sleeve_names);
                self.switch(12);
                assert!(self.control(41).is_null() && self.control(42).is_null());
                if self.matches.len() > self.grid_slots() {
                    let g = self.grid();
                    let last_slot = self.grid_slots() - 1;
                    let (next_first, next_slot) = self
                        .browse_window()
                        .step(last_slot, 2)
                        .expect("rang suivant");
                    assert_eq!(next_first, g.columns);
                    self.refresh_browse_tiles(next_first, next_slot);
                    assert_eq!(self.desk.first, g.columns);
                    assert!(self.control(41).is_null() && self.control(42).is_null());
                    let (prev_first, _) = self.browse_window().step(0, 1).expect("rang précédent");
                    self.refresh_browse_tiles(prev_first, 0);
                    assert_eq!(self.desk.first, 0);
                    eprintln!("PASS défilement continu du catalogue {look:?}");
                }
                self.focus_tag(101);
                let cell = send!(self.control(101),"frame";Rect);
                assert!(cell.w > 0. && cell.h > 0.);
                match look {
                    CatalogLook::List => assert!(cell.w > cell.h * 3.),
                    CatalogLook::Wide => assert!((cell.w / cell.h - 16. / 9.).abs() < 0.02),
                    CatalogLook::Large | CatalogLook::Sleeves => assert!(cell.h > cell.w * 1.50),
                }
                self.select(101);
                assert_eq!(self.desk.screen, Panel::Detail);
                self.back();
                assert_eq!(self.desk.screen, Panel::Browse);
                self.focus_tag(101);
                assert_eq!(self.focused_tag, 101);
                eprintln!("PASS catalogue {look:?}, réglages, fiche et retour");
            }
            if arg("--test-appearance") {
                self.switch(16);
                self.desk.section = 1;
                self.draw(801);
                #[cfg(target_abi = "sim")]
                if arg("--test-appearance-scroll") {
                    self.focus_tag(840);
                    self.select(840);
                    assert!(self.desk.studio.themes);
                    self.back();
                    assert_eq!(self.focused_tag, 840);
                    self.focus_tag(841);
                    self.select(841);
                    assert!(!self.desk.studio.themes);
                    self.back();
                    assert_eq!(self.focused_tag, 841);
                    for tag in [852, 856, 857, 860, 863] {
                        self.focus_tag(tag);
                        assert_eq!(self.focused_tag, tag);
                        self.select(tag);
                    }
                    assert!(self.control(853).is_null());
                    let s = &self.library.settings;
                    assert_eq!(
                        (s.skin_scope, s.shade, s.artwork, s.layout, s.spacing),
                        (2, 3, false, 1, 2)
                    );
                    let button = self.control(863);
                    let scroll = o!(button, "superview");
                    let bounds = send!(scroll,"bounds";Rect);
                    let r = send!(button,"frame";Rect);
                    assert!(bounds.y > 0. && r.y >= bounds.y && r.y + r.h <= bounds.y + bounds.h);
                    self.select(842);
                    let s = &self.library.settings;
                    assert_eq!(
                        (s.skin_scope, s.shade, s.artwork, s.layout, s.spacing),
                        (0, 0, true, 0, 0)
                    );
                    self.select(856);
                    self.focus_tag(858);
                    eprintln!("PASS Apparence défilante, thèmes, fonds, assombrissement, jaquettes, disposition et réinitialisation");
                    if arg("--shade-strong") {
                        self.switch(12);
                        assert_eq!(self.layout.ink.shade.strength(), 1.);
                        eprintln!("PASS assombrissement fort appliqué au catalogue");
                    }
                    if arg("--posters-off") {
                        self.select(857);
                        self.switch(12);
                        assert!(self.art.hide_posters);
                        self.select(101);
                        assert!(self.art.hide_posters && !self.control(950).is_null());
                        eprintln!("PASS jaquettes masquées et boîtier accessible");
                    }
                }
            }
            if arg("--test-settings") {
                self.switch(16)
            }
            if arg("--test-cache") {
                self.test_cache();
            }
            #[cfg(target_abi = "sim")]
            if arg("--test-backups") {
                vault::check_backups(self);
            }
            #[cfg(target_abi = "sim")]
            if arg("--test-cache-session") {
                self.test_cache_session();
            }
            if arg("--test-guide") {
                self.setup_guide()
            }
            if arg("--test-films") {
                self.switch(12);
                self.draw(100);
            }
            if arg("--test-channels") {
                // TVCatalogUISmoke disables automatic preview in still captures.
                if arg("--no-preview") {
                    self.library.settings.preview = 2;
                }
                self.switch(11)
            }
            if arg("--test-search") {
                self.switch(10);
                self.desk.search = "dunes".into();
                self.open_results(true, 100)
            }
            if arg("--test-lists") {
                self.switch(14)
            }
            if arg("--test-connect") {
                self.desk.screen = Panel::Connect;
                self.draw(291);
                #[cfg(target_abi = "sim")]
                if arg("--test-eye") {
                    assert!(send!(self.fields[2],"isSecureTextEntry";bool));
                    self.select(316);
                    assert!(!send!(self.fields[2],"isSecureTextEntry";bool));
                    assert_eq!(self.focused_tag, 293);
                    self.select(316);
                    assert!(send!(self.fields[2],"isSecureTextEntry";bool));
                    self.select(316);
                    self.focus_tag(291);
                    assert!(send!(self.fields[2],"isSecureTextEntry";bool));
                    self.select(312);
                    assert!(self.control(316).is_null());
                    self.select(311);
                    assert!(send!(self.fields[2],"isSecureTextEntry";bool));
                    eprintln!(
                        "PASS bascule du mot de passe sur formulaire vide et masquage hors champ"
                    );
                }
            }
            if arg("--test-studio") {
                self.switch(16);
                self.select(202)
            }
            if arg("--test-series") {
                self.switch(13);
                self.select(100);
                self.select(50);
                self.select_clip(190);
                self.draw(50)
            }
            #[cfg(target_abi = "sim")]
            if arg("--test-versions") {
                self.sleeve_check();
            }
            if arg("--test-title") {
                self.switch(12);
                self.select(100);
                assert_eq!(self.item().title, demo::MOVIES[0]);
                #[cfg(target_abi = "sim")]
                {
                    let bounds = send!(self.control(950),"bounds";Rect);
                    let width = bounds.w;
                    assert!((bounds.h - 817.).abs() < 0.5);
                    let want = if arg("--vhs") { 1.86 } else { 2.14 } * bounds.h / 3.;
                    assert!((width - want).abs() < 0.5);
                    eprintln!("PASS boîtier de fiche largeur {width:.2}");
                }
            }

            #[cfg(target_abi = "sim")]
            if arg("--test-cast-pages") {
                self.switch(12);
                self.select(101);
                assert_eq!(self.sleeve.cast_page, 0);
                assert!(self.control(970).is_null() && !self.control(971).is_null());
                self.select(971);
                assert_eq!((self.sleeve.cast_page, self.focused_tag), (1, 971));
                self.select(971);
                assert_eq!((self.sleeve.cast_page, self.focused_tag), (2, 970));
                assert!(self.control(971).is_null());
                self.select(970);
                self.select(970);
                assert_eq!((self.sleeve.cast_page, self.focused_tag), (0, 971));
                self.select(971);
                eprintln!("PASS distribution 21 noms, trois pages, focus aux deux extrémités");
            }

            if arg("--test-case") {
                self.switch(12);
                self.select(101);
                if arg("--vhs") {
                    self.metadata = Some(MovieInfo {
                        release_date: "1995".into(),
                        ..Default::default()
                    });
                }
                self.select(950);
                assert_eq!(self.desk.screen, Panel::Case);
                if arg("--collector") {
                    self.select(958);
                }
                if arg("--verso") {
                    self.select(951);
                    assert!(self.desk.inspector.back);
                }
                if arg("--case-path") {
                    self.select(951);
                    self.select(955);
                    assert!(self.library.data.favorites.contains(&self.catalog_key()));
                    let prev = self.selection;
                    self.select(957);
                    assert_ne!(self.selection, prev);
                    self.select(956);
                    assert_eq!(self.selection, prev);
                    self.back();
                    assert_eq!(self.desk.screen, Panel::Detail);
                    self.back();
                    assert_eq!(self.desk.screen, Panel::Browse);
                    eprintln!("PASS boîtier 3D, rotation, favori, voisin, retour");
                }
            }
            if arg("--test-path") {
                self.test_path()
            }
        } else if let Some(source) = self.sources.active().cloned() {
            self.load(source)
        } else {
            self.desk.screen = Panel::AddSource;
            self.draw(3200)
        }
    }
    fn test_path(&mut self) {
        self.switch(12);
        self.select(100);
        self.select(23);
        self.select(370);
        self.select(371);
        self.select(40);
        self.back();
        self.switch(14);
        assert!(self.matches.len() == 1 && self.library.pinned.len() == 1);
        self.switch(13);
        self.select(100);
        self.select(50);
        assert_eq!(self.episodes.len(), 192);
        self.select(56);
        self.select(56);
        self.select(55);
        assert_eq!(self.desk.clip, 16);
        self.select(940);
        assert_eq!(self.desk.screen, Panel::Detail);
        self.back();
        assert_eq!(self.episode, Some(16));
        self.back();
        assert_eq!(self.episode, None);
        self.home();
        self.setup_guide();
        assert_eq!(self.desk.screen, Panel::Guide);
        self.select(103);
        assert_eq!(self.desk.screen, Panel::Programme);
        self.home();
        self.switch(16);
        self.select(202);
        self.select(231);
        self.select(232);
        self.select(234);
        self.select(234);
        self.switch(11);
        assert_eq!(self.matches.len(), 18);
        eprintln!("PASS navigation, favoris, dock, série, guide et apparence");
    }
}
fn probing() -> bool {
    arg("--trace-live") && std::env::args().any(|a| a.starts_with("--probe-live="))
}
fn testing() -> bool {
    std::env::args().any(|a| a.starts_with("--test-") || a == "--demo")
}
fn apple_tv_generation() -> Option<usize> {
    static MODEL: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
    *MODEL.get_or_init(|| {
        extern "C" {
            fn sysctlbyname(
                name: *const i8,
                ptr: *mut u8,
                len: *mut usize,
                data: Obj,
                n: usize,
            ) -> i32;
        }
        let mut machine = [0u8; 64];
        let mut len = machine.len();
        unsafe {
            sysctlbyname(
                c"hw.machine".as_ptr(),
                machine.as_mut_ptr(),
                &mut len,
                NIL,
                0,
            );
        }
        let mut name = String::from_utf8_lossy(&machine).into_owned();
        if cfg!(target_abi = "sim") {
            if arg("--simulate-hd") {
                return Some(5);
            }
            if let Ok(model) = std::env::var("SIMULATOR_MODEL_IDENTIFIER") {
                name = model;
            }
        }
        name.strip_prefix("AppleTV")?
            .split(',')
            .next()?
            .parse()
            .ok()
    })
}
fn is_hd() -> bool {
    apple_tv_generation() == Some(5)
}
fn arg(flag: &str) -> bool {
    std::env::args().any(|a| a == flag)
}
fn with_tv(f: impl FnOnce(&mut Tv)) {
    APP.with(|app| {
        if let Ok(mut state) = app.try_borrow_mut() {
            if let Some(tv) = state.as_mut() {
                f(tv);
            }
        }
    });
}
extern "C" fn select(_: Obj, _: Obj, button: Obj) {
    with_tv(|tv| {
        let tag = send!(button,"tag";isize);
        // An OK released after scrolling may still name the removed button.
        if tv.buttons.iter().any(|entry| entry.1 == button) && !tv.dock_release_event(tag) {
            tv.select(tag);
        }
    });
}
extern "C" fn back(_: Obj, _: Obj, _: Obj) {
    with_tv(|tv| tv.back());
}
extern "C" fn timer(_: Obj, _: Obj, _: Obj) {
    with_tv(|tv| tv.tick());
}
extern "C" fn preferred_focus(_: Obj, _: Obj) -> Obj {
    let view = FOCUS.with(Cell::get);
    if view.is_null() {
        o!(class("NSArray"), "array")
    } else {
        o!(class("NSArray"),"arrayWithObject:",Obj=>view)
    }
}
extern "C" fn press(_: Obj, _: Obj, set: Obj, _: Obj) {
    let press = send!(o!(set,"anyObject"),"type";isize);
    with_tv(|tv| {
        if tv.vibe.is_some(){
            tv.vibe_press(press);
        }else if tv.player.is_some() {
            tv.video_key(press);
        }
    });
}
extern "C" fn resign(_: Obj, _: Obj, _: Obj) {
    with_tv(|tv| {tv.suspend_vibe();tv.reveal_password(false)});
}
extern "C" fn connect(_: Obj, _: Obj, scene: Obj, _: Obj, _: Obj) {
    let window = o!(o!(class("UIWindow"),"alloc"),"initWithWindowScene:",Obj=>scene);
    let frame = send!(o!(scene,"coordinateSpace"),"bounds";Rect);
    v!(window,"setFrame:",Rect=>frame);
    let controller = o!(class("DockBrowser"), "new");
    v!(window,"setRootViewController:",Obj=>controller);
    v!(window, "makeKeyAndVisible");
    let mut tv = Tv::new(window, controller);
    tv.setup();
    APP.with(|app| *app.borrow_mut() = Some(tv));
    #[cfg(target_abi = "sim")]
    if arg("--test-connect") && arg("--test-eye") {
        with_tv(|tv| tv.select(316));
        resign(NIL, NIL, NIL);
        with_tv(|tv| {
            assert!(send!(tv.fields[2],"isSecureTextEntry";bool));
            eprintln!("PASS masquage immédiat à la désactivation de la scène");
        });
    }
    #[cfg(target_abi = "sim")]
    if arg("--test-sync") && !arg("--vlc") {
        o!(class("NSTimer"),"scheduledTimerWithTimeInterval:target:selector:userInfo:repeats:",f64=>0.012,Obj=>controller,Obj=>sel("sampleMedia:\0"),Obj=>NIL,bool=>true);
    }
    o!(class("NSTimer"),"scheduledTimerWithTimeInterval:target:selector:userInfo:repeats:",
        f64=>0.5,Obj=>controller,Obj=>sel("timer:\0"),Obj=>NIL,bool=>true);
}

fn main() {
    unsafe {
        let pool = objc_autoreleasePoolPush();
        register("NSObject", "DockApplication", "UIApplicationDelegate", &[]);
        register("UILabel", "DockInkLabel", "", &[]);
        remote::register_arrow_watch();
        register(
            "NSObject",
            "DockScene",
            "UIWindowSceneDelegate",
            &[
                (
                    "scene:willConnectToSession:options:",
                    connect as *const (),
                    "v@:@@@",
                ),
                ("sceneWillResignActive:", resign as *const (), "v@:@"),
            ],
        );
        register(
            "UIViewController",
            "DockBrowser",
            "UIGestureRecognizerDelegate",
            &[
                ("cinemaHold:", controls::hold as *const (), "v@:@"),
                ("cinemaTap:", controls::tap as *const (), "v@:@"),
                ("cinemaPan:", controls::pan as *const (), "v@:@"),
                ("selectItem:", select as *const (), "v@:@"),
                ("back:", back as *const (), "v@:@"),
                ("timer:", timer as *const (), "v@:@"),
                ("vibeTick:", vibe::tick as *const (), "v@:@"),
                #[cfg(target_abi = "sim")]
                ("sampleMedia:", media_probe::sample as *const (), "v@:@"),
                ("resumeTick:", cinema::resume_tick as *const (), "v@:@"),
                (
                    "shouldUpdateFocusInContext:",
                    remote::should_focus as *const (),
                    "B@:@",
                ),
                ("deferredFocus:", remote::deferred as *const (), "v@:@"),
                ("runDeferred:", remote::run_deferred as *const (), "v@:@"),
                (
                    "applyNativeFocus:",
                    remote::apply_native_focus as *const (),
                    "v@:@",
                ),
                ("searchReturn:", remote::search as *const (), "v@:@"),
                (
                    "didUpdateFocusInContext:withAnimationCoordinator:",
                    remote::focus as *const (),
                    "v@:@@",
                ),
                ("turnCase:", inspector::pan as *const (), "v@:@"),
                ("stepCase:", inspector::step as *const (), "v@:@"),
                ("playKey:", remote::play as *const (), "v@:@"),
                ("holdPlay:", remote::hold_play as *const (), "v@:@"),
                ("holdOK:", remote::hold_ok as *const (), "v@:@"),
                ("dragDock:", remote::drag_dock as *const (), "v@:@"),
                (
                    "gestureRecognizerShouldBegin:",
                    remote::should_begin as *const (),
                    "B@:@",
                ),
                (
                    "gestureRecognizer:shouldRecognizeSimultaneouslyWithGestureRecognizer:",
                    remote::simultaneous as *const (),
                    "B@:@@",
                ),
                ("wander:", remote::pan as *const (), "v@:@"),
                ("tapPointer:", remote::tap_pointer as *const (), "v@:@"),
                (
                    "preferredFocusEnvironments",
                    preferred_focus as *const (),
                    "@@:",
                ),
            ],
        );
        register(
            "UIViewController",
            "DockCinema",
            "",
            &[("pressesBegan:withEvent:", press as *const (), "v@:@@")],
        );
        let lib = o!(class("VLCLibrary"), "sharedLibrary");
        v!(lib,"setLoggers:",Obj=>o!(class("NSArray"),"array"));
        let delegate = o!(string("DockApplication"), "retain");
        objc_autoreleasePoolPop(pool);
        UIApplicationMain(0, std::ptr::null_mut(), NIL, delegate);
    }
}
