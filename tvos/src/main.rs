#![allow(unused_unsafe)]
#[macro_use]
mod apple;
mod player;
mod quality;
mod vault;

use apple::*;
use dock_core::{Catalog, Guide, Item, Kind, Programme, Source};
use player::{duration, Player, Status};
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::time::Instant;

thread_local! {
    static APP:RefCell<Option<Tv>>=const {RefCell::new(None)};
    // UIKit can ask for focus synchronously during a redraw while APP is borrowed.
    static FOCUS:Cell<Obj>=const {Cell::new(NIL)};
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

#[derive(PartialEq, Clone, Copy)]
enum Screen {
    Connect,
    Browse,
    Detail,
    Settings,
    Groups,
    Episodes,
    Guide,
}
const PAGE: usize = 10;
const TABS: [&str; 6] = ["Tout", "Direct", "Films", "Séries", "Favoris", "Récents"];
const ENGINES: [&str; 3] = ["Automatique", "Apple AVPlayer", "VLC"];
const INK: u32 = 0xf1f6ff;
const MUTE: u32 = 0xadbeda;
const MINT: u32 = 0x68e4d3;

enum Reply {
    Loaded(Source, Result<Catalog, String>),
    Guide(Result<Guide, String>),
    Channel(Vec<Programme>),
    Episodes(Result<Vec<Item>, String>),
    Found(Vec<usize>),
}

struct Tv {
    _window: Obj,
    root: Obj,
    canvas: Obj,
    focus: Obj,
    fields: [Obj; 3],
    menu: Obj,
    status: Obj,
    screen: Screen,
    tab: usize,
    page: usize,
    group_page: usize,
    focused_tag: isize,
    query: String,
    group: Option<String>,
    note: String,
    catalog: std::sync::Arc<Catalog>,
    matches: Vec<usize>,
    groups: Vec<String>,
    source: Option<Source>,
    source_id: String,
    save_source: bool,
    pending: Option<Receiver<Reply>>,
    selection: usize,
    episodes: Vec<Item>,
    episode_page: usize,
    episode: Option<usize>,
    guide: Option<Guide>,
    channel_guide: Option<(usize, Vec<Programme>)>,
    guide_page: usize,
    replay: Option<Item>,
    player: Option<Player>,
    library: vault::Library,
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

fn item_key(source_id: &str, i: &Item) -> String {
    vault::digest(&format!("{source_id}/{}", i.id))
}

impl Tv {
    fn new(window: Obj, root: Obj) -> Self {
        let menu = o!(o!(class("UITapGestureRecognizer"),"alloc"),"initWithTarget:action:",Obj=>root,Obj=>sel("back:\0"));
        let press = o!(class("NSNumber"),"numberWithInteger:",isize=>5);
        v!(menu,"setAllowedPressTypes:",Obj=>o!(class("NSArray"),"arrayWithObject:",Obj=>press));
        v!(o!(root,"view"),"addGestureRecognizer:",Obj=>menu);
        v!(menu, "release");
        Self {
            _window: window,
            root,
            menu,
            canvas: NIL,
            focus: NIL,
            fields: [NIL; 3],
            status: NIL,
            screen: Screen::Connect,
            tab: 0,
            page: 0,
            group_page: 0,
            focused_tag: 0,
            query: String::new(),
            group: None,
            note: String::new(),
            catalog: Default::default(),
            matches: vec![],
            groups: vec![],
            source: None,
            source_id: String::new(),
            save_source: true,
            pending: None,
            selection: 0,
            guide: None,
            channel_guide: None,
            guide_page: 0,
            replay: None,
            episodes: vec![],
            episode_page: 0,
            episode: None,
            player: None,
            library: vault::Library::load(),
            smoke: arg("--test-video"),
            smoke_vlc: arg("--vlc"),
            recorded: false,
        }
    }

    fn demo(&mut self) {
        let names = [
            "Spectre",
            "Fréquence",
            "Le voyage",
            "Les couleurs",
            "Lumières",
            "Horizon",
            "Contraste",
            "Le mouvement",
            "Le rythme",
            "Saturation",
            "L’instant",
            "Plein cadre",
        ];
        let mut items:Vec<_>=names.iter().enumerate().map(|(i,title)| Item{
            title:title.to_string(),id:format!("demo{i}"),url:"demo".into(),kind:Kind::Movie,
            description:"Mire animée locale, sans son. Elle permet de tester le lecteur et la reprise sans connexion.".into(),
            group:if i<6 {"Image".into()} else {"Mouvement".into()},..Default::default()
        }).collect();
        items.insert(
            1,
            Item {
                title: "Le studio · Direct".into(),
                kind: Kind::Live,
                guide_id: "studio".into(),
                id: "demo_tv".into(),
                group: "Image".into(),
                url: "demo".into(),
                description:
                    "Exemple de chaîne avec un guide local fictif. La mire est silencieuse.".into(),
                ..Default::default()
            },
        );
        self.pending = None;
        self.source = None;
        self.source_id = "demo".into();
        self.install(Catalog {
            items,
            guide_url: None,
        });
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
                        ..Default::default()
                    }
                })
                .collect(),
        );
        self.guide = Some(guide);
    }

    fn install(&mut self, catalog: Catalog) {
        self.groups = catalog
            .items
            .iter()
            .map(|i| i.group.as_str())
            .filter(|g| !g.is_empty())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .map(str::to_owned)
            .collect();
        self.matches = (0..catalog.items.len()).collect();
        self.catalog = std::sync::Arc::new(catalog);
        self.guide = None;
        self.channel_guide = None;
        self.replay = None;
        self.episodes.clear();
        self.tab = 0;
        self.query.clear();
        self.group = None;
        self.page = 0;
        self.episode = None;
        self.screen = Screen::Browse;
        self.draw(100);
    }

    fn load(&mut self, source: Source) {
        self.note = "Chargement de la liste…".into();
        self.pending = Some(task(move || {
            let result = dock_core::load(&source);
            Reply::Loaded(source, result)
        }));
        self.draw(40);
    }

    fn search(&mut self) {
        let items = self.catalog.clone();
        let kind = match self.tab {
            1 => Some(Kind::Live),
            2 => Some(Kind::Movie),
            3 => Some(Kind::Series),
            _ => None,
        };
        let group = self.group.clone();
        let query = self.query.clone();
        let tab = self.tab;
        let source = self.source_id.clone();
        let favorites = self.library.data.favorites.clone();
        let recent = self.library.recent.clone();
        self.page = 0;
        self.screen = Screen::Browse;
        self.note = "Recherche…".into();
        self.pending = Some(task(move || {
            let mut list = items.search(&query, kind, group.as_deref());
            if tab == 4 {
                list.retain(|i| favorites.contains(&item_key(&source, &items.items[*i])));
            } else if tab == 5 {
                let rank: std::collections::HashMap<_, _> = recent
                    .into_iter()
                    .enumerate()
                    .map(|(n, id)| (id, n))
                    .collect();
                let mut ordered: Vec<_> = list
                    .iter()
                    .filter_map(|i| {
                        rank.get(&item_key(&source, &items.items[*i]))
                            .map(|n| (*n, *i))
                    })
                    .collect();
                ordered.sort_unstable();
                list = ordered.into_iter().map(|(_, i)| i).collect();
            }
            Reply::Found(list)
        }));
        self.draw(40);
    }

    fn result(&mut self, r: Reply) {
        self.note.clear();
        match r {
            Reply::Loaded(source, Ok(c)) if !c.items.is_empty() => {
                if self.save_source && !vault::remember(&source) {
                    self.note =
                        "Liste ouverte. Le trousseau n’a pas pu mémoriser la source.".into();
                }
                self.source_id = vault::digest(&serde_json::to_string(&source).unwrap_or_default());
                self.source = Some(source);
                self.install(c);
            }
            Reply::Found(list) => {
                self.matches = list;
                self.draw(if self.matches.is_empty() { 30 } else { 100 });
            }
            Reply::Guide(Ok(guide)) => {
                self.guide = Some(guide);
                self.open_guide();
            }
            Reply::Channel(rows) => {
                self.channel_guide = Some((self.selection, rows));
                self.open_guide();
            }
            Reply::Guide(Err(_)) => {
                self.note = "Guide indisponible. Vous pouvez toujours regarder le direct.".into();
                self.draw(54);
            }
            Reply::Episodes(Ok(list)) if !list.is_empty() => {
                self.episodes = list;
                self.episode_page = 0;
                self.screen = Screen::Episodes;
                self.draw(100);
            }
            _ => {
                self.note = if matches!(r, Reply::Episodes(_)) {
                    "Aucun épisode accessible."
                } else {
                    "Liste inaccessible. Vérifiez le serveur et vos identifiants."
                }
                .into();
                self.draw(1);
            }
        }
    }

    fn card(&mut self, area: Rect, text: &str, tag: isize, active: bool) {
        let b = button(self.canvas, self.root, area, text, tag, active);
        if self.focus.is_null() || self.focused_tag == tag {
            self.focus = b;
        }
    }

    fn draw(&mut self, tag: isize) {
        let host = o!(self.root, "view");
        let bounds = send!(host,"bounds";Rect);
        self.focus = NIL;
        self.fields = [NIL; 3];
        self.focused_tag = tag;
        FOCUS.with(|f| f.set(NIL));
        v!(self.canvas, "removeFromSuperview");
        self.canvas = view(host, "UIView", bounds);
        let c = self.canvas;
        v!(c,"setBackgroundColor:",Obj=>color(0x0d1524));
        let can_go_back = self.screen != Screen::Browse
            && (self.screen != Screen::Connect || !self.catalog.items.is_empty())
            || self.pending.is_some();
        v!(self.menu,"setEnabled:",bool=>can_go_back);
        label(c, rect(95., 53., 420., 78.), "Dock IPTV", 51., 0.55, INK);
        label(
            c,
            rect(95., 134., 430., 42.),
            if self.source_id == "demo" {
                "DÉMONSTRATION"
            } else {
                "APPLE TV"
            },
            22.,
            0.36,
            MINT,
        );
        self.status = label(c, rect(90., 976., 1740., 58.), &self.note, 26., 0.1, MINT);
        if self.pending.is_some() {
            label(c, rect(505., 392., 1200., 114.), &self.note, 55., 0.5, INK);
            self.card(rect(505., 555., 480., 78.), "Annuler", 40, false);
        } else if self.screen == Screen::Connect {
            label(
                c,
                rect(478., 130., 1380., 96.),
                "Ouvrir une liste",
                55.,
                0.54,
                INK,
            );
            label(
                c,
                rect(478., 241., 1360., 58.),
                "URL de liste M3U ou adresse du serveur Xtream",
                32.,
                0.12,
                MUTE,
            );
            self.fields[0] = field(c, rect(478., 325., 1260., 84.), "https://…", "", false);
            self.fields[1] = field(
                c,
                rect(478., 449., 606., 84.),
                "Utilisateur Xtream",
                "",
                false,
            );
            self.fields[2] = field(c, rect(1126., 449., 612., 84.), "Mot de passe", "", true);
            self.card(rect(478., 584., 475., 82.), "Charger la liste", 1, true);
            self.card(rect(997., 584., 741., 82.), self.memory_text(), 2, false);
            self.card(rect(478., 727., 475., 82.), "Démonstration", 3, false);
            if !self.catalog.items.is_empty() {
                self.card(
                    rect(997., 727., 741., 82.),
                    "Retour au catalogue",
                    40,
                    false,
                );
            }
            label(
                c,
                rect(478., 850., 1360., 65.),
                "Utilisez votre iPhone pour saisir les adresses longues.",
                27.,
                0.,
                MUTE,
            );
            self.focus = self.fields[0];
        } else {
            for (i, title) in TABS.iter().enumerate() {
                self.card(
                    rect(94., 223. + i as f64 * 89., 320., 66.),
                    title,
                    10 + i as isize,
                    self.screen == Screen::Browse && i == self.tab,
                );
            }
            self.card(
                rect(94., 784., 320., 66.),
                "Réglages",
                16,
                self.screen == Screen::Settings,
            );
            self.card(rect(94., 873., 320., 66.), "Source", 17, false);
            match self.screen {
                Screen::Browse => {
                    let head = format!("{}   ·   {}", TABS[self.tab], self.matches.len());
                    label(c, rect(492., 64., 580., 79.), &head, 45., 0.5, INK);
                    self.fields[0] = field(
                        c,
                        rect(492., 195., 597., 80.),
                        "Titre ou groupe",
                        &self.query,
                        false,
                    );
                    self.card(rect(1120., 195., 274., 80.), "Rechercher", 30, false);
                    self.card(
                        rect(1425., 195., 391., 80.),
                        self.group.clone().as_deref().unwrap_or("Groupes"),
                        31,
                        self.group.is_some(),
                    );
                    self.grid(self.page, self.matches.len());
                }
                Screen::Groups => {
                    label(c, rect(492., 97., 1100., 74.), "Groupes", 47., 0.4, INK);
                    self.card(
                        rect(492., 195., 604., 80.),
                        "Tous les groupes",
                        32,
                        self.group.is_none(),
                    );
                    self.grid(self.group_page, self.groups.len());
                }
                Screen::Episodes => {
                    label(
                        c,
                        rect(492., 97., 1300., 74.),
                        &self.catalog.items[self.selection].title,
                        47.,
                        0.4,
                        INK,
                    );
                    self.card(rect(492., 195., 604., 80.), "Retour à la série", 40, false);
                    self.grid(self.episode_page, self.episodes.len());
                }
                Screen::Guide => {
                    label(
                        c,
                        rect(492., 97., 1300., 74.),
                        &self.catalog.items[self.selection].title,
                        47.,
                        0.4,
                        INK,
                    );
                    self.card(rect(492., 195., 604., 80.), "Retour à la chaîne", 40, false);
                    self.grid(self.guide_page, self.schedule().len());
                }
                Screen::Detail => self.detail(),
                Screen::Settings => self.settings(),
                _ => {}
            }
        }
        FOCUS.with(|f| f.set(self.focus));
        v!(self.root, "setNeedsFocusUpdate");
        v!(self.root, "updateFocusIfNeeded");
    }

    fn memory_text(&self) -> &'static str {
        if self.save_source {
            "Mémoriser dans le trousseau ✓"
        } else {
            "Ne pas mémoriser cette source"
        }
    }

    fn grid(&mut self, page: usize, len: usize) {
        let begin = page * PAGE;
        if len == 0 {
            label(
                self.canvas,
                rect(492., 400., 1100., 82.),
                "Aucun résultat",
                44.,
                0.3,
                MUTE,
            );
        }
        for n in 0..PAGE.min(len.saturating_sub(begin)) {
            let idx = begin + n;
            let name = match self.screen {
                Screen::Groups => self.groups[idx].clone(),
                Screen::Episodes => self.episodes[idx].title.clone(),
                Screen::Guide => {
                    let p = &self.schedule()[idx];
                    let when = if (p.start..p.end).contains(&now()) {
                        "En direct".into()
                    } else {
                        local_time(p.start)
                    };
                    format!("{when}   ·   {}", p.title)
                }
                _ => {
                    let item = &self.catalog.items[self.matches[idx]];
                    let marker = if self
                        .library
                        .data
                        .favorites
                        .contains(&item_key(&self.source_id, item))
                    {
                        "★  "
                    } else {
                        ""
                    };
                    format!("{marker}{}", item.title)
                }
            };
            let x = 492. + (n % 2) as f64 * 681.;
            let y = 332. + (n / 2) as f64 * 104.;
            self.card(rect(x, y, 643., 78.), &name, 100 + n as isize, false);
        }
        if page > 0 {
            self.card(rect(492., 881., 360., 68.), "Précédent", 41, false);
        }
        if begin + PAGE < len {
            self.card(rect(1456., 881., 360., 68.), "Suivant", 42, false);
        }
        if len > 0 {
            let count = format!("Page {} sur {}", page + 1, len.div_ceil(PAGE));
            let x = label(
                self.canvas,
                rect(882., 881., 550., 68.),
                &count,
                26.,
                0.,
                MUTE,
            );
            v!(x,"setTextAlignment:",isize=>1);
        }
    }

    fn item(&self) -> &Item {
        self.replay
            .as_ref()
            .or_else(|| self.episode.map(|i| &self.episodes[i]))
            .unwrap_or_else(|| &self.catalog.items[self.selection])
    }

    fn schedule(&self) -> &[Programme] {
        if let Some((id, rows)) = &self.channel_guide {
            if *id == self.selection {
                return rows;
            }
        }
        self.guide
            .as_ref()
            .map(|g| g.schedule(&self.catalog.items[self.selection]))
            .unwrap_or_default()
    }

    fn open_guide(&mut self) {
        let rows = self.schedule();
        let clock = now();
        let index = rows.partition_point(|p| p.start <= clock).saturating_sub(1);
        self.guide_page = index / PAGE;
        self.screen = Screen::Guide;
        self.draw(100 + (index % PAGE) as isize);
    }

    fn programme(&mut self, index: usize) {
        let Some(p) = self.schedule().get(index) else {
            return;
        };
        let channel = &self.catalog.items[self.selection];
        let clock = now();
        if (p.start..p.end).contains(&clock) {
            self.play(player::prefer_vlc(channel, self.library.engine), true, 0.);
            return;
        }
        let replay = self
            .source
            .as_ref()
            .and_then(|s| dock_core::replay_url(s, channel, p, clock));
        if let Some(url) = replay {
            self.replay = Some(Item {
                url,
                kind: Kind::Movie,
                title: p.title.clone(),
                description: p.description.clone(),
                id: format!("{}-archive-{}", channel.id, p.start),
                group: format!("Replay   ·   {}", channel.title),
                ..Default::default()
            });
            self.screen = Screen::Detail;
            self.draw(50);
        } else {
            let hint = if p.start > clock {
                "À venir"
            } else {
                "Replay indisponible"
            };
            let text = format!("{hint}   ·   {}", p.description);
            v!(self.status,"setText:",Obj=>string(&text));
        }
    }

    fn detail(&mut self) {
        let i = self.item().clone();
        let key = item_key(&self.source_id, &i);
        label(
            self.canvas,
            rect(510., 120., 1260., 55.),
            &i.group,
            30.,
            0.2,
            MINT,
        );
        let title = label(
            self.canvas,
            rect(510., 203., 1260., 159.),
            &i.title,
            56.,
            0.55,
            INK,
        );
        v!(title,"setNumberOfLines:",isize=>2);
        let desc = label(
            self.canvas,
            rect(510., 388., 1230., 168.),
            &i.description,
            29.,
            0.02,
            MUTE,
        );
        v!(desc,"setNumberOfLines:",isize=>4);
        let at = self.library.data.resume(&key) / 1000;
        let action = if i.kind == Kind::Series && i.url.is_empty() {
            "Afficher les épisodes".to_string()
        } else if at > 0 && i.kind != Kind::Live {
            format!("Reprendre à {}", duration(at))
        } else {
            "Lire".into()
        };
        self.card(rect(510., 589., 600., 85.), &action, 50, true);
        let star = if self.library.data.favorites.contains(&self.catalog_key()) {
            "Retirer des favoris"
        } else {
            "Ajouter aux favoris"
        };
        self.card(rect(1150., 589., 600., 85.), star, 51, false);
        self.card(rect(510., 735., 600., 80.), "Retour", 40, false);
        if at > 0 {
            self.card(rect(1150., 735., 600., 80.), "Depuis le début", 52, false);
        }
        if !i.url.is_empty() {
            let label = format!("Lecteur   ·   {}", ENGINES[self.library.engine % 3]);
            self.card(rect(510., 862., 600., 78.), &label, 53, false);
        }
        if i.kind == Kind::Live
            && (self.guide.is_some()
                || self.catalog.guide_url.is_some()
                || matches!(self.source, Some(Source::Xtream { .. })))
        {
            self.card(rect(1150., 862., 600., 78.), "Guide et replay", 54, false);
            let clock = now();
            if let Some(p) = self
                .schedule()
                .iter()
                .find(|p| (p.start..p.end).contains(&clock))
            {
                v!(desc,"setText:",Obj=>string(&format!("En direct   ·   {}\n{}",p.title,p.description)));
            }
        }
    }

    fn catalog_key(&self) -> String {
        item_key(&self.source_id, &self.catalog.items[self.selection])
    }

    fn settings(&mut self) {
        label(
            self.canvas,
            rect(510., 122., 1240., 86.),
            "Réglages",
            50.,
            0.5,
            INK,
        );
        let text = format!("Lecteur   ·   {}", ENGINES[self.library.engine % 3]);
        self.card(rect(510., 278., 750., 82.), &text, 53, false);
        self.card(
            rect(510., 397., 750., 82.),
            "Actualiser le catalogue",
            60,
            false,
        );
        self.card(rect(510., 516., 750., 82.), "Oublier la source", 61, false);
        self.card(rect(510., 635., 750., 82.), "Retour", 40, false);
        let boost = if self.library.data.enhance {
            "Image vive ✓"
        } else {
            "Image neutre"
        };
        self.card(rect(1300., 278., 495., 82.), boost, 62, false);
        let delay = format!("Son VLC   ·   {:+} ms", self.library.data.delay_ms);
        label(
            self.canvas,
            rect(1300., 390., 495., 82.),
            &delay,
            31.,
            0.22,
            INK,
        );
        self.card(rect(1300., 516., 230., 82.), "− 50 ms", 63, false);
        self.card(rect(1565., 516., 230., 82.), "+ 50 ms", 64, false);
        self.card(rect(1300., 635., 495., 82.), "Remettre à zéro", 65, false);
        label(
            self.canvas,
            rect(510., 727., 1290., 58.),
            "Le réglage de l’image et le décalage audio s’appliquent à VLC au prochain démarrage.",
            26.,
            0.,
            MUTE,
        );
        label(
            self.canvas,
            rect(510., 793., 1290., 58.),
            "VLC   ·   VideoLAN   ·   LGPL 2.1   ·   videolan.org",
            26.,
            0.,
            MUTE,
        );
    }
    fn back(&mut self) {
        if self.pending.take().is_some() {
            self.note.clear();
            self.draw(10);
            return;
        }
        self.note.clear();
        let tag = match self.screen {
            Screen::Detail if self.replay.is_some() => {
                self.replay = None;
                self.screen = Screen::Guide;
                100
            }
            Screen::Detail if self.episode.is_some() => {
                self.screen = Screen::Episodes;
                100 + (self.episode.take().unwrap() % PAGE) as isize
            }
            Screen::Detail => {
                self.screen = Screen::Browse;
                if self.tab >= 4 {
                    self.search();
                    return;
                }
                100 + (self
                    .matches
                    .iter()
                    .position(|i| *i == self.selection)
                    .unwrap_or(0)
                    % PAGE) as isize
            }
            Screen::Episodes => {
                self.screen = Screen::Detail;
                50
            }
            Screen::Guide => {
                self.screen = Screen::Detail;
                54
            }
            _ => {
                self.screen = Screen::Browse;
                10 + self.tab as isize
            }
        };
        self.draw(tag)
    }

    fn select(&mut self, tag: isize) {
        let text = |idx: usize| rust_string(o!(self.fields[idx], "text"));
        self.note.clear();
        match tag {
            1 => {
                let raw = text(0);
                let user = text(1);
                let pass = text(2);
                let source = match Source::parse(raw.trim()) {
                    Ok(s) if user.is_empty() && pass.is_empty() => s,
                    Ok(Source::Playlist(server))
                        if !user.is_empty()
                            && !pass.is_empty()
                            && (server.starts_with("https://")
                                || server.starts_with("http://")) =>
                    {
                        Source::Xtream {
                            server: server.trim_end_matches('/').into(),
                            username: user,
                            password: pass,
                        }
                    }
                    _ => {
                        v!(self.status,"setText:",Obj=>string("Vérifiez l’adresse et les deux champs Xtream."));
                        return;
                    }
                };
                self.load(source);
            }
            2 => {
                self.save_source = !self.save_source;
                let b = o!(self.canvas,"viewWithTag:",isize=>2);
                v!(b,"setTitle:forState:",Obj=>string(self.memory_text()),usize=>0);
            }
            3 => self.demo(),
            10..=15 => {
                self.tab = (tag - 10) as usize;
                self.query.clear();
                self.group = None;
                self.episode = None;
                self.replay = None;
                self.search();
            }
            16 => {
                self.screen = Screen::Settings;
                self.draw(53);
            }
            17 => {
                self.screen = Screen::Connect;
                self.draw(1);
            }
            30 => {
                self.query = text(0);
                self.search();
            }
            31 => {
                self.query = text(0);
                self.group_page = 0;
                self.screen = Screen::Groups;
                self.draw(32);
            }
            32 => {
                self.group = None;
                self.search();
            }
            40 => self.back(),
            41 | 42 => {
                let guide_len = if self.screen == Screen::Guide {
                    self.schedule().len()
                } else {
                    0
                };
                let (page, len) = match self.screen {
                    Screen::Groups => (&mut self.group_page, self.groups.len()),
                    Screen::Episodes => (&mut self.episode_page, self.episodes.len()),
                    Screen::Guide => (&mut self.guide_page, guide_len),
                    _ => (&mut self.page, self.matches.len()),
                };
                *page = if tag == 41 {
                    page.saturating_sub(1)
                } else {
                    (*page + 1).min(len.saturating_sub(1) / PAGE)
                };
                self.draw(100);
            }
            50 | 52 => {
                let i = self.item().clone();
                if i.kind == Kind::Series && i.url.is_empty() {
                    if let Some(src) = self.source.clone() {
                        self.pending =
                            Some(task(move || Reply::Episodes(dock_core::episodes(&src, &i))));
                        self.note = "Chargement des épisodes…".into();
                        self.draw(40);
                    }
                } else {
                    let key = item_key(&self.source_id, &i);
                    let at = if tag == 50 {
                        self.library.data.resume(&key) as f64 / 1000.
                    } else {
                        0.
                    };
                    self.play(player::prefer_vlc(&i, self.library.engine), true, at);
                }
            }
            51 => {
                self.library.data.favorite(&self.catalog_key());
                self.library.save();
                self.draw(51);
            }
            53 => {
                self.library.engine = (self.library.engine + 1) % 3;
                self.library.save();
                self.draw(53);
            }
            54 => {
                if !self.schedule().is_empty() {
                    self.open_guide();
                    return;
                }
                let url = self.catalog.guide_url.clone();
                let source = self.source.clone();
                let channel = self.item().clone();
                self.pending = Some(task(move || {
                    if let Some(src @ Source::Xtream { .. }) = source {
                        if let Ok(rows) = dock_core::channel_programmes(&src, &channel) {
                            if !rows.is_empty() {
                                return Reply::Channel(rows);
                            }
                        }
                    }
                    Reply::Guide(
                        url.ok_or_else(String::new)
                            .and_then(|url| dock_core::load_guide(&url)),
                    )
                }));
                self.note = "Chargement du guide…".into();
                self.draw(40);
            }
            62..=65 => {
                let data = &mut self.library.data;
                match tag {
                    62 => data.enhance = !data.enhance,
                    63 => data.delay_ms = data.delay_ms.saturating_sub(50).max(-3000),
                    64 => data.delay_ms = data.delay_ms.saturating_add(50).min(3000),
                    _ => {
                        data.delay_ms = 0;
                        data.enhance = false;
                    }
                }
                self.library.save();
                self.draw(tag);
            }
            60 => {
                if let Some(source) = self.source.clone() {
                    self.load(source);
                } else {
                    self.demo();
                }
            }
            61 => {
                if vault::forget() {
                    self.source = None;
                    self.source_id.clear();
                    self.catalog = Default::default();
                    self.replay = None;
                    self.guide = None;
                    self.channel_guide = None;
                    self.episodes.clear();
                    self.episode = None;
                    self.matches.clear();
                    self.groups.clear();
                    self.query.clear();
                    self.screen = Screen::Connect;
                    self.note = "Source oubliée sur cet appareil.".into();
                } else {
                    self.note = "Suppression impossible. Vérifiez le trousseau.".into();
                }
                self.draw(1);
            }
            100..=109 => {
                let offset = (tag - 100) as usize;
                match self.screen {
                    Screen::Groups => {
                        self.group = self.groups.get(self.group_page * PAGE + offset).cloned();
                        self.search();
                        return;
                    }
                    Screen::Episodes => {
                        self.episode = Some(self.episode_page * PAGE + offset);
                    }
                    Screen::Guide => {
                        self.programme(self.guide_page * PAGE + offset);
                        return;
                    }
                    Screen::Browse => {
                        self.episode = None;
                        self.replay = None;
                        let Some(id) = self.matches.get(self.page * PAGE + offset) else {
                            return;
                        };
                        self.selection = *id;
                    }
                    _ => return,
                }
                self.screen = Screen::Detail;
                self.draw(50);
            }
            _ => {}
        }
    }

    fn play(&mut self, vlc: bool, retry: bool, resume: f64) {
        let item = self.item();
        let profile = quality::Profile::new(
            is_hd(),
            self.library.data.enhance || self.smoke && arg("--test-controls"),
            self.library.data.delay_ms,
        );
        let key = item_key(&self.source_id, item);
        self.player = Player::start(self.root, item, key, vlc, retry, resume, profile);
        if self.player.is_none() {
            if retry {
                self.play(!vlc, false, resume);
            } else {
                self.note = "Vidéo indisponible sur cet appareil.".into();
                self.draw(53);
            }
        }
    }

    fn tick(&mut self) {
        if self.smoke && self.player.is_none() && self.screen == Screen::Browse && !self.recorded {
            self.select(100);
            self.play(self.smoke_vlc, false, 0.);
        }
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(r) => {
                    self.pending = None;
                    self.result(r);
                }
                Err(TryRecvError::Disconnected) => {
                    self.pending = None;
                    self.note = "Une erreur a interrompu le chargement.".into();
                    self.draw(10);
                }
                _ => {}
            }
        }
        let Some(p) = self.player.as_mut() else {
            return;
        };
        let state = p.tick(self.root);
        if self.smoke
            && p.vlc
            && p.ready
            && arg("--test-controls")
            && p.position >= 2.
            && p.corrections == 0
        {
            p.command(4);
            p.command(0);
            p.command(1);
        }
        if p.ready && (p.last_save.elapsed().as_secs() >= 30 || !matches!(state, Status::Active)) {
            self.library.played(&p.id, p.position, p.length);
            if self.replay.is_some() || self.episode.is_some() {
                let key = item_key(&self.source_id, &self.catalog.items[self.selection]);
                self.library.recent.retain(|entry| *entry != key);
                self.library.recent.insert(0, key);
                self.library.save();
            }
            p.last_save = Instant::now();
        }
        let test_length = if self.smoke && arg("--test-controls") {
            12.
        } else {
            5.
        };
        if self.smoke && p.ready && p.position >= test_length && !self.recorded {
            self.recorded = true;
            eprintln!(
                "PASS lecture {} temps {:.2} s, images VLC {}, pertes VLC {}, recalages {}, filtre suspendu {}",
                if p.vlc { "VLC" } else { "AVPlayer" },
                p.position,
                p.shown,
                p.lost,
                p.corrections,p.filter_suspended
            );
            p.dismiss();
        }
        if matches!(state, Status::Active) {
            return;
        }
        let failed = matches!(state, Status::Failed);
        if failed {
            p.dismiss();
        }
        let (vlc, at, retry, fixes, lost) = (p.vlc, p.position, p.retry, p.corrections, p.lost);
        let filter = if p.filter_suspended {
            "   ·   Filtre suspendu pour préserver la fluidité"
        } else {
            ""
        };
        self.player = None;
        if failed && retry && !self.smoke {
            self.play(!vlc, false, at);
            return;
        }
        self.note = if failed {
            "Lecture interrompue. Vérifiez la source ou changez de lecteur.".into()
        } else if vlc {
            format!("VLC   ·   Images perdues {lost}   ·   Recalages {fixes}{filter}")
        } else {
            format!("Apple AVPlayer   ·   Recalages {fixes}")
        };
        self.draw(50);
        if self.smoke {
            eprintln!("Fin du contrôle de lecture. Échec {failed}");
        }
    }
}

