//! One projection for the D-pad, the local HTML and the native fallback.
//! Rebuilt when entering the dock, never by repeating an arrow key.
use super::{
    browse::{Browser, PAGE},
    house::{Member, Section, Settings},
    scene::ROOMS,
};
use dock_core::{Item, Kind};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Key {
    Room(usize),
    Title(String),
    Folder(usize),
    More,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Dock {
    pub order: Vec<usize>,
    pub pins: Vec<String>,
    pub focus: Option<Key>,
    pub shelf: [Option<String>; 6],
    #[serde(skip_serializing_if = "Vec::is_empty")]
    folders: Vec<usize>,
    // Only overrides. Old collections stay pinned, old favorite lists stay off.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    folder_toggles: Vec<usize>,
}
impl Dock {
    pub fn rooms(&self) -> Vec<usize> {
        let mut out = Vec::with_capacity(ROOMS.len());
        for v in self.order.iter().copied().chain(0..ROOMS.len()) {
            if v < ROOMS.len() && !out.contains(&v) {
                out.push(v);
            }
        }
        out
    }
    pub fn toggle(&mut self, id: &str) -> bool {
        if self.pins.iter().any(|k| k == id) {
            self.pins.retain(|k| k != id);
            if matches!(self.focus.as_ref(),Some(Key::Title(key)) if key==id) {
                self.focus = None;
            }
        } else if !id.is_empty() && self.pins.len() < 10_000 {
            self.pins.push(id.into());
        } else {
            return false;
        }
        true
    }
    pub fn forget_folder(&mut self, id: usize) {
        for indices in [&mut self.folders, &mut self.folder_toggles] {
            indices.retain_mut(|i| {
                if *i == id {
                    return false;
                }
                if *i > id {
                    *i -= 1;
                }
                true
            });
        }
        if let Some(Key::Folder(n)) = &mut self.focus {
            if *n == id {
                self.focus = None;
            } else if *n > id {
                *n -= 1;
            }
        }
    }
    pub fn folder_order(&self, count: usize) -> Vec<usize> {
        let mut seen = vec![false; count];
        self.folders
            .iter()
            .copied()
            .chain(0..count)
            .filter(|&i| i < count && !std::mem::replace(&mut seen[i], true))
            .collect()
    }
    pub fn move_folder(&mut self, count: usize, id: usize, other: usize) -> bool {
        self.folders = self.folder_order(count);
        swap(&mut self.folders, &id, &other)
    }
    pub fn has_folder(&self, id: usize, section: Section) -> bool {
        !matches!(section, Section::Favorites(_)) != self.folder_toggles.contains(&id)
    }
    pub fn toggle_folder(&mut self, id: usize) {
        if self.folder_toggles.contains(&id) {
            self.folder_toggles.retain(|&i| i != id);
        } else {
            self.folder_toggles.push(id);
        }
        if self.focus == Some(Key::Folder(id)) {
            self.focus = Some(Key::Room(4));
        }
    }
    // Move by identity, not by catalogue index. Pins belonging to a different
    // account stay at their existing positions.
    pub fn swap(&mut self, a: &Key, b: &Key) -> bool {
        match (a, b) {
            (Key::Room(i), Key::Room(j)) => {
                self.order = self.rooms();
                swap(&mut self.order, i, j)
            }
            (Key::Title(i), Key::Title(j)) => swap(&mut self.pins, i, j),
            _ => false,
        }
    }
}
fn swap<T: PartialEq>(keys: &mut [T], a: &T, b: &T) -> bool {
    let Some(i) = keys.iter().position(|v| v == a) else {
        return false;
    };
    let Some(j) = keys.iter().position(|v| v == b) else {
        return false;
    };
    keys.swap(i, j);
    true
}
/// A fan advances away from the tile on its first page and on each subsequent
/// page. Only the secondary Dock follows the user-selected edge on Android.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FanDirection {
    Up,
    Down,
    Right,
    Left,
}
impl FanDirection {
    pub fn from_dock(settings: &Settings, quick: bool) -> Self {
        match (quick, settings.dock_side) {
            (true, 1) => Self::Right,
            (true, 2) => Self::Left,
            (true, _) if settings.dock_top => Self::Down,
            _ => Self::Up,
        }
    }
    pub fn horizontal(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }
    pub fn step(self, selected: usize, count: usize, key: i32) -> usize {
        use FanDirection::*;
        let delta = match (self, key) {
            (Up, 19) | (Down, 20) | (Left, 21) | (Right, 22) => 1,
            (Up, 20) | (Down, 19) | (Left, 22) | (Right, 21) => -1,
            (Up | Down, 21) | (_, 92 | 166) => -(PAGE as isize),
            (Up | Down, 22) | (_, 93 | 167) => PAGE as isize,
            _ => 0,
        };
        selected
            .saturating_add_signed(delta)
            .min(count.saturating_sub(1))
    }
}

