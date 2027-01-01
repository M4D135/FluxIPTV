use super::*;
use crate::art::{paint, Art, SCENES};
use crate::magnifier::Magnifier;
use egui::{Align2, Rect, Sense};
use personal::{Home, Person, Shelf};
use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;

// Start the magnifier on the resting plate. Only an already active
// pointer may travel into the room occupied by the enlarged icons.
fn pointer_zone(mut plate: Rect, edge: usize, growth: f32) -> Rect {
    if edge != 2 {
        plate.min.x -= growth;
    }
    if edge != 3 {
        plate.max.x += growth;
    }
    if edge != 1 {
        plate.min.y -= growth;
    }
    if edge != 0 {
        plate.max.y += growth;
    }
    plate
}

fn magnification(hero: bool, zoom: usize) -> f32 {
    1. + if hero { 0.36 } else { 0.42 } * [0., 1., 1.55, 2.1, 2.7][zoom.min(4)]
}

// Keep the pointer anchored on the resting strip. Only limit growth when a
// long strip would run off the screen, including the first and last cells.
fn fitted(m: &Magnifier, pointer: Option<f32>, room: f32) -> magnifier::Layout {
    let l = m.layout(pointer, 1.);
    let side = ((room - m.length()) / 2.).max(0.);
    let reach = (-l.leading).max(l.trailing);
    if reach > side {
        m.layout(pointer, side / reach)
    } else {
        l
    }
}

#[cfg(test)]
pub(crate) fn classic_slots(
    width: f32,
    icon: f32,
    count: usize,
    room: f32,
    zoom: usize,
    lens: Option<f32>,
) -> Vec<(f32, f32)> {
    let m = Magnifier::new(
        count,
        icon,
        width - icon,
        magnification(true, zoom),
        width * 2.2,
        &[],
        0.,
    );
    fitted(
        &m,
        lens.map(|v| icon / 2. + width * v),
        room - (width - icon),
    )
    .scales
    .into_iter()
    .map(|s| (width + icon * (s - 1.), s))
    .collect()
}
pub const NAMES: [&str; 11] = [
    "Bibliothèque",
    "Télévision",
    "Films",
    "Séries",
    "Recherche",
    "Favoris",
    "Réglages",
    "Guide TV",
    "À reprendre",
    "Historique",
    "Dossiers",
];
pub const ICON: [&str; 7] = [
    "home",
    "live",
    "movie",
    "series",
    "search",
    "favorites",
    "settings",
];
pub const SCENE: [&str; 10] = [
    "favoris-festival",
    "tv-1",
    "films-1",
    "series-2",
    "recherche-1",
    "recherche-2",
    "reglages-3",
    "tv-1",
    "films-1",
    "favoris-vinyles",
];
pub const THEMES: [&str; 20] = [
    "Verre",
    "Couleurs",
    "Fumé",
    "Néon",
    "Sans fond",
    "Tactile",
    "Galets",
    "Givre",
    "Gélule",
    "Collines",
    "Biseaux",
    "Huit couleurs",
    "Quatre couleurs",
    "Bureau vert",
    "Phosphore",
    "Néon 90",
    "Verre nocturne",
    "Art déco",
    "Verre ambré",
    "Bleu céramique",
];
pub const PACKS: [&str; 5] = [
    "neon-90",
    "verre-nocturne",
    "art-deco",
    "ambre",
    "ceramique",
];
const PALETTE: [[u8; 3]; 20] = [
    [99, 230, 202],
    [120, 192, 255],
    [195, 203, 220],
    [130, 249, 245],
    [227, 236, 255],
    [251, 139, 145],
    [247, 190, 115],
    [166, 219, 238],
    [98, 173, 252],
    [140, 233, 128],
    [244, 190, 126],
    [245, 119, 99],
    [196, 222, 140],
    [133, 217, 163],
    [102, 253, 141],
    [255, 109, 227],
    [156, 166, 255],
    [255, 211, 137],
    [255, 170, 77],
    [196, 226, 250],
];
static EN: LazyLock<HashMap<String, String>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../assets/en.json")).unwrap_or_default());
#[derive(Default, Clone)]
pub struct Place {
    space: usize,
    group: String,
    grouping: grouping::By,
    query: String,
    locale: BTreeSet<String>,
    cursor: usize,
    shelf: Option<usize>,
    tab: usize,
}
#[derive(Default)]
pub struct Desk {
    pub home: Home,
    pub rail: quick::Rail,
    pub shelf_edit: Option<(usize, String)>,
    pub favorite_kind: usize,
    pub make_favorite: Option<usize>,
    pub map: bool,
    pub diagnosis: String,
    pub full_description: bool,
    pub home_focus: Option<usize>,
    pub resume_tiles:usize,
    pub resume_progress:[f32;4],
    pub counts: [usize; 4],
    pub featured: [Vec<usize>; 6],
    pub featured_groups: [Vec<(usize, String)>; 6],
    pub channel_lines: usize,
    pub home_rows: [Vec<usize>; 4],
    pub columns: usize,
    pub scope: usize,
    pub search_focus: bool,
    pub folded: bool,
    pub zone: usize,
    pub target: Option<catalog_keys::Target>,
    pub category: usize,
    pub last_pointer: Option<egui::Pos2>,
    pub hovered_dock: Option<(usize, usize)>,
    pub catalog_bounds: Option<Rect>,
    pub lens_preview: Option<f32>,
    pub person: Person,
    pub art: Art,
    pub space: usize,
    pub settings: usize,
    pub shelf: Option<usize>,
    pub locale: BTreeSet<String>,
    pub codes: Vec<&'static str>,
    pub search_group: String,
    pub cursor: usize,
    pub jump: bool,
    pub locations: Vec<Place>,
    pub saved: BTreeMap<usize, Place>,
    pub focus: usize,
    pub bar: bool,
    pub remember: bool,
    pub name: String,
    pub store: Pending<()>,
    pub secret: String,
    pub unlock: Option<String>,
    pub draft: String,
    pub automatic: String,
    pub group_name: String,
    pub rename: String,
    pub manage: Option<usize>,
    pub edit_title: String,
    pub new_list: String,
    pub transfer: transfer::Panel,
    pub pending_delete: Option<String>,
    pub guide_search: String,
    pub guide_url: String,
    pub channel_bar: bool,
    pub dial: player_ui::Dial,
    pub channels: player_ui::Channels,
    pub muted: Option<u32>,
    pub stay: Option<Instant>,
    pub pointer: Option<egui::Pos2>,
    pub zap_cursor: usize,
    pub preview_path: Option<PathBuf>,
    pub preview_sent: bool,
    pub preview_waiting_wall: bool,
    pub preview_started: Option<Instant>,
    pub preview_space: usize,
    pub preview_detail: bool,
    pub sleeve: case::Inspector,
    pub wall_selection: Option<(usize, usize, Instant)>,
    pub subset: [usize; 3],
    pub preview_play: bool,
    pub flyout: usize,
    pub transport_focus: Option<usize>,
    pub show_channel: bool,
    pub dock_rect: Option<Rect>,
    pub keys: bool,
    pub updating: Option<String>,
    pub key_since: Option<Instant>,
    pub transient: bool,
    pub failures: u32,
    pub blocked: Option<Instant>,
    pub changed: bool,
    pub rescue: bool,
    pub filtered_groups: Vec<grouping::Row>,
    pub organizing: bool,
    pub catalog_totals: [BTreeMap<&'static str, usize>; 3],
    pub totals: Vec<(&'static str, usize)>,
    pub drag: Option<usize>,
    pub playing_group: Vec<usize>,
    pub recent: Vec<usize>,
    pub by_id: HashMap<String, usize>,
}
impl Desk {
    pub fn locale_slot(&self) -> Option<usize> {
        match self.space {
            1 | 7 => Some(0), // Television and the programme guide
            2 | 3 => Some(self.space - 1),
            _ => None,
        }
    }

    pub fn preferences(&self, slot: usize) -> Option<&grouping::Preferences> {
        self.person
            .catalog_preferences
            .get(&self.person.active_source)
            .map(|p| &p[slot])
    }

    pub fn edit_preferences(&mut self, edit: impl FnOnce(&mut grouping::Preferences)) {
        let Some(slot) = self.locale_slot() else {
            return;
        };
        let source = &self.person.active_source;
        if source.is_empty() {
            return;
        }
        let saved = &mut self.person.catalog_preferences;
        let prefs = saved.entry(source.clone()).or_default();
        edit(&mut prefs[slot]);
        if prefs.iter().all(grouping::Preferences::empty) {
            saved.remove(source);
        }
        self.changed = true;
    }

    pub fn remember_locale(&mut self) {
        let selected = self.locale.clone();
        self.edit_preferences(|prefs| prefs.locales = selected);
    }

    // Only offer codes still available to this profile. A temporary outage
    // must not erase the stored selection, or leave an empty catalogue.
    pub fn catalog_locale(&self, slot: usize) -> BTreeSet<String> {
        self.preferences(slot)
            .into_iter()
            .flat_map(|p| &p.locales)
            .filter(|code| self.catalog_totals[slot].contains_key(code.as_str()))
            .cloned()
            .collect()
    }

    pub fn t<'a>(&self, s: &'a str) -> &'a str {
        translated(self.home.english, s)
    }
    pub fn accent(&self) -> Color {
        let col = self.home.accents.get(&self.space).unwrap_or(
            &PALETTE[if self.home.theme_target == 1 {
                0
            } else {
                self.theme()
            }],
        );
        Color::from_rgb(col[0], col[1], col[2])
    }
    pub fn theme(&self) -> usize {
        self.home
            .themes
            .get(&self.space)
            .copied()
            .unwrap_or(self.home.theme)
            .min(THEMES.len() - 1)
    }
    pub fn index(&mut self, c: &Catalog) {
        self.codes = dock_core::locale_index(c);
        self.by_id = c
            .items
            .iter()
            .enumerate()
            .map(|(i, it)| (it.id.clone(), i))
            .collect();
        self.saved.clear();
        self.locations.clear();
        self.cursor = 0;
        self.shelf = None;
        self.locale.clear();
        self.recent.clear();
        self.home_index(c);
        self.art = Art::default();
    }
    pub fn library(&mut self, l: &Library) {
        let mut ids: Vec<_> = l
            .history
            .iter()
            .filter_map(|(id, b)| {
                self.by_id
                    .get(id.split_once(":episode:").map_or(id.as_str(), |(s, _)| s))
                    .map(|i| (b.seen, *i))
            })
            .collect();
        ids.sort_unstable_by_key(|&(t, _)| std::cmp::Reverse(t));
        let mut distinct = BTreeSet::new();
        self.recent = ids
            .into_iter()
            .filter(|(_, i)| distinct.insert(*i))
            .map(|(_, i)| i)
            .take(16)
            .collect();
    }
    pub fn swap_shelves(&mut self, a: usize, b: usize) {
        self.person.shelves.swap(a, b);
        let remap = |i: &mut usize| {
            if *i == a {
                *i = b;
            } else if *i == b {
                *i = a;
            }
        };
        for place in self.locations.iter_mut().chain(self.saved.values_mut()) {
            if let Some(i) = &mut place.shelf {
                remap(i);
            }
        }
        if let Some(i) = &mut self.shelf {
            remap(i);
        }
        if let Some((i, _)) = &mut self.shelf_edit {
            remap(i);
        }
        self.rail.close();
        self.changed = true;
    }