fn is_hd() -> bool {
    extern "C" {
        fn sysctlbyname(name: *const i8, ptr: *mut u8, len: *mut usize, data: Obj, n: usize)
            -> i32;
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
    machine.starts_with(b"AppleTV5,") || cfg!(target_abi = "sim") && arg("--simulate-hd")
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
    with_tv(|tv| tv.select(send!(button,"tag";isize)));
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
        if let Some(p) = tv.player.as_mut() {
            p.command(press);
        }
    });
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
    o!(class("NSTimer"),"scheduledTimerWithTimeInterval:target:selector:userInfo:repeats:",
        f64=>0.5,Obj=>controller,Obj=>sel("timer:\0"),Obj=>NIL,bool=>true);
}

impl Tv {
    fn setup(&mut self) {
        if self.smoke || arg("--demo") || arg("--test-guide") || arg("--test-settings") {
            self.demo();
            if arg("--test-settings") {
                self.select(16);
            }
            if arg("--test-guide") {
                self.select(101);
                self.select(54);
            }
        } else if let Some(source) = vault::saved() {
            self.load(source);
        } else {
            self.draw(1);
        }
    }
}

fn main() {
    unsafe {
        let pool = objc_autoreleasePoolPush();
        register("NSObject", "DockApplication", "UIApplicationDelegate", &[]);
        register(
            "NSObject",
            "DockScene",
            "UIWindowSceneDelegate",
            &[(
                "scene:willConnectToSession:options:",
                connect as *const (),
                "v@:@@@",
            )],
        );
        register(
            "UIViewController",
            "DockBrowser",
            "",
            &[
                ("selectItem:", select as *const (), "v@:@"),
                ("back:", back as *const (), "v@:@"),
                ("timer:", timer as *const (), "v@:@"),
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
