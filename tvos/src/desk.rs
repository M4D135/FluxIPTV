use super::*;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Panel {
    #[default]
    Home,
    Browse,
    Groups,
    Sort,
    Facets,
    Detail,
    Case,
    Episodes,
    Guide,
    Programme,
    Settings,
    Studio,
    Network,
    Playback,
    Remote,
    Lists,
    ListSettings,
    Assign,
    Versions,
    Profiles,
    Authorize,
    Pin,
    Delete,
    Sources,
    Connect,
    AddSource,
    Description,
    Shortcuts,
    ChangeParent,
    ConfirmRestore,
    ChildPermissions,
    Hidden,
    Folders,
}

pub const BROWSE_TILE_END: isize = 190;

#[derive(Clone, Copy)]
pub enum Deferred {
    View(Obj),
    Tag(isize),
    Scroll(usize, usize),
    Sidebar(usize, isize),
    RevealDock,
    CloseTempDock,
    DockStep(usize),
}

#[derive(Clone)]
pub struct DockMove {
    pub tag: isize,
    pub original: Vec<isize>,
    pub start_slot: usize,
    pub slot: usize,
    pub pan_slot: usize,
    pub holding: bool,
    pub dragged: bool,
}
#[derive(Default)]
pub struct Desk {
    pub screen: Panel,
    pub inspector: case_model::Inspector,
    pub seasons: Vec<std::ops::Range<usize>>,
    pub clip: usize,
    pub season_start: usize,
    pub episode_start: usize,
    pub stack: Vec<(Panel, isize, usize)>,
    pub nav: Navigation,
    pub sidebar_counts: SidebarCounts,
    pub result_counts: [usize; 3],
    pub test_step: usize,
    pub section: usize,
    pub scope: usize,
    pub current: isize,
    pub zone: usize,
    pub tab: usize,
    pub first: usize,
    pub browse_item: Option<usize>,
    pub extra_page: usize,
    pub search: String,
    pub group: Option<String>,
    pub facet: Option<String>,
    pub list: Option<usize>,
    pub editing: usize,
    pub folder: Option<usize>,
    pub versions: Vec<usize>,
    pub facet_query: String,
    pub facet_rows: Vec<usize>,
    pub selected_facets: std::collections::BTreeSet<String>,
    pub assign_create: Option<isize>,
    pub pin_target: Option<String>,
    pub new_pin: bool,
    pub attempts: u8,
    pub locked_until: i64,
    pub confirm: isize,
    pub cloud_copy: Option<Library>,
    pub draft: Option<[String; 5]>,
    pub playlist: bool,
    pub webdav: Option<dock_core::folder::Folder>,
    pub custom_guide: bool,
    pub source_edit: Option<usize>,
    pub counts: [usize; 4],
    pub facets: Vec<(&'static str, usize)>,
    pub groups: Vec<(String, usize)>,
    pub organizing: bool,
    pub sidebar_start: usize,
    pub sidebar_fit: usize,
    pub group_query: String,
    pub hidden_groups: Vec<String>,
    pub quick: Vec<usize>,
    pub shortcut: Option<String>,
    pub temp_dock: bool,
    pub dock_release: Option<(isize, Instant)>,
    pub deferred: Option<(Obj, Deferred)>,
    pub dock_move: Option<DockMove>,
    pub theme_space: usize,
    pub studio: studio::Studio,
    pub last_tag: isize,
    pub trailer: Option<Item>,
    pub cursor: Point,
    pub remembered_tag: isize,
    pub shelf_tab: isize,
    pub group_keys: Vec<usize>,
}
impl Tv {
    pub fn go(&mut self, screen: Panel, focus: isize) {
        let s = &mut self.desk;
        if s.screen != screen {
            s.stack.push((s.screen, self.focused_tag, s.extra_page));
            s.extra_page = 0;
            s.screen = screen;
        }
        self.draw(focus)
    }
    pub fn horizontal_grid(&self) -> bool {
        self.library.settings.layout % 2 == 1
    }
    pub fn browse_window(&self) -> Window {
        let g = self.grid();
        Window {
            cols: g.columns,
            rows: g.rows,
            horizontal: self.horizontal_grid(),
            len: self.matches.len(),
            first: self.desk.first,
        }
    }
    pub fn browse_slot_index(&self, tag: isize) -> Option<usize> {
        (self.desk.screen == Panel::Browse && (100..BROWSE_TILE_END).contains(&tag))
            .then(|| self.desk.first + (tag - 100) as usize)
            .filter(|&idx| idx < self.matches.len())
    }
    pub fn browse_item_for_tag(&self, tag: isize) -> Option<usize> {
        self.browse_slot_index(tag).map(|idx| self.matches[idx])
    }
    pub fn browse_active_match(&self) -> Option<usize> {
        if self.matches.is_empty() {
            return None;
        }
        if let Some(idx) = self.browse_slot_index(self.focused_tag) {
            return Some(idx);
        }
        if let Some(id) = self.desk.browse_item {
            if let Some(idx) = self.matches.iter().position(|&m| m == id) {
                return Some(idx);
            }
        }
        let slot = self.desk.remembered_tag.saturating_sub(100).max(0) as usize;
        Some((self.desk.first + slot).min(self.matches.len() - 1))
    }
    pub fn sync_browse_window(&mut self, focus_grid: bool) -> isize {
        if self.matches.is_empty() {
            self.desk.first = 0;
            self.desk.browse_item = None;
            self.desk.remembered_tag = 100;
            return 29;
        }
        let idx = self.browse_active_match().unwrap_or(0);
        let (first, slot) = self.browse_window().reveal(idx);
        self.desk.first = first;
        self.desk.browse_item = Some(self.matches[idx]);
        let tile = 100 + slot as isize;
        self.desk.remembered_tag = tile;
        if focus_grid {
            tile
        } else {
            self.focused_tag
        }
    }
    pub fn remember_place(&mut self) {
        if self.desk.current != 0 && self.desk.screen == Panel::Browse {
            let item = self
                .browse_active_match()
                .and_then(|idx| self.matches.get(idx).copied());
            let d = &mut self.desk;
            let tag = if (100..BROWSE_TILE_END).contains(&self.focused_tag) {
                self.focused_tag
            } else {
                d.remembered_tag.max(100)
            };
            d.nav.positions.insert(
                d.current,
                Position {
                    query: d.search.clone(),
                    group: d.group.clone(),
                    filter: d.facet.clone(),
                    list: d.list,
                    first: d.first,
                    item,
                    tag,
                },
            );
        }
    }
    pub fn switch(&mut self, tag: isize) {
        self.remember_place();
        self.episode = None;
        self.replay = None;
        self.desk.trailer = None;
        self.desk.shortcut = None;
        self.desk.temp_dock = false;
        self.desk.dock_move = None;
        self.desk.deferred = None;
        self.fetch_info = None;
        self.metadata = None;
        self.sleeve = Default::default();
        self.desk.stack.clear();
        self.desk.nav.visit(tag);
        self.desk.current = tag;
        self.desk.extra_page = 0;
        self.desk.organizing = false;
        self.desk.sidebar_start = 0;
        match tag {
            9 => {
                self.desk.screen = Panel::Home;
                self.draw(9)
            }
            16 => {
                self.desk.screen = Panel::Settings;
                self.desk.section = 0;
                self.draw(800)
            }
            17 => {
                self.desk.screen = Panel::Sources;
                self.draw(290)
            }
            _ => {
                let d = &mut self.desk;
                d.scope = 0;
                d.section = 0;
                d.tab = if tag >= 66 {
                    (tag - 60) as usize
                } else {
                    (tag - 10) as usize
                };
                let pos = d.nav.positions.get(&tag).cloned().unwrap_or_default();
                d.search = pos.query;
                d.group = pos.group;
                d.facet = pos.filter.or_else(|| {
                    self.library
                        .group_filter
                        .get(&format!("{}-{}", self.source_id, d.tab))
                        .cloned()
                });
                d.list = pos.list.filter(|i| *i < self.library.lists.len());
                d.first = pos.first;
                d.browse_item = pos.item;
                if (100..BROWSE_TILE_END).contains(&pos.tag) {
                    d.remembered_tag = pos.tag;
                } else if pos.tag == 0 {
                    d.remembered_tag = 100;
                }
                self.open_results(
                    false,
                    if tag == 10 && pos.tag == 0 {
                        29
                    } else {
                        pos.tag.max(100)
                    },
                );
            }
        }
    }
    pub fn home(&mut self) {
        self.switch(9)
    }
    pub fn back(&mut self) {
        if self.desk.dock_move.is_some() {
            self.finish_dock_move(false);
            return;
        }
        if self.desk.temp_dock && self.desk.zone == 1 {
            self.close_temp_dock();
            return;
        }
        if self.rotating() {
            return self.set_rotation(false);
        }
        if self.layout.fan.is_some() {
            return self.back_fan();
        }
        if self.desk.screen == Panel::Studio && self.studio_back() {
            return;
        }
        if self.layout.inline.is_some() {
            self.close_inline();
            return;
        }
        self.note.clear();
        if self.cinema.waiting {
            self.cinema.waiting = false;
            self.desk.trailer = None;
            self.draw(self.focused_tag);
            return;
        }
        if self.pending.take().is_some() {
            self.draw(self.desk.last_tag);
            return;
        }
        if self.desk.screen == Panel::Browse && self.desk.organizing {
            return self.finish_organizing();
        }
        if self.desk.screen == Panel::Groups {
            self.desk.group_query.clear();
            self.refresh_groups();
        }
        if self.desk.screen == Panel::Guide {
            self.restore_guide_origin();
        }
        let d = &mut self.desk;
        if d.screen == Panel::Connect && !d.stack.is_empty() {
            d.draft = None;
            d.source_edit = None;
        }
        if d.screen == Panel::ListSettings {
            d.editing = 0
        }
        if d.screen == Panel::Hidden {
            d.stack.pop();
            self.desk.group = None;
            return self.open_results(true, 100);
        }
        if d.screen == Panel::Episodes {
            self.episode = None;
        }
        if d.screen == Panel::Detail {
            if d.trailer.take().is_some() {
                self.draw(27);
                return;
            }
            self.replay = None;
            if self.episode.take().is_none() {
                self.metadata = None;
                self.sleeve = Default::default();
                self.fetch_info = None;
            }
        }
        if d.screen == Panel::Connect && self.catalog.items.is_empty() && d.stack.is_empty() {
            return;
        }
        if let Some((screen, tag, page)) = d.stack.pop() {
            d.screen = screen;
            d.extra_page = page;
            if screen == Panel::Browse {
                let focus = if (100..BROWSE_TILE_END).contains(&tag) {
                    self.sync_browse_window(true)
                } else {
                    self.sync_browse_window(false);
                    tag
                };
                if self.desk.tab >= 4 || self.desk.list.is_some() {
                    self.open_results(false, focus);
                    return;
                }
                self.draw(focus);
                return;
            }
            self.draw(tag);
            return;
        }
        if self.catalog.items.is_empty() {
            d.screen = Panel::AddSource;
            self.draw(3200);
            return;
        }
        if d.screen == Panel::Home {
            return;
        }
        if !self.library.settings.back_direct && d.zone != 1 && !self.control(8).is_null() {
            self.focus_tag(8);
            return;
        }
        self.previous();
    }
    pub fn previous(&mut self) {
        let target = self.desk.nav.back();
        self.switch(target)
    }
    pub fn open_results(&mut self, reset: bool, tag: isize) {
        let d = &mut self.desk;
        if reset {
            d.first = 0;
            d.browse_item = None;
            d.remembered_tag = 100;
        }
        d.extra_page = 0;
        d.stack.clear();
        d.screen = Panel::Browse;
        d.organizing = false;
        d.group_query.clear();
        let key = format!("{}-{}", self.source_id, d.tab);
        if let Some(code) = &d.facet {
            self.library.group_filter.insert(key, code.clone());
        } else {
            self.library.group_filter.remove(&key);
        }
        let q = Query {
            scope: d.scope,
            tab: d.tab,
            source: self.source_id.clone(),
            text: d.search.clone(),
            group: d.group.clone(),
            facet: d.facet.clone(),
            list: d.list,
        };
        let profile = self.library.current.clone();
        let catalog = self.catalog.clone();
        let index = self.index.clone();
        if catalog.items.len() < 3000 {
            self.result(Reply::Found(search(&catalog, &index, &profile, &q), tag));
        } else {
            self.busy(
                "Recherche…",
                task(move || Reply::Found(search(&catalog, &index, &profile, &q), tag)),
            );
        }
    }
    pub fn busy(&mut self, note: &str, pending: Receiver<Reply>) {
        self.note = note.into();
        self.pending = Some(pending);
        self.desk.last_tag = self.focused_tag;
        self.draw(40);
    }
    pub fn refresh_groups(&mut self) {
        let query = self.desk.group_query.to_lowercase();
        self.desk.group_keys = self
            .desk
            .groups
            .iter()
            .enumerate()
            .filter(|(_, (name, _))| query.is_empty() || name.to_lowercase().contains(&query))
            .map(|(i, _)| i)
            .collect()
    }
    pub fn prepare_title(&mut self, id: usize) -> bool {
        let Some(i) = self.catalog.items.get(id) else {
            return false;
        };
        if !self.library.permits(&self.source_id, i) {
            self.note = "Titre non autorisé dans ce profil.".into();
            self.draw(8);
            return false;
        }
        self.episode = None;
        self.replay = None;
        self.desk.trailer = None;
        self.metadata = None;
        self.sleeve = Default::default();
        self.fetch_info = None;
        self.episodes.clear();
        self.selection = id;
        if self.desk.screen == Panel::Browse {
            self.desk.browse_item = Some(id);
        }
        true
    }
    pub fn open_title(&mut self, id: usize, immediate: bool) {
        if !self.prepare_title(id) {
            return;
        }
        let i = &self.catalog.items[id];
        if i.kind == Kind::Movie {
            if let Some(src @ Source::Xtream { .. }) = self.source.clone() {
                let item = i.clone();
                let (tx, rx) = channel();
                self.fetch_info = Some(rx);
                std::thread::spawn(move || {
                    let _ = tx.send(dock_core::movie_info(&src, &item).ok());
                });
            }
        }
        if i.kind == Kind::Live && immediate {
            self.start_video(false);
        } else {
            self.go(Panel::Detail, 50);
        }
    }
    pub fn open_episodes(&mut self) {
        let i = self.item().clone();
        if self.source_id == "demo" {
            self.result(Reply::Episodes(Ok((1..=12)
                .flat_map(|season| {
                    (1..=16).map(move |ep| Item {
                        id: format!("demo-series-{season}-{ep}"),
                        title: if season == 12 && ep == 15 {
                            "Le chemin du retour".into()
                        } else {
                            format!("Les retrouvailles — chapitre {ep}")
                        },
                        kind: Kind::Episode,
                        group: format!("Les saisons · Saison {season}"),
                        url: "demo".into(),
                        description: "Un épisode local de démonstration, sans adresse de flux."
                            .into(),
                        ..Default::default()
                    })
                })
                .collect())));
        } else if let Some(src) = self.source.clone() {
            self.busy(
                "Chargement des épisodes…",
                task(move || Reply::Episodes(dock_core::episodes(&src, &i))),
            )
        }
    }
    pub fn rows(&self) -> usize {
        match self.desk.screen {
            Panel::Browse => self.matches.len(),
            Panel::Groups => self.desk.group_keys.len(),
            Panel::Versions => self.desk.versions.len(),
            Panel::Facets => self.desk.facet_rows.len(),
            Panel::Guide => self.schedule().len(),
            Panel::Lists | Panel::Assign | Panel::ChangeParent => self.library.lists.len(),
            Panel::Profiles | Panel::ChildPermissions => self.library.others.len(),
            Panel::Sources => self.sources.entries.len(),
            Panel::Shortcuts => self.desk.quick.len(),
            Panel::Hidden => self.desk.hidden_groups.len(),
            Panel::Folders => self.children().len(),
            _ => 0,
        }
    }
    pub fn page(&mut self, next: bool, tag: isize) {
        if self.desk.screen == Panel::Browse {
            return;
        }
        let len = self.rows();
        let slots = self.slots();
        let old = self.desk.extra_page;
        self.desk.extra_page = if next {
            (old + 1).min(len.saturating_sub(1) / slots)
        } else {
            old.saturating_sub(1)
        };
        if self.desk.extra_page != old {
            self.draw(tag)
        }
    }
    pub fn guide_request(&mut self) {
        self.desk.last_tag = self.focused_tag;
        if self.fresh_guide() || self.guide.resting(now()) {
            self.open_guide();
            return;
        }
        self.busy("Chargement du guide…", self.guide_task());
    }
    pub fn guide_task(&self) -> Receiver<Reply> {
        self.guide_task_for(self.selection)
    }
    pub fn guide_task_for(&self, id: usize) -> Receiver<Reply> {
        self.request_schedule(id, true)
    }
    /// Background rows must not download the full XMLTV document. The
    /// current channel gets that fallback once, after the provider's table.
    pub fn request_schedule(&self, id: usize, allow_xml: bool) -> Receiver<Reply> {
        let url = if allow_xml {
            self.guide_override
                .clone()
                .or_else(|| self.catalog.guide_url.clone())
        } else {
            None
        };
        let xtream = match self.source.as_ref() {
            Some(source @ Source::Xtream { .. }) if self.guide_override.is_none() => Some((
                source.clone(),
                self.source_id.clone(),
                self.catalog.clone(),
                self.library.schedule_access(),
            )),
            _ => None,
        };
        let english = language::english();
        task(move || {
            if let Some((source, source_id, catalog, access)) = xtream {
                let item = &catalog.items[id];
                let alternatives = access.schedule_variants(&source_id, &catalog.items, item);
                match dock_core::channel_programmes_or_variants(&source, item, &alternatives) {
                    Ok(rows) if !rows.is_empty() || !allow_xml => return Reply::Channel(rows),
                    Err(error) if !allow_xml || epg::asks_to_wait(&error) => {
                        return Reply::Guide(Err(error))
                    }
                    _ => {}
                }
            }
            Reply::Guide(
                url.ok_or_else(String::new)
                    .and_then(|u| dock_core::load_guide_language(&u, english)),
            )
        })
    }
    pub fn setup_guide(&mut self) {
        let selected = self.browse_active_match().unwrap_or(0);
        let first = self
            .matches
            .get(selected)
            .into_iter()
            .chain(self.matches.iter())
            .copied()
            .chain(0..self.catalog.items.len())
            .find(|&i| {
                self.catalog.items[i].kind == Kind::Live
                    && self
                        .library
                        .permits(&self.source_id, &self.catalog.items[i])
            });
        if let Some(id) = first {
            self.selection = id;
            self.replay = None;
            self.episode = None;
            self.guide_request()
        } else {
            self.notice("Aucune chaîne dans cette sélection.")
        }
    }
}