pub struct Tile {
    pub key: Key,
    pub label: String,
    pub glyph: &'static str,
    pub items: Vec<usize>,
    pub total: usize,
    pub live: bool,
    pub resumable: bool,
}
impl Tile {
    fn room(id: usize) -> Self {
        Self {
            key: Key::Room(id),
            label: ROOMS[id].1.into(),
            glyph: ROOMS[id].3,
            items: vec![],
            total: 0,
            live: id == 0,
            resumable: false,
        }
    }
    fn title(m: &Member, it: &Item, n: usize, resumable: bool) -> Self {
        let glyph = match it.kind {
            Kind::Live => "live",
            Kind::Movie => "movie",
            _ => "series",
        };
        Self {
            key: Key::Title(it.id.clone()),
            label: m.title(it).to_string(),
            glyph,
            items: vec![n],
            total: 1,
            live: it.kind == Kind::Live,
            resumable,
        }
    }
    pub fn art(&self) -> Option<usize> {
        if matches!(self.key, Key::Title(_)) {
            self.items.first().copied()
        } else {
            None
        }
    }
    pub fn shelf(&self, at: Option<usize>) -> (usize, &[usize]) {
        let page = if self.live { 10 } else { 5 };
        let start = at.filter(|n| *n < self.items.len()).unwrap_or_default() / page * page;
        (
            start,
            &self.items[start..self.items.len().min(start + page)],
        )
    }
    pub fn entry(&self, b: &Browser, dock: &Dock) -> Option<usize> {
        if self.items.is_empty() {
            return None;
        }
        if let Key::Room(i) = self.key {
            if let Some(id) = dock.shelf.get(i).and_then(Option::as_ref) {
                if let Some(at) = self
                    .items
                    .iter()
                    .position(|&n| b.catalog.items.get(n).is_some_and(|it| &it.id == id))
                {
                    return Some(at);
                }
            }
        }
        Some(0)
    }
    pub fn remember(&self, b: &Browser, dock: &mut Dock, at: Option<usize>) {
        if let Key::Room(i) = self.key {
            if let Some(it) = at
                .and_then(|n| self.items.get(n))
                .and_then(|&n| b.catalog.items.get(n))
            {
                dock.shelf[i] = Some(it.id.clone());
            }
        }
    }
    /// Holding a direction stops at the edge, a new press wraps the shelf.
    pub fn step(&self, at: Option<usize>, key: i32, fresh: bool) -> Option<usize> {
        let len = self.items.len();
        if len == 0 || key == 4 {
            return None;
        }
        let stride = if self.live { 2 } else { 1 };
        let Some(i) = at.filter(|i| *i < len) else {
            return (key == 19).then_some(0);
        };
        let col = i / stride;
        let last = (len - 1) / stride;
        let reach = |x: usize| (x * stride + i % stride).min(len - 1);
        match key {
            19 if i % stride > 0 => Some(i - 1),
            20 if i % stride + 1 < stride && i + 1 < len => Some(i + 1),
            20 => None,
            21 if col > 0 => Some(reach(col - 1)),
            22 if col < last => Some(reach(col + 1)),
            21 if fresh && last > 0 => Some(reach(last)),
            22 if fresh && last > 0 => Some(reach(0)),
            _ => Some(i),
        }
    }
}
#[derive(Default)]
pub struct Bar {
    pub tiles: Vec<Tile>,
    pub resume: Vec<usize>,
    pub additions: Vec<usize>,
    pub extra: Vec<Tile>,
    pub editable: Vec<Key>,
    pub folders: Vec<Vec<usize>>,
}
// HomeShelf.swift chooses recent additions when the provider dates them,
// otherwise a daily sample with the same UTC boundary and seven-step offset.
// Only indices from the profile-filtered catalogue can enter the shelf.
fn home_picks(items: &[Item], choices: &[usize], day: u64) -> Vec<usize> {
    const LIMIT: usize = 16;
    const SCAN: usize = LIMIT * 6;
    if choices.is_empty() {
        return Vec::new();
    }
    let count = choices.len();
    let offset = (day % count as u64 * 7 % count as u64) as usize;
    let stride = (count / SCAN).max(1);
    let mut best = Vec::new();
    for require_picture in [true, false] {
        let eligible = |&n: &usize| !require_picture || !items[n].logo.is_empty();
        let mut latest: Vec<_> = choices
            .iter()
            .copied()
            .filter(eligible)
            .filter(|&n| items[n].added_on.is_some())
            .collect();
        let by_date = |&n: &usize| (std::cmp::Reverse(items[n].added_on), n);
        if latest.len() > LIMIT {
            latest.select_nth_unstable_by_key(LIMIT, by_date);
            latest.truncate(LIMIT);
        }
        latest.sort_unstable_by_key(by_date);
        let sample = || {
            (0..count.min(SCAN))
                .map(|k| choices[(offset + k * stride) % count])
                .filter(eligible)
                .take(LIMIT)
                .collect::<Vec<_>>()
        };
        for group in [latest, sample()] {
            if group.len() >= 6 {
                return group;
            }
            if group.len() > best.len() {
                best = group;
            }
        }
        if !choices.iter().any(|&i| items[i].logo.is_empty()) {
            break;
        }
    }
    best
}
impl Bar {
    pub fn build(b: &Browser, m: &Member, scope: &str) -> Self {
        let mut rooms: Vec<_> = (0..ROOMS.len()).map(Tile::room).collect();
        let mut live_groups = BTreeMap::<&str, Vec<usize>>::new();
        let mut favorites = Vec::new();
        let mut last = None;
        let items = &b.catalog.items;
        let mut wanted: HashSet<&str> = m.dock.pins.iter().map(String::as_str).collect();
        for (i, f) in m.folders.iter().enumerate() {
            if m.dock.has_folder(i, f.section) {
                wanted.extend(f.ids.iter().map(String::as_str));
            }
        }
        let mut known = HashMap::new();
        let mut recent = Vec::new();
        let mut listed_films = HashSet::new();
        let mut favorite_films = HashSet::new();
        let mut safe_group = HashMap::new();
        let settings = &m.settings;
        let history = !settings.private && (settings.dock_resume || settings.dock_recent > 0);
        for (i, it) in items.iter().enumerate() {
            if !m.visible(it, scope) {
                continue;
            }
            if wanted.contains(it.id.as_str()) {
                known.insert(it.id.as_str(), i);
            }
            let index = match it.kind {
                Kind::Live => 0,
                Kind::Movie => 1,
                Kind::Series => 2,
                _ => continue,
            };
            let group = b.movie_group(i);
            let favorite = m.library.favorites.contains(&it.id);
            if favorite && group.is_none_or(|key| favorite_films.insert(key)) {
                push(&mut rooms[4], i);
            }
            if history {
                if let Some(mark) = m.library.history.get(&it.id) {
                    recent.push((std::cmp::Reverse(mark.seen), i));
                }
            }
            if group.is_some_and(|key| !listed_films.insert(key)) {
                continue;
            }
            rooms[index].total += 1;
            if index == 0 {
                let group = live_groups.entry(it.group.as_str()).or_default();
                if group.len() < 12 && !separator(&it.title) {
                    group.push(i);
                }
                if favorite && favorites.len() < 12 {
                    favorites.push(i);
                }
                if history && it.id == m.last_live {
                    last = Some(i);
                }
            } else if !separator(&it.title)
                && *safe_group
                    .entry(it.group.as_str())
                    .or_insert_with(|| !adult(&it.group))
            {
                rooms[index].items.push(i)
            }
        }
        let day = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
            / 86_400;
        for room in &mut rooms[1..=2] {
            room.items = home_picks(items, &room.items, day);
        }
        let mut additions: Vec<_> = rooms[1]
            .items
            .iter()
            .chain(&rooms[2].items)
            .copied()
            .collect();
        additions.sort_by_key(|&i| std::cmp::Reverse(items[i].added_on));
        additions.truncate(8);
        let live = &mut rooms[0].items;
        for i in last.into_iter().chain(favorites) {
            if !live.contains(&i) && live.len() < 12 {
                live.push(i);
            }
        }
        for (name, group) in live_groups {
            if live.len() >= 8 {
                break;
            }
            if !adult(name) {
                for i in group {
                    if !live.contains(&i) && live.len() < 12 {
                        live.push(i);
                    }
                }
            }
        }
        if live.len() > 1 && live.len() % 2 == 1 {
            live.pop();
        }
        // The first half occupies the top row, the second the bottom row.
        // Store in column order for the same horizontal and vertical steps
        // as the original home-shelf.mjs columnsOf().
        columns(live);
        let order = m.dock.rooms();
        rooms.sort_by_key(|r| order.iter().position(|&n| Key::Room(n) == r.key));
        let mut editable: Vec<_> = rooms.iter().map(|r| r.key.clone()).collect();
        if items.is_empty() {
            return Self {
                tiles: rooms,
                editable,
                ..Default::default()
            };
        }
        let mut used = HashSet::new();
        for id in &m.dock.pins {
            if let Some(&i) = known.get(id.as_str()).filter(|&&i| used.insert(i)) {
                let tile = Tile::title(m, &items[i], i, false);
                editable.push(tile.key.clone());
                rooms.push(tile);
            }
        }
        let mut folders = vec![Vec::new(); m.folders.len()];
        for (n, f) in m.ordered_folders() {
            let ids: Vec<_> = f
                .ids
                .iter()
                .filter_map(|s| known.get(s.as_str()).copied())
                .take(12)
                .collect();
            folders[n] = ids.clone();
            if f.parent.is_some() || !m.dock.has_folder(n, f.section) {
                continue;
            }
            let mut ids = ids;
            let live = !ids.is_empty() && ids.iter().all(|&i| items[i].kind == Kind::Live);
            if live {
                columns(&mut ids);
            }
            rooms.push(Tile {
                key: Key::Folder(n),
                label: f.name.clone(),
                glyph: "folder",
                total: ids.len(),
                items: ids,
                live,
                resumable: false,
            });
        }
        recent.sort_unstable();
        let mut recent_films = HashSet::new();
        recent.retain(|&(_, i)| b.movie_group(i).is_none_or(|key| recent_films.insert(key)));
        let resume = recent
            .iter()
            .filter_map(|&(_, i)| {
                let it = &items[i];
                (settings.dock_resume
                    && it.kind != Kind::Live
                    && !adult(&it.group)
                    && m.resume(&it.id) > 0)
                    .then_some(i)
            })
            .take(4)
            .collect();
        if settings.dock_resume {
            if let Some(&(_, i)) = recent
                .iter()
                .find(|(_, i)| m.resume(&items[*i].id) > 0 && !used.contains(i))
            {
                rooms.push(Tile::title(m, &items[i], i, true));
                used.insert(i);
            }
        }
        for i in recent
            .into_iter()
            .map(|(_, i)| i)
            .chain(last)
            .filter(|&i| used.insert(i))
            .take(settings.dock_recent.min(12) as usize)
        {
            rooms.push(Tile::title(m, &items[i], i, false))
        }
        let limit = capacity(m);
        let mut extra = Vec::new();
        if rooms.len() > limit {
            extra = rooms.split_off(limit - 1);
            let ids = extra.iter().filter_map(Tile::art).take(16).collect();
            rooms.push(Tile {
                key: Key::More,
                label: "Autres".into(),
                glyph: "list",
                total: extra.len(),
                items: ids,
                live: false,
                resumable: false,
            });
        }
        Self {
            tiles: rooms,
            additions,
            resume,
            extra,
            folders,
            editable,
        }
    }
    /// The open folder can be a child or be reached through More. Its parent
    /// stays highlighted and must never be used to resolve the child’s covers.
    pub fn fan_item(&self, folder: Option<usize>, row: usize) -> (&'static str, Option<usize>) {
        match folder {
            Some(id) => match self.folders.get(id).and_then(|items| items.get(row)) {
                Some(&i) => ("play", Some(i)),
                None => ("folder", None),
            },
            None => self
                .extra
                .get(row)
                .map_or(("folder", None), |t| (t.glyph, t.art())),
        }
    }
    pub fn index(&self, focus: Option<&Key>) -> usize {
        self.tiles
            .iter()
            .position(|t| Some(&t.key) == focus)
            .or_else(|| {
                self.extra
                    .iter()
                    .any(|t| Some(&t.key) == focus)
                    .then(|| self.tiles.len().saturating_sub(1))
            })
            .or_else(|| self.tiles.iter().position(|t| t.key == Key::Room(0)))
            .unwrap_or(0)
    }
    pub fn shift(&self, index: usize, key: i32, fresh: bool) -> usize {
        let last = self.tiles.len().saturating_sub(1);
        match key {
            21 if index > 0 => index - 1,
            22 if index < last => index + 1,
            21 if fresh => last,
            22 if fresh => 0,
            _ => index.min(last),
        }
    }
}
fn columns(items: &mut [usize]) {
    let original = items.to_vec();
    let width = items.len().div_ceil(2);
    for (n, dest) in items.iter_mut().enumerate() {
        *dest = original[n / 2 + (n % 2) * width];
    }
}
fn push(tile: &mut Tile, i: usize) {
    tile.total += 1;
    if tile.items.len() < 16 {
        tile.items.push(i)
    }
}
fn separator(title: &str) -> bool {
    let mut chars = title.trim().chars();
    chars
        .next()
        .is_some_and(|c| !c.is_alphanumeric() && Some(c) == chars.next())
}
fn adult(name: &str) -> bool {
    let s = name.to_lowercase().replace('é', "e");
    ["18+", "+18", "+ 18", "x-rated"]
        .iter()
        .any(|word| s.contains(word))
        || s.split(|c: char| !c.is_alphanumeric()).any(|s| {
            matches!(
                s,
                "xxx"
                    | "adult"
                    | "adults"
                    | "adulte"
                    | "adultes"
                    | "adulto"
                    | "adultos"
                    | "adulti"
                    | "porn"
                    | "porno"
                    | "hentai"
                    | "erotic"
                    | "erotica"
                    | "erotico"
                    | "erotik"
                    | "erotique"
                    | "erotiques"
                    | "onlyfans"
                    | "18plus"
                    | "xrated"
            )
        })
}
// The Android TV stylesheet uses 71 units per cell at the 16:9 viewing
// distance. Keep space for the two enlarged neighbours, as in dock-sections.mjs.
pub fn strength(m: &Member) -> f64 {
    let s = &m.settings;
    if s.no_motion || s.level() == 2 {
        0.
    } else {
        [0., 1., 1.55, 2.1, 2.7][s.magnify.min(4) as usize] * 0.36
    }
}
pub fn slots(length: f64, cell: f64, gap: f64, padding: f64, zoom: f64) -> usize {
    if cell <= 0. {
        return 1;
    }
    (((length - padding - cell * zoom * 2.25 + gap) / (cell + gap)).floor() as usize).max(1)
}
pub fn fit(wanted: usize, slots: impl Fn(f64) -> usize) -> f64 {
    for pc in (68..=100).rev().step_by(4) {
        let s = pc as f64 / 100.;
        if slots(s) >= wanted {
            return s;
        }
    }
    0.66
}
fn room_for(m: &Member, size: f64) -> usize {
    slots(
        if m.settings.dock_recent > 3 {
            905.
        } else {
            829.
        },
        71. * size,
        8. * size,
        38.,
        strength(m),
    )
}
fn capacity(m: &Member) -> usize {
    let expanded = m.settings.dock_recent > 3;
    let limit = 12 + (m.settings.dock_recent.min(12) as usize).saturating_sub(3);
    room_for(m, if expanded { 0.66 } else { 1. }).clamp(7, limit)
}
pub fn size(m: &Member, count: usize) -> f64 {
    fit(count, |scale| room_for(m, scale))
}

#[cfg(test)]
#[path = "../tests/unit/dock.rs"]
mod tests;