    pub fn new_shelf(
        &mut self,
        title: &str,
        dock: bool,
        query: &str,
        parent: String,
    ) -> Result<usize, String> {
        let name = title.trim();
        if name.is_empty()
            || name.chars().count() > 60
            || name.contains("://")
            || self.person.shelves.iter().any(|s| s.title == name)
        {
            return Err("Choisissez un nom de liste distinct de 1 à 60 caractères.".into());
        }
        if !self.person.valid_parent(name, &parent) {
            return Err("Choisissez un parent valide, jusqu’à quatre niveaux.".into());
        }
        let n = self.person.shelves.len();
        self.person.shelves.push(Shelf {
            title: name.into(),
            dock,
            parent,
            query: query.into(),
            watched: if query.is_empty() {
                String::new()
            } else {
                "any".into()
            },
            kind: if query.is_empty() {
                String::new()
            } else {
                "movie".into()
            },
            order: if query.is_empty() {
                String::new()
            } else {
                "provider".into()
            },
            ..Default::default()
        });
        Ok(n)
    }
}
impl Dock {
    pub fn place(&self) -> Place {
        Place {
            space: self.desk.space,
            group: self.group.clone(),
            grouping: self.desk.home.grouping.for_space(self.desk.space),
            query: self.query.clone(),
            locale: self.desk.locale.clone(),
            cursor: self.desk.cursor,
            shelf: self.desk.shelf,
            tab: self.tab,
        }
    }
    pub fn enter(&mut self, mut loc: Place) {
        self.epg.close_panel();
        self.epg.expanded = false;
        if loc.space != 6 {
            self.tmdb_input.clear();
            self.tmdb_status.clear();
        }
        self.dismiss_details();
        self.resume = None;
        self.desk.manage = None;
        self.loading_form = false;
        self.desk.map = false;
        self.desk.rail.close();
        self.desk.home_focus = None;
        self.desk.target = None;
        self.desk.search_focus = false;
        self.desk.zone = 0;
        if let Some(index) = self.desk.home.order.iter().position(|&s| s == loc.space) {
            self.desk.focus = index;
        }
        self.desk.scope = 0;
        self.desk.space = loc.space;
        // History may predate a new choice in this room or in the guide.
        self.desk.organizing = false;
        if let Some(slot) = self.desk.locale_slot() {
            let codes = self.desk.catalog_locale(slot);
            if codes != loc.locale {
                loc.locale = codes;
                loc.group.clear();
                loc.cursor = 0;
            }
        }
        if loc.space == 5 && loc.shelf.is_none() && self.desk.favorite_kind == 0 {
            self.desk.favorite_kind = 1;
        }
        self.desk.locale = loc.locale;
        self.tab = loc.tab;
        self.desk.shelf = loc.shelf;
        self.group = if loc.grouping == self.desk.home.grouping.for_space(loc.space) {
            loc.group
        } else {
            String::new()
        };
        if matches!(loc.space, 1..=3 | 7) {
            self.sort = self.desk.home.title_order == 4;
            self.priority = if self.sort {
                0
            } else {
                self.desk.home.title_order.min(3)
            };
        }
        self.query = loc.query;
        self.desk.search_group.clear();
        self.desk.bar = loc.space == 0;
        self.filter();
        self.desk.cursor = loc.cursor.min(self.results.len().saturating_sub(1));
        self.desk.jump = true;
        if !self.desk.person.child && self.source.is_none() && loc.space != 0 && loc.space != 6 {
            self.loading_form = true;
        }
    }
    fn activate_slot(&mut self, slot:usize){
        if slot==10 {
            self.desk.settings=4;
            self.go(6);
        }else{self.go(slot)}
    }
    pub fn go(&mut self, space: usize) {
        let current = self.place();
        self.desk.saved.insert(current.space, current.clone());
        if self.desk.space == 7 && space == 1 {
            if self.desk.locations.last().is_some_and(|l| l.space == 1) {
                self.desk.locations.pop();
            }
            let mut loc = self.place();
            loc.space = 1;
            self.desk.guide_search.clear();
            self.epg.search = false;
            self.enter(loc);
            return;
        }
        if self.desk.space != space && self.desk.space != 0 {
            self.desk.locations.push(current);
            if self.desk.locations.len() > 32 {
                self.desk.locations.remove(0);
            }
        }
        if space == 0 {
            self.desk.focus=0;
            self.desk.locations.clear()
        }
        let tab = match space {
            1..=3 => space,
            5 => 4,
            7 => 1,
            8 => 5,
            _ => 0,
        };
        if space == 7 && self.desk.space == 1 {
            let mut loc = self.place();
            loc.space = 7;
            self.epg.selected = None;
            self.epg.start = None;
            self.enter(loc);
            return;
        }
        let loc = self.desk.saved.get(&space).cloned().unwrap_or(Place {
            space,
            tab,
            ..Default::default()
        });
        self.enter(loc);
    }
    pub fn back(&mut self) {
        if self.desk.manage.take().is_some() {
            return;
        }
        if self.selected.is_some() {
            self.dismiss_details();
            return;
        }
        if self.loading_form {
            self.loading_form = false;
            self.import = None;
            self.draft = Default::default();
            self.desk.name.clear();
            self.desk.remember = false;
            self.notice.clear();
            self.desk.updating = None;
            if self.source.is_none() && self.desk.space != 6 {
                self.go(0)
            }
            return;
        }
        if self.desk.space == 0 {
            return;
        }
        if self.desk.space == 7 && self.epg.expanded {
            self.epg.expanded = false;
            return;
        }
        if self.desk.space == 7 && self.desk.locations.last().is_some_and(|p| p.space == 1) {
            self.go(1);
            self.desk.zone = 2;
            self.desk.category = 0;
            return;
        }
        if self.desk.keys && self.desk.home.back_mode == 3 && matches!(self.desk.space, 1..=3)
            && !self.desk.map && self.desk.target != Some(catalog_keys::Target::Back) {
            self.target(catalog_keys::Target::Back);
            return;
        }
        if !self.desk.map && !self.desk.bar && !self.desk.home.hide_bar {
            if self.desk.home.back_mode == 2 {
                self.desk.map = true;
                return;
            }
            if self.desk.home.back_mode == 0 {
                self.desk.bar = true;
                self.desk.zone = 1;
                return;
            }
        }
        self.desk.map = false;
        let dest = self.desk.locations.pop().unwrap_or_default();
        self.enter(dest);
    }
    pub fn open_shelf(&mut self, n: usize) {
        self.go(5);
        self.desk.shelf = Some(n);
        self.desk.favorite_kind =
            self.desk
                .person
                .shelves
                .get(n)
                .map_or(0, |s| match s.kind.as_str() {
                    "live" => 1,
                    "movie" => 2,
                    "series" => 3,
                    _ => 0,
                });
        self.group.clear();
        self.query.clear();
        self.desk.locale.clear();
        self.filter();
    }
    pub fn show_title(&mut self, ctx: &Context, i: usize) {
        if !self
            .catalog
            .items
            .get(i)
            .is_some_and(|it| self.desk.person.permits(it))
        {
            return;
        }
        if self.catalog.items[i].kind == Kind::Live {
            self.playing_episode = None;
            self.play(ctx, self.catalog.items[i].clone())
        } else {
            self.select(ctx, i);
            if self.catalog.items[i].kind == Kind::Series && (self.tab == 5 || self.desk.scope == 2)
            {
                if let Some(id) =
                    history::History::from(&self.lib).progress(&self.catalog.items[i].id)
                {
                    self.series.target = Some((id.into(), false));
                }
            }
        }
    }
    pub fn wallpaper(&mut self, ctx: &Context) {
        self.desk.preview_waiting_wall = false;
        self.desk.art.wall.visible = false;
        self.desk.art.poll(ctx);
        let space = if self.desk.space == 7 {
            1
        } else {
            self.desk.space
        };
        let region = ctx.screen_rect();
        let p = ctx.layer_painter(egui::LayerId::background());
        p.rect_filled(region, 0, INK);
        let section = if space == 0 && self.desk.rail.open() {
            0
        } else if space == 0 {
            self.desk.slots().get(self.desk.focus)
                .copied()
                .map(|n| if n==10 || n==0 {1}else{n}).unwrap_or(1)
        } else {
            space
        };
        let pick = self
            .cycle
            .picture(ctx, &self.desk.home, space, section, self.desk.person.still);
        if self.desk.person.contrast {
            return;
        }
        if pick == 1 {
            let idx = self
                .desk
                .home
                .environments
                .get(&section)
                .copied()
                .unwrap_or_default();
            let [r, g, b] = settings::PALETTES
                .get(idx)
                .unwrap_or(&settings::PALETTES[0])
                .1;
            chrome::gradient(&p, region, Color::from_rgb(r, g, b), INK, false);
            return;
        }
        let selected = self
            .results
            .get(self.desk.cursor)
            .copied()
            .and_then(|i| self.catalog.items.get(i));
        let demo = selected.and_then(|it| {
            if it.id == "demo-series" {
                Some(2)
            } else {
                it.id
                    .strip_prefix("demo-movie-")?
                    .parse::<usize>()
                    .ok()
                    .filter(|v| *v < 4 || (it.logo.is_empty() && !self.desk.locale.is_empty()))
            }
        });
        let title_wall = matches!(space, 2 | 3) && pick == 0 && !self.desk.home.hide_artwork;
        let expanded_guide = self.desk.space == 7 && self.epg.expanded;
        let mut key = if expanded_guide && pick == 0 {
            "films-1".to_string()
        } else if pick >= 2 {
            SCENES[(pick - 2) % SCENES.len()].0.to_string()
        } else {
            SCENE[section.min(9)].to_string()
        };
        let mut has_art = false;
        if let (true, Some(it), Some(&id)) =
            (title_wall, selected, self.results.get(self.desk.cursor))
        {
            if let Some(n) = demo {
                key = format!("demo-landscape-{}", n % 3);
                has_art = true;
            } else if !it.logo.is_empty() {
                let since = match self.desk.wall_selection {
                    Some((year, index, at)) if year == self.year as usize && index == id => at,
                    _ => {
                        let at = Instant::now();
                        self.desk.wall_selection = Some((self.year as usize, id, at));
                        at
                    }
                };
                if let Some(left) = Duration::from_millis(380).checked_sub(since.elapsed()) {
                    ctx.request_repaint_after(left);
                } else if self.desk.art.get(ctx, &it.logo).is_some() {
                    key = it.logo.clone();
                    has_art = true;
                }
            }
        } else {
            self.desk.wall_selection = None;
        }
        let texture = self.desk.art.get(ctx, &key);
        // A 4K scene can take longer than the snapshot delay to decode. Signal
        // only a requested settings picture, never a solid or high-contrast wall.
        self.desk.preview_waiting_wall =
            space == 6 && self.desk.preview_path.is_some() && texture.is_none();
        if let Some(t) = texture {
            let viewport = region;
            if has_art && self.selected.is_none() {
                if let Some(wall) = self.desk.art.backdrop(ctx, &key, self.desk.home.shade) {
                    paint(&p, region, wall, true);
                }
                return;
            }
            paint(&p, viewport, t, true);
            if !has_art {
                self.cycle.fade(ctx, &mut self.desk.art, &p, viewport);
            }
            if space == 0 {
                let left = Rect::from_min_max(region.min, region.center_bottom());
                let right = Rect::from_min_max(region.center_top(), region.max);
                chrome::gradient(
                    &p,
                    left,
                    Color::from_black_alpha(168),
                    Color::from_black_alpha(87),
                    true,
                );
                chrome::gradient(
                    &p,
                    right,
                    Color::from_black_alpha(87),
                    Color::from_black_alpha(26),
                    true,
                );
                // The header and the footer have their own fades. The shelf itself
                // already carries the horizontal title gradient.
                chrome::shade(
                    &p,
                    region,
                    false,
                    &[(0., 103), (0.14, 9), (0.66, 17), (1., 96)],
                );
            } else if has_art {
                p.rect_filled(
                    region,
                    0,
                    Color::from_black_alpha(if demo.is_some() { 46 } else { 98 }),
                );
            } else {
                p.rect_filled(
                    region,
                    0,
                    Color::from_black_alpha(if expanded_guide {
                        138
                    } else if space == 1 {
                        32
                    } else if space == 5 {
                        6
                    } else if space == 6 {
                        22
                    } else {
                        122
                    }),
                );
            }
            let mut bottom = region;
            bottom.min.y = region.bottom() - region.height() * 0.33;
            chrome::gradient(
                &p,
                bottom,
                Color::TRANSPARENT,
                Color::from_black_alpha(match space {
                    0 => 28,
                    6 => 64,
                    _ => 91,
                }),
                false,
            );
        }
    }
    pub fn shortcuts(&mut self, ctx: &Context) {
        if self.epg.panel_open() {
            return;
        }
        if self.desk.rail.open() {
            return;
        }
        if ctx.input(|i| !i.keys_down.is_empty() || i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed:true,.. }))) {
            self.desk.keys = true
        }
        if ctx.input(|i| i.pointer.delta() != Vec2::ZERO) {
            self.desk.keys = false;
            if self.desk.target.take().is_some() {
                self.desk.zone = 0;
            }
        }
        let esc = ctx.input(|i| i.key_down(Key::Escape));
        if !esc {
            self.desk.key_since = None;
        }
        if self.desk.manage.is_some() || self.resume.is_some() || self.desk.unlock.is_some() {
            return;
        }
        if esc
            && self
                .desk
                .key_since
                .get_or_insert_with(Instant::now)
                .elapsed()
                .as_millis()
                > 650
        {
            self.go(0);
            return;
        }
        if esc {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if !ctx.wants_keyboard_input() {
            if ctx.input(|i| i.key_pressed(Key::Home)) {
                self.go(0);
                return;
            }
            if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::F)) {
                if ctx.input(|i| i.modifiers.shift) {
                    self.full = !self.full;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.full));
                } else {
                    if self.desk.space == 7 {
                        self.epg.open_search();
                        return;
                    }
                    self.go(4);
                    self.desk.search_focus = true;
                    self.desk.bar = false;
                }
                return;
            }
            if ctx.input(|i| i.key_pressed(Key::O)) {
                let title = self.selected.or_else(|| {
                    if self.desk.space == 0 {
                        self.desk.home_focus
                    } else {
                        self.results.get(self.desk.cursor).copied()
                    }
                });
                if let Some(i) = title.filter(|&i| {
                    self.catalog
                        .items
                        .get(i)
                        .is_some_and(|it| self.desk.person.permits(it))
                }) {
                    self.organise(i);
                }
                return;
            }
        }
        if self.selected.is_some() {
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape) && !i.key_down(Key::Enter)) {
            self.back();
            return;
        }
        if self.loading_form {
            return;
        }
        if self.desk.map {
            for (k, z) in [
                (Key::ArrowRight, 0),
                (Key::ArrowDown, 1),
                (Key::ArrowLeft, 2),
                (Key::ArrowUp, 3),
                (Key::Enter, 0),
            ] {
                if ctx.input(|i| i.key_pressed(k)) {
                    self.desk.map = false;
                    self.set_zone(ctx, z);
                    return;
                }
            }
            return;
        }
        if ctx.input_mut(|i| {
            i.consume_key(egui::Modifiers::NONE, Key::Tab)
                || i.consume_key(egui::Modifiers::SHIFT, Key::Tab)
        }) && matches!(self.desk.space, 1..=5 | 8 | 9)
        {
            let next = if ctx.input(|i| i.modifiers.shift) {
                3
            } else {
                1
            };
            self.set_zone(ctx, (self.desk.zone + next) % 4);
            return;
        }
        if ctx.input(|i| i.modifiers.command) {
            for (k, z) in [
                (Key::ArrowRight, 0),
                (Key::ArrowDown, 1),
                (Key::ArrowLeft, 2),
                (Key::ArrowUp, 3),
            ] {
                if ctx.input(|i| i.key_pressed(k)) {
                    self.set_zone(ctx, z);
                    return;
                }
            }
        }
        if ctx.wants_keyboard_input() {
            return;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Tab)) {
            self.desk.bar = !self.desk.bar;
            return;
        }
        let (x, y, activate) = ctx.input(|i| {
            (
                i.key_pressed(Key::ArrowRight) as isize - i.key_pressed(Key::ArrowLeft) as isize,
                i.key_pressed(Key::ArrowDown) as isize - i.key_pressed(Key::ArrowUp) as isize,
                i.key_pressed(Key::Enter) || i.key_pressed(Key::Space),
            )
        });
        if self.catalogue_key(ctx, x, y, activate) {
            return;
        }
        if self.desk.zone == 2 && !self.desk.bar {
            if x != 0 {
                self.set_zone(ctx, if x < 0 { 1 } else { 0 });
                return;
            }
            let query = self.desk.search_group.to_lowercase();
            let visible: Vec<_> = self
                .desk
                .filtered_groups
                .iter()
                .enumerate()
                .filter(|(_, r)| r.matches(&query))
                .collect();
            let from = visible
                .iter()
                .position(|(i, _)| i + 1 == self.desk.category)
                .map_or(0, |i| i + 1);
            let dest = (from as isize + y).rem_euclid(visible.len() as isize + 1) as usize;
            let selected = visible.get(dest.wrapping_sub(1));
            self.desk.category = selected.map_or(0, |(i, _)| i + 1);
            if activate {
                self.group = selected.map(|(_, r)| r.key.clone()).unwrap_or_default();
                self.filter();
                self.set_zone(ctx, 0);
            }
            return;
        }
        if self.desk.space == 7 && !self.desk.bar {
            return;
        }
        if self.desk.space == 0 && !self.desk.bar {
            let dest = self.desk.slots().get(self.desk.focus)
                .copied()
                .unwrap_or(1);
            if let Some(row) = self.desk.featured.get(dest).filter(|a| !a.is_empty()) {
                let n = row
                    .iter()
                    .position(|v| Some(*v) == self.desk.home_focus)
                    .unwrap_or_default();
                let lines = if dest == 1 {
                    self.desk.channel_lines.max(1)
                } else {
                    1
                };
                let fresh = !ctx.input(|i| {
                    i.events.iter().any(|e| {
                        matches!(
                            e,
                            egui::Event::Key {
                                key: Key::ArrowLeft | Key::ArrowRight,
                                repeat: true,
                                ..
                            }
                        )
                    })
                });
                let next=if dest==0 {home::library_step(n,row.len(),self.desk.resume_tiles,x,y,fresh)}else{home::step(n,row.len(),lines,x,y,fresh)};
                let Some(index) = next else {
                    self.desk.bar = true;
                    self.desk.home_focus = None;
                    return;
                };
                self.desk.home_focus = Some(row[index]);
                if activate {
                    self.show_title(ctx, row[index]);
                }
                return;
            }
        }
        if self.desk.bar || self.desk.space == 0 {
            let len = self.desk.slots().len() + self.desk.rail.visible.len();
            if len == 0 {
                return;
            }
            if self.desk.space == 0 && y < 0 {
                if let Some(first) = self.desk.slots().get(self.desk.focus)
                    .and_then(|&dest| self.desk.featured.get(dest))
                    .and_then(|r| r.first())
                {
                    self.desk.home_focus = Some(*first);
                    self.desk.bar = false;
                }
                return;
            }
            self.desk.focus = (self.desk.focus as isize + x + y).rem_euclid(len as isize) as usize;
            if activate {
                if let Some(&v) = self.desk.slots().get(self.desk.focus) {
                    self.activate_slot(v)
                } else {
                    self.desk.rail.chosen = Some(self.desk.focus - self.desk.slots().len())
                }
            }
        } else if !self.results.is_empty() && !matches!(self.desk.space, 6 | 7) {
            let cols = self.desk.columns.max(1) as isize;
            if x != 0 || y != 0 {
                let across = matches!(self.desk.space, 1..=3 | 5)
                    && self.desk.home.horizontal
                    && (self.desk.space != 1 || self.desk.home.grid);
                let step = if across { y + x * cols } else { x + y * cols };
                self.desk.cursor = (self.desk.cursor as isize + step)
                    .rem_euclid(self.results.len() as isize)
                    as usize;
                self.desk.jump = true;
            }
            if activate {
                if let Some(&v) = self.results.get(self.desk.cursor) {
                    self.show_title(ctx, v)
                }
            }
        }
    }
    pub fn set_zone(&mut self, ctx: &Context, zone: usize) {
        ctx.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id)
            }
        });
        self.desk.target = None;
        if zone == 3 && matches!(self.desk.space, 1..=3) {
            self.target(catalog_keys::Target::Search);
            return;
        }
        self.desk.zone = zone;
        self.desk.bar = zone == 1;
        self.desk.search_focus = zone == 3;
    }
    pub fn draw_dock(&mut self, ctx: &Context) {
        let theme = if self.desk.home.theme_target == 2 {
            0
        } else {
            self.desk.theme()
        };
        let active = self.desk.space;
        let edge = if active == 0 { 0 } else { self.desk.home.edge };
        self.desk.catalog_bounds = None;
        self.desk.dock_rect = None;
        if active != 0 && self.desk.home.hide_bar {
            self.desk.hovered_dock = None;
            return;
        }
        let vertical = edge >= 2;
        let slots=self.desk.slots();
        let count = slots.len();
        let avail = if vertical {
            ctx.screen_rect().height()
        } else {
            ctx.screen_rect().width()
        };
        let hero = active == 0;
        let u = chrome::unit(ctx.screen_rect().size());
        let extra = self.desk.rail.visible.len();
        let total = count + extra;
        let breaks = self.desk.rail.breaks(count);
        let screen = ctx.screen_rect();
        let k = if hero {
            // Account for the window insets before fitting the Swift hero metrics.
            let natural = total as f32 * 148. - 10. + 22. * breaks.len() as f32 + 40.;
            u * (((avail - 2. * 30. * u) / u - 96.) / (natural + 128.))
                .min((screen.height() / u - 120.) / 620.)
                .clamp(0.6, 1.2)
        } else {
            let natural = (if vertical {
                76. * 1.35 + 8.
            } else {
                78. * 1.35
            }) * total as f32
                + (14. + 12. * breaks.len() as f32) * 1.35;
            1.35 * u * (avail / u / natural).clamp(0.82, 1.)
        };
        let cell = if hero {
            138. * k
        } else if vertical {
            72. * k + 8. * u
        } else {
            74. * k
        };
        let space = if hero { 10. } else { 4. } * k;
        let pad = if hero { 20. } else { 9. } * k;
        let gap = if hero { 22. } else { 12. } * k;
        let len = if hero { 96. } else { 50. } * k;
        let height = if hero { 150. * k } else { 72. * k + 8. * u };
        let size = if vertical {
            74. * k + 2. * pad
        } else {
            height + 2. * pad
        };
        let font = (18. * u).max(if hero { 15.5 * k } else { 11. * k });
        let label_gap = if hero { 11. } else { 5. } * k;
        let drop = (label_gap + 1.2 * font) * 0.5;
        let zoom = magnification(hero, self.desk.home.zoom);
        let m = Magnifier::new(
            total,
            cell,
            space,
            zoom,
            2.2 * (cell + space),
            &breaks,
            gap,
        );
        let origin = (avail - m.length()) * 0.5;
        let baseline = if hero {
            screen.bottom() - 30. * u - 95. * k - drop
        } else {
            match edge {
                1 => screen.top() + 88. * u,
                2 => screen.left() + size / 2. + 8. * u,
                3 => screen.right() - size / 2. - 8. * u,
                _ => screen.bottom() - 108.4 * u,
            }
        };
        let lift = if vertical {
            37. * k
        } else if edge == 1 {
            height / 2. - drop
        } else {
            height / 2. + drop
        };
        let cross_at = |scale: f32| {
            baseline + (scale - 1.) * lift * if matches!(edge, 1 | 2) { 1. } else { -1. }
        };
        if !hero && total > 0 {
            // Reserve the peak footprint even at rest. Hover must not reflow
            // the catalogue or move its scroll position under the pointer.
            let peak = if self.desk.person.still { 1. } else { zoom };
            let reach = if vertical {
                37. * k
            } else if edge == 1 {
                height / 2. + drop
            } else {
                height / 2. - drop
            };
            // Include the raised focus face and padded shortcut hit targets.
            let extent = peak * reach.max(0.63 * len) + 6. * u;
            let center = cross_at(peak);
            let mut bounds = screen;
            match edge {
                1 => bounds.min.y = center + extent,
                2 => bounds.min.x = center + extent,
                3 => bounds.max.x = center - extent,
                _ => bounds.max.y = center - extent,
            }
            self.desk.catalog_bounds = Some(bounds);
        }
        let at = |along, cross| {
            if vertical {
                egui::pos2(cross, screen.top() + origin + along)
            } else {
                egui::pos2(screen.left() + origin + along, cross)
            }
        };
        let frame = egui::Frame::NONE;
        let mut go = None;
        let b = baseline + if vertical { 0. } else { drop };
        let plate =
            Rect::from_two_pos(at(-pad, b - size / 2.), at(m.length() + pad, b + size / 2.));
        self.desk.dock_rect=Some(plate);
        let extended = pointer_zone(plate, edge, if hero { 62. * k } else { 40. * k });
        let mut show = |ui: &mut Ui| {
            let previous = self.desk.last_pointer;
            self.desk.last_pointer = ui.input(|i| i.pointer.hover_pos());
            let moved = previous != self.desk.last_pointer;
            let pointer = self
                .desk
                .last_pointer
                .filter(|_| self.desk.preview_path.is_none() && (!self.desk.keys || moved))
                .filter(|pt| {
                    let inside = self.desk.hovered_dock == Some((active, edge));
                    if inside {
                        extended.contains(*pt)
                    } else {
                        plate.contains(*pt)
                    }
                })
                .map(|pt| {
                    let d = pt - at(0., baseline);
                    if vertical {
                        d.y
                    } else {
                        d.x
                    }
                });
            self.desk.hovered_dock = pointer.map(|_| (active, edge));
            ui.set_clip_rect(ui.clip_rect().union(extended).intersect(screen));
            let hovered = pointer.and_then(|v| m.index(v));
            let anchor = self
                .desk
                .lens_preview
                .map(|v| m.center(v as usize))
                .or(pointer)
                .or_else(|| {
                    (self.desk.bar && self.desk.keys && self.desk.focus < total)
                        .then(|| m.center(self.desk.focus))
                });
            let layout = fitted(
                &m,
                anchor.filter(|_| !self.desk.person.still),
                avail - 2. * pad,
            );
            let mut painter = ui.painter().clone();
            painter.set_clip_rect(screen);
            if theme != 4 {
                let region = Rect::from_two_pos(
                    at(layout.leading - pad, b - size / 2.),
                    at(m.length() + layout.trailing + pad, b + size / 2.),
                );
                let radius = if hero { 46. * k } else { 28. * k };
                if self.desk.home.disable_glass {
                    painter.rect_filled(region,radius,Color::from_rgb(25,27,34));
                } else if matches!(theme, 0 | 1) {
                    liquid::Glass::plate(self.liquid.as_ref(), &painter, region, radius);
                } else {
                    self.desk.art.dock_plate(&painter, region, radius, theme);
                }
            }
            for &i in &breaks {
                let middle =
                    m.divider(i) + layout.offsets[i] - cell * 0.5 * (layout.scales[i] - 1.);
                let h = len * 0.36;
                painter.line_segment(
                    [at(middle, baseline - h), at(middle, baseline + h)],
                    egui::Stroke::new((1.5 * k).max(1.), Color::from_white_alpha(77)),
                );
            }
            let mut swap = None;
            for (i, &scale) in layout.scales.iter().take(total).enumerate() {
                let along = m.center(i) + layout.offsets[i];
                let mid = at(along, cross_at(scale))
                    - if vertical {
                        egui::vec2(0., drop * scale)
                    } else {
                        Vec2::ZERO
                    };
                let tile = Rect::from_center_size(mid, Vec2::splat(len * scale));
                let y = tile.bottom() + (label_gap + font * 0.6) * scale;
                let label = egui::pos2(mid.x, y);
                let text_size = font * scale;
                if i >= count {
                    self.desk.draw_extra(
                        ui,
                        i - count,
                        tile,
                        theme,
                        &painter,
                        label,
                        text_size,
                        if vertical {
                            74. * k * scale
                        } else {
                            cell * scale
                        },
                    );
                    continue;
                }
                let dest = slots[i];
                let bounds = Rect::from_center_size(
                    mid + egui::vec2(0., drop * scale),
                    Vec2::new(if vertical { 74. * k } else { cell }, height) * scale,
                );
                let resp = ui
                    .interact(
                        bounds,
                        ui.id().with(("dock", dest)),
                        Sense::click_and_drag(),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                resp.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::Button,
                        true,
                        self.desk.t(NAMES[dest]),
                    )
                });
                if resp.clicked() {
                    go = Some(dest);
                }
                if moved && hovered == Some(i) {
                    self.desk.focus = i;
                    self.desk.home_focus = None;
                    self.desk.bar = true;
                }
                if resp.drag_started() {
                    self.desk.drag = Some(i)
                }
                if ui.input(|k| {
                    k.pointer.any_released()
                        && k.pointer.hover_pos().is_some_and(|pt| bounds.contains(pt))
                }) {
                    if let Some(from) = self.desk.drag.take() {
                        swap = Some((from, i))
                    }
                }
                let hover =
                    hovered == Some(i) || self.desk.bar && self.desk.keys && self.desk.focus == i;
                let color = self
                    .desk
                    .home
                    .accents
                    .get(&dest)
                    .map(|[r, g, b]| Color::from_rgb(*r, *g, *b))
                    .unwrap_or_else(|| chrome::color(dest));
                let round = if matches!(theme, 10..=14) {
                    3
                } else {
                    (len * scale * 0.28) as u8
                };
                // ContentView.focusShown follows keyboard/remote navigation.
                // Mouse hover has its own magnifier, independent of the focus look.
                let tile = if self.desk.bar && self.desk.keys && self.desk.focus == i {
                    chrome::dock_focus(
                        &painter,
                        tile,
                        self.desk.home.focus,
                        edge,
                        color,
                        round as f32,
                    )
                } else {
                    tile
                };
                if theme == 0 || theme == 1 || hover {
                    let radius = if hero { 16. * k } else { 6. * k };
                    let alpha = if hero {
                        0.3
                    } else if active == dest {
                        0.38
                    } else {
                        0.16
                    };
                    let shadow = egui::epaint::Shadow {
                        offset: [0, (radius * 0.5).round() as i8],
                        blur: (radius * 3.).round() as u8,
                        spread: 0,
                        color: color.gamma_multiply(alpha * 0.42),
                    };
                    painter.add(shadow.as_shape(tile, round));
                }
                if matches!(dest,0|10) {
                    chrome::tile(&painter,tile,round,color,active==dest,theme);
                    let glyph=if dest==0{80}else{89};
                    if let Some(t)=self.desk.art.symbol(ctx,glyph){
                        paint(&painter,Rect::from_center_size(tile.center(),Vec2::splat(len*scale*0.61)),t,false)
                    }
                } else if (5..=14).contains(&theme) {
                    skins::icon(
                        &mut self.desk.art,
                        &painter,
                        tile,
                        theme,
                        dest,
                        active == dest,
                        None,
                    );
                    skins::label(
                        &painter,
                        label,
                        self.desk.t(if dest == 1 { "TV" } else { NAMES[dest] }),
                        theme,
                        active == dest,
                        text_size,
                    );
                    if active == dest {
                        let spot = match edge {
                            1 => tile.center_top() - egui::vec2(0., 5. * k),
                            2 => tile.left_center() - egui::vec2(5. * k, 0.),
                            3 => tile.right_center() + egui::vec2(5. * k, 0.),
                            _ => label + egui::vec2(0., 15. * k * scale),
                        };
                        skins::indicator(&painter, spot, theme, dest, edge, tile.width());
                    }
                    continue;
                } else if (15..=19).contains(&theme) {
                    let key = format!("{}-{}", PACKS[theme - 15], ICON[dest]);
                    if let Some(t) = self.desk.art.get(ctx, &key) {
                        paint(&painter, tile, t, false)
                    }
                } else {
                    chrome::tile(&painter, tile, round, color, active == dest, theme);
                    if let Some(t) = self.desk.art.symbol(ctx, dest) {
                        let ratio = [1., 0.69, 0.63, 0.57, 0.55, 0.60, 0.56][dest];
                        paint(
                            &painter,
                            Rect::from_center_size(tile.center(), Vec2::splat(len * scale * ratio)),
                            t,
                            false,
                        )
                    } else if let Some(t) = self
                        .desk
                        .art
                        .get(ctx, &format!("verre-nocturne-{}", ICON[dest]))
                    {
                        paint(&painter, tile, t, false)
                    }
                }

                let name = self.desk.t(if dest == 1 { "TV" } else { NAMES[dest] });
                let width = if vertical {
                    74. * k * scale
                } else {
                    cell * scale
                };
                let natural = painter
                    .layout_no_wrap(name.into(), chrome::bold(text_size), Color::WHITE)
                    .size()
                    .x;
                type_line::Line {
                    size: text_size * (width / natural.max(1.)).clamp(0.8, 1.),
                    weight: 0.3,
                    tracking: 0.,
                }
                .paint(
                    &painter,
                    label,
                    Align2::CENTER_CENTER,
                    name,
                    if active == dest && theme != 1 {
                        color
                    } else {
                        Color::from_white_alpha(224)
                    },
                    width,
                );
                if active == dest {
                    let distance = 5. * k * scale;
                    let mark = match edge {
                        1 => tile.center_top() - egui::vec2(0., distance),
                        2 => tile.left_center() - egui::vec2(distance, 0.),
                        3 => tile.right_center() + egui::vec2(distance, 0.),
                        _ => label + egui::vec2(0., 15. * k * scale),
                    };
                    let size = if vertical {
                        egui::vec2(2.4, 12.)
                    } else {
                        egui::vec2(12., 2.4)
                    };
                    painter.rect_filled(Rect::from_center_size(mark, size * k * scale), 2, color);
                }
            }
            if let Some((a, b)) = swap.filter(|&(a, _)| a < count) {
                let original=|n:usize|self.desk.home.order.iter().position(|v|Some(v)==slots.get(n));
                if let (Some(a),Some(b))=(original(a),original(b)){
                    self.desk.home.order.swap(a,b);
                    self.desk.changed=true;
                }
            }
            if ui.input(|i| i.pointer.any_released()) {
                self.desk.drag = None
            }
        };
        if vertical {
            let panel = if edge == 2 {
                egui::SidePanel::left("dock-left")
            } else {
                egui::SidePanel::right("dock-right")
            };
            panel
                .show_separator_line(false)
                .exact_width(size + 16.)
                .frame(frame)
                .show(ctx, &mut show);
        } else {
            let panel = if edge == 1 {
                egui::TopBottomPanel::top("dock-top")
            } else {
                egui::TopBottomPanel::bottom("dock-bottom")
            };
            panel
                .show_separator_line(false)
                .exact_height(size + if hero { 38. * u } else { 60. * u })
                .frame(frame)
                .show(ctx, &mut show);
        }
        if let Some(space) = go {
            self.activate_slot(space)
        }
    }
    pub fn first_run(&mut self, ui: &mut Ui) {
        ui.add_space(20.);
        let name = self.profiles.current();
        ui.label(
            RichText::new(name)
                .color(self.desk.accent())
                .strong()
                .size(17.),
        );
        ui.heading(
            RichText::new(if self.catalog.items.is_empty() {
                "Votre cinéma, à la maison"
            } else {
                "À l’affiche"
            })
            .size(34.),
        );
        ui.add_space(9.);
        if self.catalog.items.is_empty() {
            ui.label("Ouvrez une liste ou parcourez la démonstration hors ligne.");
            ui.add_space(12.);
            ui.horizontal_wrapped(|ui| {
                if !self.desk.person.child && pill(ui, "Ajouter une source", true) {
                    self.loading_form = true;
                    self.desk.bar = false
                }
                if !self.desk.person.child && pill(ui, "Découvrir Vibe Player", false) {
                    self.demo(ui.ctx())
                }
            });
        }
        let mut use_id = None;
        if !self.desk.person.child {
            ui.horizontal_wrapped(|ui| {
                for src in &self.desk.home.sources {
                    if ui
                        .button(format!("{} · {}", src.name, src.titles))
                        .clicked()
                    {
                        use_id = Some(src.id.clone());
                    }
                }
            });
        }
        if let Some(id) = use_id {
            self.saved_source(ui.ctx(), id)
        }
    }
    pub fn demo(&mut self, ctx: &Context) {
        let Ok(url) = fixture() else { return };
        let theatre = multitrack::fixture().unwrap_or_else(|_| url.clone());
        let mut items = Vec::new();
        for n in 0..24 {
            let title = [
                "Horizon",
                "Panorama",
                "Grand écran",
                "Découverte",
                "Évasion",
                "Scène",
            ][n % 6];
            let group = [
                "Actualités",
                "Cinéma",
                "Culture et découverte",
                "Jeunesse",
                "Musique",
                "Sports",
            ][n % 6];
            items.push(Item {
                id: format!("demo-live-{n}"),
                title: format!("{} {}", title, n + 1),
                group: group.into(),
                url: if n <= 1 { theatre.clone() } else { url.clone() },
                logo: format!("demo-tv-{n}"),
                kind: Kind::Live,
                ..Default::default()
            });
        }
        if self.desk.preview_path.is_some() && self.desk.preview_space == 7 {
            let on_demand = matches!(std::env::args().nth(4).as_deref(),Some("guide-ondemand"|"guide-room-neon"|"guide-room-default"));
            let channels = if on_demand {
                ["Horizon","Studio Cinéma","Panorama Info","Grand Sport","Ondes Culture","Canal sans guide"]
            } else {
                ["Horizon","Studio Cinéma","Panorama","Grand Sport","Ondes","Canal sans guide"]
            };
            items.truncate(channels.len());
            for (it,name) in items.iter_mut().zip(channels) {
                it.title=name.into();
            }
        }
        let movies=dock_core::media::DEMO_TITLES;
        for (n, title) in movies.iter().enumerate() {
            items.push(Item{id:format!("demo-movie-{n}"),title:title.to_string(),group:if n%2==0{"Cinéma · Aventure"}else{"Cinéma · Classiques"}.into(),kind:Kind::Movie,genre:Some("Aventure, Drame".into()),url:if n==0 {theatre.clone()}else{url.clone()},logo:format!("demo-film-{n}"),year:Some(if n%4==1 {1994}else{2011}),description:"Une équipe rejoint un observatoire isolé pour une dernière nuit sous les étoiles. Les souvenirs des voyageurs se croisent et font naître une nouvelle aventure. Le synopsis reste lisible à distance dans cette fiche plein écran.".into(),..Default::default()});
        }
        items.push(Item {
            id: "demo-series".into(),
            title: "Les saisons".into(),
            group: "Séries · Drame".into(),
            kind: Kind::Series,
            url: theatre,
            logo: "demo-serie".into(),
            year: Some(2014),
            description: "Une description IPTV locale accompagne cette série de douze saisons."
                .into(),
            ..Default::default()
        });
        if self.desk.preview_path.is_some() && std::env::args().nth(4).as_deref() == Some("languages-column") {
            for (i,item) in items.iter_mut().enumerate().filter(|(_, it)| it.kind!=Kind::Live) {
                item.title.insert_str(0, if i % 3 == 0 {"EN - "} else {"FR - "});
            }
        }
        if self.desk.preview_path.is_some() && std::env::args().nth(4).as_deref()==Some("permanent") {
            self.desk.home.hide_bar = false;
            self.desk.home.grid = true;
            self.desk.home.show_titles = true;
            self.desk.home.zoom = 4;
            let originals:Vec<_>=items.iter().filter(|m|m.kind==Kind::Movie).cloned().collect();
            for i in originals.len()..36 {
                let mut m=originals[i%originals.len()].clone();
                m.id=format!("demo-movie-{i}");
                m.title=format!("{} · {}",m.title,i+1);
                items.push(m);
            }
        }
        // The large, multilingual catalogue from CatalogUISmoke.swift. Only
        // generated in the explicit visual test, never in the user's library.
        if self.desk.preview_path.is_some() && matches!(std::env::args().nth(4).as_deref(), Some("pages" | "filters" | "organize" | "large" | "wide" | "list" | "list-compact" | "wide-compact" | "airy" | "spaced" | "names" | "group-year" | "group-letter" | "films-folded")) {
            let groups = [
                "FR - LES DERNIERS AJOUTS",
                "FR - HORREUR",
                "FR - DRAME",
                "FR - ACTION",
                "FR - COMÉDIE",
                "FR - THRILLER",
                "EN - ACTION",
                "EN - DRAMA",
                "EN - HORROR",
                "ES - ACCIÓN",
                "ES - DRAMA",
                "IT - AZIONE",
            ];
            for i in movies.len()..58_093 {
                let group = groups[i % groups.len()];
                items.push(Item {
                    kind: Kind::Movie,
                    id: format!("demo-movie-{i}"),
                    group: group.into(),
                    title: format!(
                        "{} - {} {} ({})",
                        &group[..2],
                        movies[i % movies.len()],
                        i / movies.len() + 1,
                        1990 + i % 37
                    ),
                    description: "Un film local de démonstration, sans adresse de flux.".into(),
                    ..Default::default()
                });
            }
        }
        self.desk.remember = false;
        self.prompt = Default::default();
        self.import = Some(task(ctx, move || {
            Ok((
                Source::Playlist("demo".into()),
                Catalog {
                    items,
                    guide_url: None,
                },
            ))
        }));
    }
}

pub(super) fn translated(english: bool, s: &str) -> &str {
    if !english {
        return s;
    }
    EN.get(s).map_or_else(
        || match s {
            "Télévision" => "Live TV",
            "Sources et profils" => "Sources and profiles",
            "À reprendre" => "Continue watching",
            "Historique" => "History",
            "Guide TV" => "TV guide",
            "Accueil" => "Home",
            "Favoris" => "Favorites",
            "Recherche" => "Search",
            "Séries" => "Series",
            "Films" => "Movies",
            "Réglages" => "Settings",
            "Réglages de lecture" => "Playback settings",
            "Sources" => "Sources",
            "Nouvelle source" => "Add source",
            "Toutes les catégories" => "All categories",
            "Tous les pays" => "All countries",
            "Toutes les langues" => "All languages",
            _ => s,
        },
        String::as_str,
    )
}
