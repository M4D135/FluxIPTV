//! Television navigation, per-profile settings and playback policy. No framework calls.
pub mod backup;
pub mod case_model;
pub mod catalog_cache;
pub mod catalog_cards;
pub use catalog_cards::{CatalogLook, CatalogPlan};
pub mod window;
pub use window::Window;
pub mod cinema_info;
pub mod dock_fan;
pub mod editions;
pub mod epg;
pub mod epg_cursor;
pub mod language;
pub mod live;
pub mod pcr;
pub mod quality;
pub mod selection_ink;
pub mod sleep;
pub mod slides;
pub mod track_memory;
pub mod transport;
pub mod transport_bar;
use dock_core::{sidebar::CategoryOrder, Catalog, Item, Kind};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

pub fn digest(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}
pub fn item_key(source_id: &str, i: &Item) -> String {
    digest(&format!("{source_id}/{}", i.id))
}
pub fn valid_name(raw: &str) -> Option<String> {
    let v = raw.trim();
    (!v.is_empty()
        && v.chars().count() <= 36
        && !v.chars().any(char::is_control)
        && !v.contains("://"))
    .then(|| v.into())
}

pub const DESTINATIONS: [isize; 6] = [11, 12, 13, 10, 14, 16];
pub const THEMES: [(&str, u32, u32, &str); 20] = [
    ("Verre", 0x112237, 0x68e4d3, ""),
    ("Couleurs", 0x152939, 0x67ccff, ""),
    ("Fumé", 0x171823, 0xd4e1f3, ""),
    ("Néon", 0x161330, 0xf488f8, ""),
    ("Sans fond", 0x101519, 0xe3f6fa, ""),
    ("Tactile", 0x21223d, 0xc0adff, ""),
    ("Galets", 0x162938, 0x85e2ec, ""),
    ("Givre", 0x10385e, 0xb6efff, ""),
    ("Gélule", 0x231e50, 0xced3ff, ""),
    ("Collines", 0x15312a, 0xbadd85, ""),
    ("Biseaux", 0x303743, 0xe5ecf1, ""),
    ("Huit couleurs", 0x152242, 0xffd770, ""),
    ("Quatre couleurs", 0x3c2144, 0xec96bf, ""),
    ("Bureau vert", 0x034542, 0x91f1c0, ""),
    ("Phosphore", 0x102918, 0x97ff86, ""),
    ("Néon 90", 0x180d38, 0x6eedff, "neon-90"),
    ("Verre nocturne", 0x121e3d, 0x7dcdff, "verre-nocturne"),
    ("Art déco", 0x261e28, 0xffde99, "art-deco"),
    ("Ambre", 0x412b20, 0xffce84, "ambre"),
    ("Céramique", 0x103740, 0xb4e4ee, "ceramique"),
];
pub fn normalized_order(saved: &[isize]) -> Vec<isize> {
    let mut order = vec![];
    for &entry in saved.iter().chain(DESTINATIONS.iter()) {
        if DESTINATIONS.contains(&entry) && !order.contains(&entry) {
            order.push(entry);
        }
    }
    order
}
#[derive(Default)]
pub struct Navigation {
    history: VecDeque<isize>,
    pub positions: HashMap<isize, Position>,
}
#[derive(Clone, Default)]
pub struct Position {
    pub query: String,
    pub group: Option<String>,
    pub filter: Option<String>,
    pub list: Option<usize>,
    pub first: usize,
    pub item: Option<usize>,
    pub tag: isize,
}
impl Navigation {
    pub fn visit(&mut self, tag: isize) {
        if tag == 9 {
            self.history.clear();
            return;
        }
        if self.history.back() != Some(&tag) {
            if self.history.len() >= 64 {
                self.history.pop_front();
            }
            self.history.push_back(tag);
        }
    }
    pub fn back(&mut self) -> isize {
        self.history.pop_back();
        self.history.back().copied().unwrap_or(9)
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Collection {
    pub name: String,
    pub parent: Option<usize>,
    pub ids: Vec<String>,
    pub icon: usize,
    pub pinned: bool,
}
impl Collection {
    pub fn toggle(&mut self, id: String) {
        if let Some(i) = self.ids.iter().position(|v| *v == id) {
            self.ids.remove(i);
        } else {
            self.ids.push(id)
        }
    }
}
#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CatalogOrder {
    #[default]
    Provider,
    Name,
    Recent,
    Year,
    Rating,
}
impl CatalogOrder {
    pub const ALL: [Self; 5] = [
        Self::Provider,
        Self::Name,
        Self::Recent,
        Self::Year,
        Self::Rating,
    ];
    pub fn title(self) -> &'static str {
        match self {
            Self::Provider => "Liste du fournisseur",
            Self::Name => "A à Z",
            Self::Recent => "Les plus récents",
            Self::Year => "Année de sortie",
            Self::Rating => "Mieux notés",
        }
    }
    fn year(item: &Item) -> Option<u16> {
        item.year.or_else(|| {
            item.title.split(['[', '(']).skip(1).find_map(|s| {
                let (bracketed, _) = s.split_once([']', ')'])?;
                dock_core::discovery::year(bracketed)
            })
        })
    }
    pub fn available(self, catalog: &Catalog, rows: &[usize]) -> bool {
        match self {
            Self::Recent => rows.iter().any(|&i| catalog.items[i].added_on.is_some()),
            Self::Year => rows
                .iter()
                .any(|&i| Self::year(&catalog.items[i]).is_some()),
            Self::Rating => rows
                .iter()
                .any(|&i| catalog.items[i].rating_milli.is_some()),
            _ => true,
        }
    }
    fn apply(self, catalog: &Catalog, rows: &mut [usize]) {
        use std::cmp::Reverse;
        let item = |i: usize| &catalog.items[i];
        match self {
            Self::Provider => (),
            Self::Name => rows.sort_by_cached_key(|&i| dock_core::discovery::fold(&item(i).title)),
            Self::Recent => rows.sort_by_key(|&i| Reverse(item(i).added_on)),
            Self::Year => rows.sort_by_cached_key(|&i| Reverse(Self::year(item(i)))),
            Self::Rating => rows.sort_by_key(|&i| Reverse(item(i).rating_milli)),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub theme: usize,
    pub backdrop: usize,
    pub edge: usize,
    pub loupe: usize,
    pub focus: usize,
    pub skin_scope: usize,
    pub order: Vec<isize>,
    pub custom_order: bool,
    pub autoplay: bool,
    pub remember: bool,
    pub preview: usize,
    pub preview_delay: usize,
    pub profile: usize,
    pub catalog_frequency: catalog_cache::Frequency,
    pub cache: u32,
    pub timeout: u32,
    pub stall: u32,
    pub retries: usize,
    pub hardware: bool,
    pub native_wait: bool,
    pub skip: u32,
    pub bitrate: u32,
    pub reconnect_live: bool,
    pub reconnect_vod: bool,
    pub display_match: bool,
    pub history: bool,
    pub back_direct: bool,
    pub alpha: bool,
    pub catalog_order: CatalogOrder,
    pub pointer: bool,
    pub pointer_size: usize,
    pub pointer_speed: usize,
    pub pointer_circle: bool,
    pub toggle_mouse: bool,
    pub show_recent: bool,
    pub hide_sidebar: bool,
    pub layout: usize,
    pub spacing: usize,
    pub look: CatalogLook,
    pub sleeve_names: bool,
    pub overscan: usize,
    pub play_key: usize,
    pub live_format: usize,
    pub unlimited_live: bool,
    pub captions: bool,
    pub audio: usize,
    pub subtitles: usize,
    pub color: usize,
    pub artwork: bool,
    pub shade: usize,
    pub expanded: bool,
    pub search_history: Vec<String>,
    pub custom_themes: BTreeMap<usize, usize>,
    pub custom_backdrops: BTreeMap<usize, usize>,
    pub slides: BTreeMap<usize, slides::Plan>,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            theme: 0,
            backdrop: 0,
            edge: 0,
            loupe: 2,
            focus: 1,
            skin_scope: 0,
            order: DESTINATIONS.to_vec(),
            custom_order: false,
            autoplay: true,
            remember: true,
            preview: 0,
            preview_delay: 0,
            profile: 1,
            catalog_frequency: Default::default(),
            cache: 1500,
            timeout: 20,
            stall: 20,
            retries: 2,
            hardware: true,
            native_wait: true,
            skip: 15,
            bitrate: 0,
            reconnect_live: true,
            reconnect_vod: true,
            display_match: true,
            history: true,
            back_direct: false,
            alpha: false,
            catalog_order: CatalogOrder::Provider,
            pointer: false,
            pointer_size: 1,
            pointer_speed: 1,
            pointer_circle: false,
            toggle_mouse: true,
            show_recent: true,
            hide_sidebar: false,
            layout: 0,
            spacing: 0,
            look: CatalogLook::default(),
            sleeve_names: false,
            overscan: 0,
            play_key: 0,
            live_format: 0,
            unlimited_live: false,
            captions: true,
            audio: 0,
            subtitles: 0,
            color: 0,
            artwork: true,
            shade: 0,
            expanded: false,
            search_history: vec![],
            custom_themes: Default::default(),
            custom_backdrops: Default::default(),
            slides: Default::default(),
        }
    }
}
impl Options {
    /// Reset only the presentation. Keep the profile, language, playback
    /// and network choices, history and the order and position of the Dock.
    pub fn reset_appearance(&mut self) {
        let defaults = Self::default();
        self.artwork = defaults.artwork;
        self.shade = defaults.shade;
        self.color = defaults.color;
        self.theme = defaults.theme;
        self.backdrop = defaults.backdrop;
        self.skin_scope = defaults.skin_scope;
        self.layout = defaults.layout;
        self.spacing = defaults.spacing;
        self.look = defaults.look;
        self.sleeve_names = defaults.sleeve_names;
        self.custom_themes.clear();
        self.custom_backdrops.clear();
        self.slides.clear();
    }
    pub fn ordering(&self) -> CatalogOrder {
        if self.alpha {
            CatalogOrder::Name
        } else {
            self.catalog_order
        }
    }
    pub fn effective_custom_order(&self) -> bool {
        self.custom_order || normalized_order(&self.order) != DESTINATIONS
    }
    pub fn dock_destinations(&self, home: bool, has_live: bool) -> Vec<isize> {
        let mut order = normalized_order(&self.order);
        if home && !self.effective_custom_order() {
            order = vec![12, 13, 11, 10, 14, 16];
        }
        if home && !has_live {
            order.retain(|&t| t != 11);
        }
        order
    }
    pub fn apply_dock_order(&mut self, visible: &[isize], original: &[isize]) -> bool {
        if visible == original {
            return false;
        }
        let mut next: Vec<isize> = visible
            .iter()
            .copied()
            .filter(|t| DESTINATIONS.contains(t))
            .collect();
        if next.len() < DESTINATIONS.len() {
            let previous = normalized_order(&self.order);
            for &missing in &previous {
                if !next.contains(&missing) {
                    let pos = previous
                        .iter()
                        .position(|&t| t == missing)
                        .unwrap_or(next.len())
                        .min(next.len());
                    next.insert(pos, missing);
                }
            }
        }
        self.order = normalized_order(&next);
        self.custom_order = true;
        true
    }
    pub fn reset_dock_order(&mut self) {
        self.order = DESTINATIONS.to_vec();
        self.custom_order = false;
    }
    pub fn preset(&mut self, n: usize) {
        self.profile = n % 3;
        (self.cache, self.timeout, self.stall, self.retries) =
            [(700, 12, 12, 1), (1500, 20, 20, 2), (5000, 40, 30, 3)][self.profile];
    }
    pub fn effective_cache(&self, cuts: &[i64], now: i64, live: bool) -> u32 {
        let ladder = if live {
            [1500, 3000, 5000, 8000]
        } else {
            [3000, 5000, 8000, 12000]
        };
        let step = cuts
            .iter()
            .filter(|t| **t <= now && **t >= now.saturating_sub(600))
            .count()
            / 2;
        let base = if live && self.cache == 1500 {
            3000
        } else {
            self.cache.clamp(250, 15000)
        };
        if step == 0 {
            return base;
        }
        let first = ladder.iter().position(|v| *v == base).unwrap_or_default();
        base.max(ladder[(first + step).min(3)])
    }
    pub fn preview_seconds(&self) -> u64 {
        [1, 3, 5, 10][self.preview_delay % 4]
    }
    pub fn preview_on(&self, hd: bool) -> bool {
        self.preview == 1 || self.preview == 0 && (!hd || self.profile != 0)
    }
}

#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Personal {
    pub data: dock_playback::Library,
    pub engine: usize,
    pub recent: Vec<String>,
    pub lists: Vec<Collection>,
    pub pinned: Vec<String>,
    pub allowed: BTreeSet<String>,
    pub child: bool,
    pub watched: BTreeSet<String>,
    pub hidden: BTreeSet<String>,
    pub hidden_items: BTreeSet<String>,
    pub settings: Options,
    pub tracks: BTreeMap<String, [String; 2]>,
    pub track_memory: track_memory::Memory,
    pub last_episode: BTreeMap<String, String>,
    pub episode_pins: BTreeMap<String, String>,
    pub episode_refs: BTreeMap<String, String>,
    pub group_filter: BTreeMap<String, String>,
    pub group_order: BTreeMap<String, CategoryOrder>,
    pub film_choices: BTreeSet<String>,
}
/// List links are indices in the saved profile. Move the link with its target.
pub fn remap_list(link: &mut Option<usize>, from: usize, to: usize) {
    if *link == Some(from) {
        *link = Some(to);
    } else if *link == Some(to) {
        *link = Some(from);
    }
}
impl Personal {
    pub fn permits(&self, source: &str, item: &Item) -> bool {
        if self
            .hidden
            .contains(&digest(&format!("{source}/{}", item.group)))
        {
            return false;
        }
        if !self.child && self.hidden_items.is_empty() {
            return true;
        }
        let id = item_key(source, item);
        !self.hidden_items.contains(&id) && (!self.child || self.allowed.contains(&id))
    }
    pub fn library_progress(&self, parent: &str) -> Option<f64> {
        let episode = self.last_episode.get(parent);
        let id = episode.map_or(parent, String::as_str);
        match self.data.history.get(id) {
            Some(m) if m.at > 0 && m.at < m.length => Some(m.at as f64 / m.length as f64),
            // Finishing an episode can queue the next one before it has a bookmark.
            None if episode.is_some() => Some(0.0),
            _ => None,
        }
    }

    pub fn record(&mut self, id: &str, position: f64, duration: f64, clock: u64) {
        if !self.settings.history {
            return;
        }
        self.recent.retain(|entry| entry != id);
        self.recent.insert(0, id.into());
        self.recent.truncate(100);
        self.data.record(
            id,
            (position * 1000.) as u64,
            (duration * 1000.) as u64,
            clock,
        );
        if duration > 10. && position > 0. && duration - position <= 5. {
            self.watched.insert(id.into());
        }
    }
    pub fn clear_history(&mut self) {
        self.recent.clear();
        self.data.history.clear();
        self.last_episode.clear();
        self.watched.clear();
        self.episode_refs
            .retain(|id, _| self.episode_pins.values().any(|e| e == id));
    }
    pub fn toggle_pin(&mut self, id: String) {
        if let Some(n) = self.pinned.iter().position(|v| *v == id) {
            self.pinned.remove(n);
        } else {
            self.pinned.push(id);
        }
    }
    pub fn list_depth(&self, mut index: Option<usize>) -> Option<usize> {
        let mut depth = 0;
        while let Some(i) = index {
            depth += 1;
            if depth > 4 {
                return None;
            }
            index = self.lists.get(i)?.parent;
        }
        Some(depth)
    }
    pub fn add_list(&mut self, raw: &str, parent: Option<usize>) -> Option<usize> {
        let name = valid_name(raw)?;
        if self.lists.len() >= 100
            || self.list_depth(parent)? >= 4
            || self
                .lists
                .iter()
                .any(|l| l.name.to_lowercase() == name.to_lowercase())
        {
            return None;
        }
        self.lists.push(Collection {
            name,
            parent,
            ..Default::default()
        });
        Some(self.lists.len() - 1)
    }
    pub fn move_list(&mut self, index: usize, parent: Option<usize>) -> bool {
        let Some(list) = self.lists.get_mut(index) else {
            return false;
        };
        let previous = std::mem::replace(&mut list.parent, parent);
        if (0..self.lists.len()).any(|i| self.list_depth(Some(i)).is_none()) {
            self.lists[index].parent = previous;
            return false;
        }
        true
    }
    pub fn list_neighbor(&self, index: usize, step: isize) -> Option<usize> {
        let parent = self.lists.get(index)?.parent;
        match step {
            -1 => (0..index).rev().find(|&i| self.lists[i].parent == parent),
            1 => (index + 1..self.lists.len()).find(|&i| self.lists[i].parent == parent),
            _ => None,
        }
    }
    pub fn reorder_list(&mut self, index: usize, step: isize) -> Option<usize> {
        let to = self.list_neighbor(index, step)?;
        self.lists.swap(index, to);
        for list in &mut self.lists {
            remap_list(&mut list.parent, index, to);
        }
        Some(to)
    }
    pub fn remove_list(&mut self, index: usize) {
        if index >= self.lists.len() {
            return;
        }
        let parent = self.lists.remove(index).parent;
        for l in &mut self.lists {
            if l.parent == Some(index) {
                l.parent = parent
            }
            if let Some(i) = l.parent.as_mut() {
                if *i > index {
                    *i -= 1
                }
            }
        }
    }
    pub fn tracks_key(&self, source: &str, item: &Item) -> String {
        if matches!(item.kind, Kind::Live | Kind::Series) {
            item_key(source, item)
        } else {
            digest(&format!("{source}/films"))
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    #[serde(flatten)]
    pub current: Personal,
    pub name: String,
    pub others: BTreeMap<String, Personal>,
}
impl Default for Library {
    fn default() -> Self {
        Self {
            current: Default::default(),
            name: "Principal".into(),
            others: Default::default(),
        }
    }
}
impl std::ops::Deref for Library {
    type Target = Personal;
    fn deref(&self) -> &Personal {
        &self.current
    }
}
impl std::ops::DerefMut for Library {
    fn deref_mut(&mut self) -> &mut Personal {
        &mut self.current
    }
}
impl Library {
    pub fn switch(&mut self, raw: &str, child: bool) -> bool {
        let Some(name) = valid_name(raw) else {
            return false;
        };
        if name == self.name {
            return true;
        }
        if self.others.len() >= 11 && !self.others.contains_key(&name) {
            return false;
        }
        let mut next = self.others.remove(&name).unwrap_or_else(|| Personal {
            child,
            ..Default::default()
        });
        std::mem::swap(&mut self.current, &mut next);
        self.others
            .insert(std::mem::replace(&mut self.name, name), next);
        true
    }
    pub fn from_json(json: &str) -> Option<Self> {
        let mut v = serde_json::from_str::<Self>(json).ok()?;
        if valid_name(&v.name).is_none() || v.others.len() > 11 || v.others.contains_key(&v.name) {
            return None;
        }
        for p in v.others.values_mut().chain(std::iter::once(&mut v.current)) {
            if p.lists.len() > 100
                || p.data.history.values().any(|b| b.at > b.length)
                || (0..p.lists.len()).any(|i| p.list_depth(Some(i)).is_none())
            {
                return None;
            }
            p.settings.order = normalized_order(&p.settings.order);
            if p.settings.order != DESTINATIONS {
                p.settings.custom_order = true;
            }
            p.engine %= 3;
        }
        Some(v)
    }
}

pub struct Query {
    pub scope: usize,
    pub tab: usize,
    pub source: String,
    pub text: String,
    pub group: Option<String>,
    pub facet: Option<String>,
    pub list: Option<usize>,
}
#[derive(Default)]
pub struct Index {
    pub keys: Vec<String>,
    pub editions: dock_core::versions::Versions,
    pub locales: Vec<&'static str>,
    pub kind_count: [usize; 4],
    pub home_titles: [Vec<usize>; 2],
    pub latest: Vec<usize>,
    pub home_live: Vec<usize>,
    pub lookup: HashMap<String, usize>,
}
impl Index {
    pub fn from_catalog(c: &Catalog, source: &str) -> Self {
        let keys: Vec<_> = c.items.iter().map(|i| item_key(source, i)).collect();
        let lookup = keys
            .iter()
            .enumerate()
            .map(|(i, k)| (k.clone(), i))
            .collect();
        let mut kind_count = [c.items.len(), 0, 0, 0];
        let mut home_titles = [Vec::new(), Vec::new()];
        for (index, i) in c.items.iter().enumerate() {
            match i.kind {
                Kind::Movie => home_titles[0].push(index),
                Kind::Series => home_titles[1].push(index),
                _ => {}
            }
            kind_count[match i.kind {
                Kind::Live => 1,
                Kind::Movie => 2,
                _ => 3,
            }] += 1
        }
        Self {
            keys,
            locales: dock_core::locale_index(c),
            editions: dock_core::versions::Versions::new(c),
            lookup,
            kind_count,
            home_titles,
            latest: dock_core::media::recent(c),
            home_live: c
                .items
                .iter()
                .enumerate()
                .filter_map(|(i, row)| (row.kind == Kind::Live).then_some(i))
                .collect(),
        }
    }
}
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SidebarCounts {
    pub all: usize,
    pub favorites: usize,
    pub continue_watching: usize,
}
pub struct Results {
    pub sidebar: SidebarCounts,
    pub matches: Vec<usize>,
    pub counts: [usize; 3],
    pub groups: Vec<(String, usize)>,
    pub facets: Vec<(&'static str, usize)>,
}
pub fn search(c: &Catalog, index: &Index, personal: &Personal, q: &Query) -> Results {
    let mut counts = [0usize; 3];
    let mut sidebar = SidebarCounts::default();
    let mut groups = BTreeMap::new();
    let mut facets = BTreeMap::new();
    let kind = match q.tab {
        1 => Some(Kind::Live),
        2 => Some(Kind::Movie),
        3 => Some(Kind::Series),
        _ => None,
    };
    let mut rows = c.search(&q.text, kind, None);
    let list = if let Some(n) = q.list {
        Some(personal.lists.get(n).map_or(&[][..], |l| l.ids.as_slice()))
    } else {
        match q.tab {
            5 | 6 => Some(personal.recent.as_slice()),
            8 => Some(personal.pinned.as_slice()),
            _ => None,
        }
    };
    let ranks: HashMap<_, _> = list
        .unwrap_or_default()
        .iter()
        .enumerate()
        .map(|(i, v)| (v, i))
        .collect();
    rows.retain(|&i| {
        let item = &c.items[i];
        let id = &index.keys[i];
        if personal.hidden_items.contains(id)
            || personal.child && !personal.allowed.contains(id)
            || !personal.hidden.is_empty() && !personal.permits(&q.source, item)
        {
            return false;
        }
        let keep = if q.list.is_some() {
            ranks.contains_key(id)
        } else {
            match q.tab {
                4 => personal.data.favorites.contains(id),
                5 | 8 => ranks.contains_key(id),
                6 => personal.data.resume(id) > 0 || personal.last_episode.contains_key(id),
                7 => personal.watched.contains(id),
                _ => true,
            }
        };
        if !keep {
            return false;
        }
        let k = match item.kind {
            Kind::Live => 0,
            Kind::Movie => 1,
            _ => 2,
        };
        counts[k] += 1;
        if q.scope > 0 && q.scope != k + 1 {
            return false;
        }
        let code = index.locales[i];
        if (1..=3).contains(&q.tab) {
            *facets.entry(code).or_insert(0) += 1;
        }
        if q.facet
            .as_deref()
            .is_some_and(|s| !editions::matches_filter(s, code))
        {
            return false;
        }
        // Match the catalogue side rail after source, parental and language
        // filtering but before a specific category narrows the poster grid.
        if (1..=3).contains(&q.tab) {
            sidebar.all += 1;
            sidebar.favorites += usize::from(personal.data.favorites.contains(id));
            if q.tab != 1 {
                sidebar.continue_watching += usize::from(
                    personal.data.resume(id) > 0 || personal.last_episode.contains_key(id),
                );
            }
        }
        if !item.group.is_empty() {
            *groups.entry(item.group.as_str()).or_insert(0) += 1;
        }
        q.group.as_ref().is_none_or(|v| item.group == *v)
    });
    let mut groups: Vec<(String, usize)> = groups.into_iter().map(|(s, n)| (s.into(), n)).collect();
    if let Some(order) = personal.group_order.get(&format!("{}-{}", q.source, q.tab)) {
        order.arrange(&mut groups, |row| &row.0);
    }
    let mut facets: Vec<_> = facets.into_iter().collect();
    facets.sort_by_key(|(code, _)| facet_name(code, q.tab == 1));
    if list.is_some() {
        rows.sort_by_key(|i| ranks.get(&index.keys[*i]).copied().unwrap_or(usize::MAX))
    } else {
        personal.settings.ordering().apply(c, &mut rows)
    }
    Results {
        sidebar,
        matches: rows,
        groups,
        facets,
        counts,
    }
}
impl Query {
    pub fn results(&self, c: &Catalog, p: &Personal) -> Vec<usize> {
        search(c, &Index::from_catalog(c, &self.source), p, self).matches
    }
}
pub fn facet(item: &Item) -> &'static str {
    if item.kind == Kind::Live {
        dock_core::country(item)
    } else {
        dock_core::language(item)
    }
}
pub fn facet_name(code: &str, live: bool) -> &str {
    match (live, language::english()) {
        (true, false) => dock_core::country_name(code),
        (false, false) => dock_core::language_name(code),
        (true, true) => dock_core::locale::country_name_en(code),
        (false, true) => dock_core::locale::language_name_en(code),
    }
}

/// Prefer the matching TS route when a RAW/HEVC channel's HLS manifest
/// can open without delivering any pictures. Respect manual settings.
pub fn live_preference(item: &Item, format: usize, engine: usize) -> usize {
    if format == 0
        && engine == 0
        && item.kind == Kind::Live
        && item.id.contains(":live:")
        && dock_core::discovery::fold(&item.title)
            .replace("h.265", "h265")
            .split(|c: char| !c.is_alphanumeric())
            .any(|token| matches!(token, "raw" | "hevc" | "h265" | "x265"))
    {
        return 2;
    }
    format
}

/// Keep authenticated provider links in memory. Change only a live endpoint's
/// container, never the host, signed query, or a non-Xtream route.
pub fn variants(item: &Item, metadata: &[String], preferred: usize) -> Vec<String> {
    let mut result = vec![];
    let mut add = |s: &str| {
        if (s == "demo"
            || url::Url::parse(s).is_ok_and(|v| {
                v.has_host()
                    && matches!(v.scheme(), "http" | "https")
                    && v.username().is_empty()
                    && v.password().is_none()
            }))
            && !result.iter().any(|v| v == s)
        {
            result.push(s.to_string())
        }
    };
    for s in metadata.iter().take(4) {
        add(s)
    }
    add(&item.url);
    if item.kind == Kind::Live && item.id.contains(":live:") {
        if let Ok(url) = url::Url::parse(&item.url) {
            let path = url.path();
            if let Some((stem, "ts" | "m3u8")) = path.rsplit_once('.') {
                if stem.contains("/live/")
                    && stem
                        .rsplit('/')
                        .next()
                        .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
                    && url.query().is_none()
                {
                    let prefix = &url[..url::Position::BeforePath];
                    for ext in ["m3u8", "ts"] {
                        add(&format!("{prefix}{stem}.{ext}"))
                    }
                }
            }
        }
        if let Some(ext) = ["", "m3u8", "ts"].get(preferred).filter(|s| !s.is_empty()) {
            result.sort_by_key(|s| !s.ends_with(ext));
        }
    }
    result
}
pub fn next_live(c: &Catalog, rows: &[usize], index: usize, step: isize) -> Option<usize> {
    let at = rows.iter().position(|id| *id == index)?;
    (1..=rows.len())
        .map(|n| {
            (at as isize + step.signum() * n as isize).rem_euclid(rows.len() as isize) as usize
        })
        .map(|n| rows[n])
        .find(|i| c.items.get(*i).is_some_and(|item| item.kind == Kind::Live))
}
pub fn episode_start(items: &[Item], index: usize, next: bool) -> Option<usize> {
    let season = &items.get(index)?.group;
    if next {
        return (index + 1..items.len()).find(|&n| items[n].group != *season);
    }
    let i = (0..index).rev().find(|&n| items[n].group != *season)?;
    items.iter().position(|v| v.group == items[i].group)
}
pub fn pages(text: &str, max: usize) -> Vec<String> {
    let mut out = vec![];
    let mut current = String::new();
    let mut count = 0;
    for word in text.split_whitespace() {
        let n = word.chars().count();
        if count + n + 1 > max && !current.is_empty() {
            out.push(std::mem::take(&mut current));
            count = 0
        }
        if !current.is_empty() {
            current.push(' ');
            count += 1;
        }
        current.push_str(word);
        count += n;
    }
    if !current.is_empty() {
        out.push(current)
    }
    out
}
#[cfg(test)]
#[path = "../tests/unit/model.rs"]
mod tests;

/// Alternate the two decoders first, then rotate the provider's containers.
/// A bounded queue prevents restarting a bad channel forever.
#[derive(Default)]
pub struct Routes {
    queue: VecDeque<(String, bool)>,
    playing: Option<String>,
    active_vlc: bool,
    software: bool,
}
impl Routes {
    /// In automatic live mode, try the other transport with its matching
    /// decoder before trying the unfavoured decoder on the same container.
    /// Only accept a pair already generated for this exact channel.
    pub fn live(urls: &[String], vlc: bool, retries: usize) -> Self {
        let [first, second] = urls else {
            return Self::new(urls, vlc, retries);
        };
        let (first_ext, second_ext) = if vlc {
            (".ts", ".m3u8")
        } else {
            (".m3u8", ".ts")
        };
        let Some(stem) = first.strip_suffix(first_ext) else {
            return Self::new(urls, vlc, retries);
        };
        if second.strip_suffix(second_ext) != Some(stem)
            || !stem.contains("/live/")
            || stem.contains(['?', '#'])
        {
            return Self::new(urls, vlc, retries);
        }
        let mut routes = Self::default();
        for n in 0..=retries.min(5) {
            let index = n % 2;
            routes
                .queue
                .push_back((urls[index].clone(), vlc ^ matches!(n % 4, 1 | 2)));
        }
        routes
    }

    pub fn new(urls: &[String], vlc: bool, retries: usize) -> Self {
        let mut queue = VecDeque::new();
        if !urls.is_empty() {
            for round in 0..=retries.min(5) {
                let url = &urls[(round / 2) % urls.len()];
                queue.push_back((url.clone(), vlc ^ (round % 2 == 1)));
            }
        }
        Self {
            queue,
            ..Default::default()
        }
    }
    pub fn pop(&mut self) -> Option<(String, bool)> {
        let (url, vlc) = self.queue.pop_front()?;
        self.playing = Some(url.clone());
        self.active_vlc = vlc && !self.software;
        Some((url, vlc))
    }
    pub fn prefer_playing(&self, addresses: &mut [String]) {
        if let Some(i) = addresses
            .iter()
            .position(|v| Some(v) == self.playing.as_ref())
        {
            addresses[..=i].rotate_right(1);
        }
    }
    pub fn retry_software(&mut self) -> bool {
        if !std::mem::take(&mut self.active_vlc) {
            return false;
        }
        if let Some(url) = self.playing.clone() {
            self.software = true;
            self.queue.push_front((url, true));
            return true;
        }
        false
    }
    pub fn software(&self) -> bool {
        self.software
    }
    pub fn more(&self) -> bool {
        !self.queue.is_empty()
    }
}

#[derive(Default)]
pub struct Stall {
    advanced: u64,
    latest: Option<(u64, f64)>,
}
impl Stall {
    pub fn frozen(&mut self, ms: u64, position: f64, paused: bool, timeout: u32) -> bool {
        let last = self.latest.replace((ms, position));
        if paused
            || last.is_none_or(|(t, p)| ms <= t || ms - t > 2000 || (p - position).abs() >= 0.03)
        {
            self.advanced = ms;
        }
        ms.saturating_sub(self.advanced) >= u64::from(timeout.clamp(5, 90)) * 1000
    }
}
pub fn track_language(code: &str) -> &str {
    let base = code.split(['-', '_']).next().unwrap_or("");
    match base {
        "fre" | "fra" => "fr",
        "eng" => "en",
        "deu" | "ger" => "de",
        "spa" => "es",
        "ita" => "it",
        "por" => "pt",
        "nld" | "dut" => "nl",
        "ara" => "ar",
        "jpn" => "ja",
        "off" => "off",
        s if s.len() == 2 && s.bytes().all(|c| c.is_ascii_lowercase()) => s,
        _ => "",
    }
}

/// Only the pre-migration keychain entry needs the former namespace. The
/// new namespace is Source::id and remains stable through password changes.
pub fn prior_namespace(source: &dock_core::Source) -> Option<String> {
    serde_json::to_string(source).ok().map(|s| digest(&s))
}
pub fn migrated_ids(
    old: &str,
    new: &str,
    items: &[Item],
    references: &BTreeSet<String>,
) -> HashMap<String, String> {
    let mut ids = HashMap::new();
    if old == new || references.is_empty() {
        return ids;
    }
    let mut add = |suffix: &str| {
        let key = digest(&format!("{old}/{suffix}"));
        if references.contains(&key) {
            ids.insert(key, digest(&format!("{new}/{suffix}")));
        }
    };
    add("films");
    let mut groups = BTreeSet::new();
    for i in items {
        add(&i.id);
        if !i.group.is_empty() && groups.insert(i.group.as_str()) {
            add(&i.group)
        }
    }
    ids
}
impl Library {
    pub fn references(&self) -> BTreeSet<String> {
        let mut ids = BTreeSet::new();
        for p in std::iter::once(&self.current).chain(self.others.values()) {
            ids.extend(
                p.data
                    .history
                    .keys()
                    .chain(p.data.favorites.iter())
                    .chain(&p.pinned)
                    .chain(&p.recent)
                    .chain(&p.allowed)
                    .chain(&p.hidden_items)
                    .chain(&p.hidden)
                    .chain(&p.film_choices)
                    .chain(&p.watched)
                    .chain(p.tracks.keys())
                    .chain(p.track_memory.keys())
                    .chain(p.episode_pins.keys())
                    .chain(p.episode_pins.values())
                    .chain(p.last_episode.keys())
                    .chain(p.last_episode.values())
                    .chain(p.lists.iter().flat_map(|l| &l.ids))
                    .cloned(),
            );
        }
        ids
    }
    pub fn migrate(&mut self, old: &str, new: &str, map: &HashMap<String, String>) -> bool {
        let change = |id: String| map.get(&id).cloned().unwrap_or(id);
        let change_set = |set: &mut BTreeSet<String>| {
            *set = std::mem::take(set).into_iter().map(change).collect();
        };
        let change_list = |values: &mut Vec<String>| {
            let mut seen = BTreeSet::new();
            *values = std::mem::take(values)
                .into_iter()
                .map(change)
                .filter(|v| seen.insert(v.clone()))
                .collect();
        };
        let mut changed = false;
        for p in std::iter::once(&mut self.current).chain(self.others.values_mut()) {
            for tab in 0..=8 {
                if let Some(code) = p.group_filter.remove(&format!("{old}-{tab}")) {
                    p.group_filter.entry(format!("{new}-{tab}")).or_insert(code);
                    changed = true
                }
                if let Some(order) = p.group_order.remove(&format!("{old}-{tab}")) {
                    p.group_order.entry(format!("{new}-{tab}")).or_insert(order);
                    changed = true
                }
            }
            if map.is_empty() {
                continue;
            }
            changed = true;
            change_set(&mut p.data.favorites);
            change_set(&mut p.watched);
            change_set(&mut p.allowed);
            change_set(&mut p.hidden_items);
            change_set(&mut p.hidden);
            change_set(&mut p.film_choices);
            change_list(&mut p.pinned);
            change_list(&mut p.recent);
            for l in &mut p.lists {
                change_list(&mut l.ids)
            }
            for (id, bookmark) in std::mem::take(&mut p.data.history) {
                let id = change(id);
                if p.data
                    .history
                    .get(&id)
                    .is_none_or(|b| b.seen <= bookmark.seen)
                {
                    p.data.history.insert(id, bookmark);
                }
            }
            p.track_memory.migrate(map);
            for (id, tracks) in std::mem::take(&mut p.tracks) {
                p.tracks.insert(change(id), tracks);
            }
            for (id, reference) in std::mem::take(&mut p.episode_refs) {
                p.episode_refs.insert(change(id), reference);
            }
            for list in [&mut p.last_episode, &mut p.episode_pins] {
                for (id, episode) in std::mem::take(list) {
                    list.insert(change(id), change(episode));
                }
            }
        }
        changed
    }
}

/// Move a single Dock destination to `to` while preserving the relative order of others.
pub fn move_dock_slot(order: &[isize], from: usize, to: usize) -> Vec<isize> {
    if order.is_empty() || from >= order.len() {
        return order.to_vec();
    }
    let mut out = order.to_vec();
    let item = out.remove(from);
    let target = to.min(out.len());
    out.insert(target, item);
    out
}

/// Play/Pause zone order: Grid (0) -> Dock (1) -> Top bar (3) -> Sidebar (2) -> Grid (0).
pub fn next_zone_index(current: usize, dock_first: bool, available: [bool; 4]) -> Option<usize> {
    let order = [3, 2, 0, 1];
    if dock_first {
        if available[1] {
            return Some(1);
        }
        if available[0] {
            return Some(0);
        }
    }
    let start = if dock_first {
        2
    } else {
        order.iter().position(|&z| z == current).unwrap_or(2)
    };
    for step in 1..4 {
        let z = order[(start + step) % 4];
        if available[z] {
            return Some(z);
        }
    }
    None
}

/// Absolute ranges keep the provider's order and tolerate missing seasons.
pub fn seasons(items: &[Item]) -> Vec<std::ops::Range<usize>> {
    let mut rows: Vec<std::ops::Range<usize>> = Vec::new();
    for (n, item) in items.iter().enumerate() {
        if n > 0 && item.group == items[n - 1].group {
            rows.last_mut().unwrap().end = n + 1;
        } else {
            rows.push(n..n + 1)
        }
    }
    rows
}
pub fn strip_first(focus: usize, start: usize, end: usize, visible: usize) -> usize {
    let n = visible.max(1);
    focus
        .saturating_sub(n / 2)
        .min(end.saturating_sub(n))
        .max(start)
}

/// Preserve the live selection's order and restrictions when browsing categories.
/// Group entries are indices into the same authorised list, including any pins.
#[derive(Default)]
pub struct Channels {
    pub all: Vec<usize>,
    groups: Vec<(String, Vec<usize>)>,
    pub group: usize,
    pub row: usize,
}
impl Channels {
    pub fn from(items: &[Item], allowed: Vec<usize>, playing: usize) -> Self {
        let mut groups = BTreeMap::new();
        for &id in &allowed {
            let title = items[id].group.trim();
            if !title.is_empty() {
                groups.entry(title).or_insert_with(Vec::new).push(id);
            }
        }
        let row = allowed
            .iter()
            .position(|&id| id == playing)
            .unwrap_or_default();
        Self {
            groups: groups.into_iter().map(|(k, v)| (k.to_owned(), v)).collect(),
            all: allowed,
            row,
            group: 0,
        }
    }
    pub fn title(&self) -> &str {
        self.group
            .checked_sub(1)
            .map_or("Toutes les chaînes", |n| self.groups[n].0.as_str())
    }
    pub fn ids(&self) -> &[usize] {
        self.group
            .checked_sub(1)
            .map_or(&self.all, |n| &self.groups[n].1)
    }
    pub fn locate(&mut self, playing: usize) {
        if let Some(position) = self.ids().iter().position(|&n| n == playing) {
            self.row = position
        } else {
            self.group = 0;
            self.row = self
                .all
                .iter()
                .position(|&n| n == playing)
                .unwrap_or_default()
        }
    }
    pub fn category(&mut self, delta: isize, playing: usize) {
        self.group =
            (self.group as isize + delta).rem_euclid(1 + self.groups.len() as isize) as usize;
        self.row = self
            .ids()
            .iter()
            .position(|&n| n == playing)
            .unwrap_or_default();
    }
}

// Legacy geometry regression tests. No rendering, preferences or entry point in the app.
#[cfg(test)]
pub const GLASS_TILE: f64 = 52.;
#[cfg(test)]
pub fn glass_magnification(distance: usize, loupe: usize, reduce_motion: bool, hd: bool) -> f64 {
    if reduce_motion {
        return 1.;
    }
    let amount = [0., 0.38, 0.72, 0.88, 1.][loupe % 5];
    let wave = [0.75, 0.42, 0.14]
        .get(distance)
        .copied()
        .unwrap_or_default();
    1. + wave * amount * if hd { 0.72 } else { 1. }
}

/// Longitudinal centre and scale of each tile. Quantities are relative to the
/// centre of the bar so the same layout works on all four edges.
#[cfg(test)]
pub fn glass_positions(
    count: usize,
    focused: Option<usize>,
    loupe: usize,
    reduce_motion: bool,
    hd: bool,
) -> (f64, Vec<(f64, f64)>) {
    let zoom = |distance| glass_magnification(distance, loupe, reduce_motion, hd);
    let extent = |focus: Option<usize>| {
        (0..count)
            .map(|i| zoom(focus.map_or(3, |f: usize| f.abs_diff(i))) * GLASS_TILE)
            .sum::<f64>()
    };
    let span = extent(Some(count / 2)) + (count + 1) as f64 * 11.;
    let spacing = (span - extent(focused)) / (count + 1) as f64;
    let mut pos = -span / 2.;
    let cells = (0..count)
        .map(|i| {
            let z = zoom(focused.map_or(3, |f| f.abs_diff(i)));
            pos += spacing + GLASS_TILE * z;
            (pos - GLASS_TILE * z * 0.5, z)
        })
        .collect();
    (span, cells)
}

#[cfg(test)]
#[path = "../../playback/vibe.rs"]
mod vibe_test;
