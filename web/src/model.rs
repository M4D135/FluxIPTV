//! User-scoped state. Private provider URLs and media are kept out of this representation.
use chrono::DateTime;
use dock_core::{Item, Kind};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

pub const VERSION: &str = "dockiptv-personal-library";
pub const MAX_BACKUP: usize = 2 * 1024 * 1024;
pub const MAX_PROFILES: usize = 12;
pub const MODES: [&str; 6] = ["live", "films", "series", "all", "stars", "settings"];
pub const SKINS: [(&str, &str); 20] = [
    ("glass", "Verre"),
    ("vivid", "Couleurs"),
    ("smoked", "Fumé"),
    ("neon", "Néon"),
    ("floating", "Sans fond"),
    ("tactile", "Tactile"),
    ("pebbles", "Galets"),
    ("frost", "Givre"),
    ("gel", "Gélule"),
    ("hills", "Collines"),
    ("bevel", "Biseaux"),
    ("eightColor", "Huit couleurs"),
    ("fourColor", "Quatre couleurs"),
    ("greenDesk", "Bureau vert"),
    ("phosphor", "Phosphore"),
    ("neon90", "Néon 90"),
    ("nightGlass", "Verre nocturne"),
    ("artDeco", "Art déco"),
    ("amber", "Verre ambré"),
    ("ceramic", "Bleu céramique"),
];
pub fn stamp(now: i64) -> String {
    DateTime::from_timestamp_millis(now)
        .unwrap_or_default()
        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}
pub fn kind(k: Kind) -> &'static str {
    match k {
        Kind::Live => "live",
        Kind::Movie => "movie",
        Kind::Episode | Kind::Series => "series",
    }
}
pub fn readable(s: &str, n: usize) -> bool {
    let v = s.to_ascii_lowercase();
    s.chars().count() <= n
        && !s
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
        && ![
            "://",
            "password=",
            "passwd=",
            "api_key=",
            "access_token=",
            "password:",
            "passwd:",
            "access_token:",
            "api_key:",
        ]
        .iter()
        .any(|p| v.contains(p))
}
pub fn name(s: &str) -> bool {
    !s.trim().is_empty() && !s.chars().any(char::is_control) && readable(s, 60)
}
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 256
        && !matches!(id, "__proto__" | "constructor" | "prototype")
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._:-".contains(&c))
}
pub use dock_core::portable::alias as scope;
pub fn reference(scope: &str, item: &Item) -> String {
    dock_core::portable::item_reference(scope, item)
        .unwrap_or_else(|| format!("{scope}:opaque-{:x}", Sha256::digest(item.id.as_bytes())))
}
pub fn fold(s: &str) -> String {
    s.nfkd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect::<String>()
        .replace('œ', "oe")
        .replace('ß', "ss")
}

#[derive(Default, Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct History {
    pub id: String,
    pub seconds: f64,
    pub duration: f64,
    pub completed: bool,
    pub updated: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resume_at: Option<f64>,
    #[serde(rename = "seriesID", skip_serializing_if = "Option::is_none")]
    pub series_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub season: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub episode: Option<u32>,
}
impl History {
    pub fn resume(&self) -> f64 {
        if self.seconds >= 30.
            && (self.duration == 0.
                || self.duration - self.seconds >= 30. && self.seconds / self.duration < 0.95)
        {
            self.seconds
        } else {
            0.
        }
    }
    pub fn valid(&self) -> bool {
        valid_id(&self.id)
            && DateTime::parse_from_rfc3339(&self.updated).is_ok()
            && (0.0..=604800.).contains(&self.duration)
            && (0.0..=604800.).contains(&self.seconds)
            && (self.duration == 0. || self.duration >= self.seconds)
            && self.resume_at.is_none_or(|s| {
                s >= 0.
                    && s <= if self.duration == 0. {
                        604800.
                    } else {
                        self.duration
                    }
            })
            && self.series_id.as_deref().is_none_or(valid_id)
            && self.season.is_none_or(|n| n <= 10000)
            && self.episode.is_none_or(|n| n <= 100000)
    }
}
/// The portable format stores an ordered array. Retain its order even when
/// source aliases are reassigned; the index is only for catalogue lookups.
#[derive(Clone, Default)]
pub struct ListItems {
    order: Vec<String>,
    index: BTreeSet<String>,
}
impl ListItems {
    pub fn insert(&mut self, id: String) -> bool {
        if !self.index.insert(id.clone()) {
            return false;
        }
        self.order.push(id);
        true
    }
    pub fn toggle(&mut self, id: &str) {
        if self.index.remove(id) {
            self.order.retain(|v| v != id);
        } else {
            self.insert(id.to_owned());
        }
    }
    pub fn contains(&self, id: &str) -> bool {
        self.index.contains(id)
    }
    pub fn len(&self) -> usize {
        self.order.len()
    }
    pub fn iter(&self) -> std::slice::Iter<'_, String> {
        self.order.iter()
    }
    pub fn from_order(order: Vec<String>) -> Self {
        Self {
            index: order.iter().cloned().collect(),
            order,
        }
    }
    pub fn move_to(&mut self, from: &str, to: &str) {
        let find = |id: &str| self.order.iter().position(|v| v == id);
        if let (Some(a), Some(b)) = (find(from), find(to)) {
            let item = self.order.remove(a);
            self.order.insert(b, item);
        }
    }
}
impl Serialize for ListItems {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.order.serialize(s)
    }
}
impl<'de> Deserialize<'de> for ListItems {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let order = Vec::<String>::deserialize(d)?;
        let index: BTreeSet<_> = order.iter().cloned().collect();
        if index.len() != order.len() {
            return Err(serde::de::Error::custom("Duplicate list item"));
        }
        Ok(Self { order, index })
    }
}
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct List {
    pub id: String,
    pub name: String,
    #[serde(rename = "itemIDs")]
    pub ids: ListItems,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_default: Option<bool>,
    #[serde(rename = "parentID", skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Languages {
    pub audio_language: String,
    pub subtitle_language: String,
    pub subtitle_mode: String,
}
impl Default for Languages {
    fn default() -> Self {
        Self {
            audio_language: "auto".into(),
            subtitle_language: "auto".into(),
            subtitle_mode: "auto".into(),
        }
    }
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Portable {
    pub favorite_lists: Vec<List>,
    pub dock_sections: Vec<List>,
    pub history: Vec<History>,
    pub audio_preferences: Languages,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Prefs {
    pub hide_spoilers: bool,
    pub home_sections: Vec<String>,
    pub available_minutes: u16,
    pub text_scale: f32,
    pub high_contrast: bool,
    pub reduce_motion: bool,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            hide_spoilers: false,
            home_sections: [
                "continue",
                "followed",
                "favorites",
                "recent",
                "live",
                "collections",
                "smart",
            ]
            .map(String::from)
            .to_vec(),
            available_minutes: 0,
            text_scale: 1.,
            high_contrast: false,
            reduce_motion: false,
        }
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    #[serde(rename = "sourceID")]
    pub source: String,
    pub name: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Follow {
    pub id: String,
    #[serde(rename = "sourceID")]
    pub source: String,
    pub name: String,
    #[serde(rename = "episodeIDs")]
    pub episodes: BTreeSet<String>,
    #[serde(rename = "newEpisodeIDs")]
    pub new: BTreeSet<String>,
    pub initialized: bool,
    #[serde(rename = "observedAt", skip_serializing_if = "Option::is_none")]
    pub observed: Option<String>,
}
impl Follow {
    /// An empty or invalid provider response must not erase the last good list.
    pub fn observe(&mut self, ids: BTreeSet<String>, at: i64) -> bool {
        if ids.is_empty() || !bounded(&ids, 10000) {
            return false;
        }
        self.new.retain(|v| ids.contains(v));
        if self.initialized {
            self.new.extend(ids.difference(&self.episodes).cloned())
        }
        self.episodes = ids;
        self.initialized = true;
        self.observed = Some(stamp(at));
        true
    }
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Correction {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub synopsis: Option<String>,
    #[serde(rename = "artworkURL", skip_serializing_if = "Option::is_none")]
    pub artwork: Option<String>,
    #[serde(rename = "tmdbID", skip_serializing_if = "Option::is_none")]
    pub tmdb: Option<String>,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase", default)]
pub struct Query {
    pub text: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub genre: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub person: String,
    #[serde(default = "any")]
    pub watched: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_year: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_year: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_minutes: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_minutes: Option<u16>,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Shelf {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub query: Query,
    pub order: String,
    #[serde(rename = "sourceID", skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language_codes: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub is_child: bool,
    #[serde(rename = "allowedIDs")]
    pub allowed: BTreeSet<String>,
    #[serde(rename = "hiddenIDs")]
    pub hidden: BTreeSet<String>,
    pub hidden_groups: Vec<Group>,
    pub collections: Vec<List>,
    pub followed_series: Vec<Follow>,
    pub overrides: Vec<Correction>,
    pub smart_shelves: Vec<Shelf>,
    pub preferences: Prefs,
    pub portable_state: Portable,
}
pub fn toggle(set: &mut BTreeSet<String>, key: &str) {
    if !set.remove(key) {
        set.insert(key.to_owned());
    }
}
fn unique<'a>(ids: impl Iterator<Item = &'a str>) -> bool {
    let mut seen = BTreeSet::new();
    ids.into_iter().all(|id| valid_id(id) && seen.insert(id))
}
fn bounded(ids: &BTreeSet<String>, limit: usize) -> bool {
    ids.len() <= limit && ids.iter().all(|id| valid_id(id))
}
pub fn public_art(url: &str) -> bool {
    let Ok(url) = url::Url::parse(url) else {
        return false;
    };
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    let path = url.path().to_ascii_lowercase();
    matches!(url.scheme(), "https" | "http")
        && url.as_str().len() <= 2048
        && url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none()
        && url.port().is_none()
        && host.contains('.')
        && !host.contains(':')
        && host.parse::<std::net::IpAddr>().is_err()
        && ![".local", ".localhost", ".internal", ".lan"]
            .iter()
            .any(|s| host.ends_with(s))
        && ![
            "live",
            "movie",
            "series",
            "player_api",
            "xmltv",
            "playlist",
            "token",
            "password",
        ]
        .iter()
        .any(|s| path.split(['/', '.']).any(|p| p == *s))
        && [".png", ".jpg", ".jpeg", ".webp", ".avif", ".gif"]
            .iter()
            .any(|s| path.ends_with(s))
}
impl Profile {
    pub fn allows(&self, id: &str, source: &str, group: &str) -> bool {
        (!self.is_child || self.allowed.contains(id))
            && !self.hidden.contains(id)
            && !self
                .hidden_groups
                .iter()
                .any(|g| g.source == source && g.name == group)
    }
    pub fn fav(&self, id: &str) -> bool {
        self.portable_state
            .favorite_lists
            .iter()
            .any(|l| l.is_default == Some(true) && l.ids.contains(id))
    }
    pub fn favorite(&mut self, media: &str, id: &str) {
        let lists = &mut self.portable_state.favorite_lists;
        let idx = lists
            .iter()
            .position(|l| l.kind.as_deref() == Some(media) && l.is_default == Some(true))
            .unwrap_or_else(|| {
                lists.push(List {
                    id: format!("default-{media}-{}", lists.len()),
                    name: "Favoris".into(),
                    kind: Some(media.into()),
                    is_default: Some(true),
                    ..Default::default()
                });
                lists.len() - 1
            });
        lists[idx].ids.toggle(id)
    }
    pub fn entry(&self, id: &str) -> Option<&History> {
        self.portable_state
            .history
            .iter()
            .rev()
            .find(|h| h.id == id || h.series_id.as_deref() == Some(id))
    }
    pub fn resume(&self, id: &str) -> f64 {
        self.entry(id).map_or(0., History::resume)
    }
    pub fn record(&mut self, mut point: History) {
        if !point.valid() {
            return;
        }
        let log = &mut self.portable_state.history;
        if let Some(i) = log.iter().position(|h| h.id == point.id) {
            let old = log.remove(i);
            point.completed |= old.completed;
        }
        if log.len() >= 10000 {
            log.remove(0);
        }
        log.push(point);
    }
    pub fn mark(&mut self, id: &str, now: i64) {
        let log = &mut self.portable_state.history;
        let mut h = log
            .iter()
            .position(|h| h.id == id)
            .map(|i| log.remove(i))
            .unwrap_or_else(|| History {
                id: id.to_owned(),
                ..Default::default()
            });
        if h.completed {
            let Some(kept) = h.resume_at.take().filter(|s| *s >= 30.) else {
                return;
            };
            h.seconds = kept;
            h.completed = false;
        } else {
            h.resume_at = (h.resume() > 0.).then_some(h.seconds);
            h.completed = true;
            h.seconds = h.duration;
        }
        h.updated = stamp(now);
        self.record(h);
    }
    pub fn validate(&self) -> bool {
        let state = &self.portable_state;
        let prefs = &self.preferences;
        let language = |s: &str| {
            matches!(s, "auto" | "original" | "off")
                || (2..=3).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase())
                || {
                    let parts: Vec<_> = s.split('-').collect();
                    (2..=3).contains(&parts.len())
                        && (2..=3).contains(&parts[0].len())
                        && parts[0].bytes().all(|b| b.is_ascii_lowercase())
                        && parts[1..].iter().all(|p| {
                            (2..=8).contains(&p.len())
                                && p.bytes().all(|b| b.is_ascii_alphanumeric())
                        })
                }
        };
        if !valid_id(&self.id)
            || !name(&self.name)
            || !bounded(&self.allowed, 100000)
            || !bounded(&self.hidden, 100000)
            || self.hidden_groups.len() > 5000
            || !self
                .hidden_groups
                .iter()
                .all(|g| valid_id(&g.source) && readable(&g.name, 256))
            || !(1.0..=1.6).contains(&prefs.text_scale)
            || prefs.available_minutes > 1440
            || prefs.home_sections.len() > 7
            || !unique(prefs.home_sections.iter().map(String::as_str))
            || !prefs.home_sections.iter().all(|s| {
                matches!(
                    s.as_str(),
                    "continue"
                        | "followed"
                        | "favorites"
                        | "recent"
                        | "live"
                        | "collections"
                        | "smart"
                )
            })
            || !language(&state.audio_preferences.audio_language)
            || !language(&state.audio_preferences.subtitle_language)
            || !matches!(
                state.audio_preferences.subtitle_mode.as_str(),
                "auto" | "off" | "forced" | "always"
            )
        {
            return false;
        }
        let valid_kind = |k: &str| matches!(k, "live" | "movie" | "series");
        for (n, lists) in [
            &self.collections,
            &state.favorite_lists,
            &state.dock_sections,
        ]
        .into_iter()
        .enumerate()
        {
            if lists.len() > 500 || !unique(lists.iter().map(|l| l.id.as_str())) {
                return false;
            }
            for l in lists {
                if l.ids.order.len() != l.ids.index.len()
                    || !name(&l.name)
                    || !bounded(&l.ids.index, if n == 0 { 10000 } else { 100000 })
                    || l.symbol.as_ref().is_some_and(|s| !readable(s, 80))
                    || n != 2 && (l.symbol.is_some() || l.parent.is_some())
                    || n != 1 && (l.kind.is_some() || l.is_default.is_some())
                    || n == 1
                        && (l.is_default.is_none() || !l.kind.as_deref().is_some_and(valid_kind))
                {
                    return false;
                }
                let mut parent = l.parent.as_ref();
                let mut depth = 1;
                while let Some(p) = parent {
                    let Some(f) = lists.iter().find(|f| &f.id == p) else {
                        return false;
                    };
                    depth += 1;
                    if depth > 4 {
                        return false;
                    }
                    parent = f.parent.as_ref();
                }
            }
        }
        if state.history.len() > 10000
            || !unique(state.history.iter().map(|h| h.id.as_str()))
            || !state.history.iter().all(History::valid)
        {
            return false;
        }
        if self.overrides.len() > 10000
            || !unique(self.overrides.iter().map(|o| o.id.as_str()))
            || !self.overrides.iter().all(|o| {
                o.title.as_ref().is_none_or(|s| readable(s, 256))
                    && o.synopsis.as_ref().is_none_or(|s| readable(s, 10000))
                    && o.artwork.as_ref().is_none_or(|s| public_art(s))
                    && o.tmdb.as_ref().is_none_or(|id| {
                        !id.starts_with('0')
                            && !id.is_empty()
                            && id.len() <= 10
                            && id.bytes().all(|b| b.is_ascii_digit())
                    })
            })
        {
            return false;
        }
        if self.followed_series.len() > 2000
            || !unique(self.followed_series.iter().map(|f| f.id.as_str()))
            || !self.followed_series.iter().all(|f| {
                valid_id(&f.source)
                    && readable(&f.name, 256)
                    && bounded(&f.episodes, 10000)
                    && f.new.is_subset(&f.episodes)
                    && f.observed
                        .as_ref()
                        .is_none_or(|s| DateTime::parse_from_rfc3339(s).is_ok())
            })
        {
            return false;
        }
        self.smart_shelves.len() <= 100
            && unique(self.smart_shelves.iter().map(|s| s.id.as_str()))
            && self.smart_shelves.iter().all(|s| {
                let q = &s.query;
                name(&s.name)
                    && valid_kind(&s.kind)
                    && matches!(s.order.as_str(), "provider" | "recent" | "name")
                    && s.source.as_ref().is_none_or(|v| valid_id(v))
                    && s.language_codes.as_ref().is_none_or(|v| {
                        v.len() <= 60
                            && v.iter().all(|s| {
                                s == "unclassified"
                                    || (2..=3).contains(&s.len())
                                        && s.bytes().all(|b| b.is_ascii_alphabetic())
                            })
                    })
                    && readable(&q.text, 256)
                    && readable(&q.genre, 100)
                    && readable(&q.person, 100)
                    && matches!(q.watched.as_str(), "any" | "seen" | "unseen" | "progress")
                    && q.min_year.unwrap_or(1800) >= 1800
                    && q.max_year.unwrap_or(2199) <= 2199
                    && q.min_year.unwrap_or(1800) <= q.max_year.unwrap_or(2199)
                    && q.min_minutes.unwrap_or(1) >= 1
                    && q.min_minutes.unwrap_or(1) <= q.max_minutes.unwrap_or(1440)
                    && q.max_minutes.unwrap_or(1440) <= 1440
            })
    }
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(default, deny_unknown_fields)]
pub struct Connection {
    pub timeout: u32,
    pub stall: u32,
    pub attempts: usize,
    pub live: bool,
    pub vod: bool,
    pub bitrate: u32,
    pub live_minutes: u32,
}
impl Default for Connection {
    fn default() -> Self {
        Self {
            timeout: 20,
            stall: 20,
            attempts: 6,
            live: true,
            vod: true,
            bitrate: 0,
            live_minutes: 15,
        }
    }
}
impl Connection {
    pub fn retry(&self, live: bool, attempt: usize) -> bool {
        if live {
            self.live
        } else {
            self.vod && attempt < self.attempts.min(6)
        }
    }
    pub fn accepts_level(&self, height: u32, bitrate: u32, cap: u32) -> bool {
        (cap == 0 || height <= cap)
            && (self.bitrate == 0 || bitrate <= self.bitrate.saturating_mul(1_000_000))
    }
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(default, deny_unknown_fields)]
pub struct Appearance {
    pub connection: Connection,
    pub muted: bool,
    pub resume: bool,
    pub wait_play: bool,
    pub back_dock: bool,
    pub order: Vec<String>,
    pub position: String,
    pub theme: String,
    pub screens: BTreeMap<String, crate::studio::Scope>,
    pub zoom: String,
    pub look: String,
    pub effect: String,
    pub last_room: String,
    pub selection: String,
    pub subtitles: String,
    pub lang: String,
    pub online_facts: bool,
    pub online_clips: bool,
    pub online_logos: bool,
    pub quality: String,
    pub cache: u32,
    pub engine: String,
    pub resolution: String,
    pub volume: u8,
    pub auto_next: bool,
    pub logos: bool,
    pub layout: String,
    pub remote: bool,
    pub frequency: String,
    pub auto_open: bool,
    pub autoplay: bool,
    pub labels: BTreeMap<String, String>,
    pub show_recent: bool,
    pub recent_count: usize,
    pub delay: u32,
    pub preview_seconds: u32,
    pub dock_visible: bool,
    pub backdrop: String,
    pub horizontal: bool,
    pub bindings: BTreeMap<String, String>,
    pub device: String,
    pub graphics: String,
    pub glass: bool,
    pub fluid: bool,
    pub versions: BTreeMap<String, String>,
    pub tracks: BTreeMap<String, String>,
    pub routes: crate::broadcast::Routes,
    pub regions: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub category_orders: BTreeMap<String, dock_core::sidebar::CategoryOrder>,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub list_pins: BTreeSet<String>,
    pub remembered: BTreeMap<String, String>,
    pub searches: Vec<String>,
    pub orders: BTreeMap<String, String>,
    pub step: u32,
}
impl Appearance {
    /// Only successful searches are kept, locally and separately for each viewer.
    pub fn record_search(&mut self, value: &str) -> bool {
        let term = value.trim();
        if term.chars().count() < 2
            || !readable(term, 256)
            || term.chars().any(char::is_control)
            || self.searches.first().is_some_and(|s| s == term)
        {
            return false;
        }
        let key = fold(term);
        self.searches.retain(|s| fold(s) != key);
        self.searches.insert(0, term.into());
        self.searches.truncate(6);
        true
    }

    // All imported and stored choices must refer to a theme in the original Web catalogue.
    pub fn restore_web_theme(&mut self) -> bool {
        let mut changed = false;
        if !SKINS.iter().any(|(key, _)| *key == self.theme) {
            self.theme = "glass".to_owned();
            changed = true
        }
        for options in self.screens.values_mut() {
            if !options.theme.is_empty() && !SKINS.iter().any(|(key, _)| *key == options.theme) {
                options.theme.clear();
                changed = true
            }
        }
        changed
    }
}
impl Default for Appearance {
    fn default() -> Self {
        Self {
            connection: Connection::default(),
            muted: false,
            resume: true,
            wait_play: false,
            back_dock: false,
            order: MODES.map(String::from).to_vec(),
            position: "bottom".into(),
            theme: "glass".into(),
            screens: BTreeMap::new(),
            zoom: "normal".into(),
            look: "halo".into(),
            effect: "normal".into(),
            last_room: "home".into(),
            selection: "#ff3338".into(),
            subtitles: "off".into(),
            lang: "system".into(),
            online_facts: false,
            online_clips: false,
            online_logos: false,
            quality: "auto".into(),
            cache: 18,
            engine: "auto".into(),
            resolution: "fit".into(),
            volume: 80,
            auto_next: true,
            logos: true,
            layout: "grid".into(),
            remote: false,
            frequency: "1".into(),
            auto_open: true,
            autoplay: false,
            labels: BTreeMap::new(),
            show_recent: false,
            recent_count: 3,
            delay: 1,
            preview_seconds: 1,
            dock_visible: false,
            backdrop: "default".into(),
            horizontal: false,
            bindings: BTreeMap::new(),
            device: "keyboard".into(),
            graphics: "auto".into(),
            glass: true,
            fluid: false,
            versions: BTreeMap::new(),
            tracks: BTreeMap::new(),
            routes: Default::default(),
            regions: BTreeMap::new(),
            category_orders: BTreeMap::new(),
            list_pins: BTreeSet::new(),
            remembered: BTreeMap::new(),
            searches: Vec::new(),
            orders: BTreeMap::new(),
            step: 15,
        }
    }
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Family {
    pub active: usize,
    pub profiles: Vec<Profile>,
    pub options: BTreeMap<String, Appearance>,
    /// One edit only, never persisted or shared with a different profile.
    #[serde(skip)]
    pub(crate) previous: Option<Box<Profile>>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Backup {
    format: String,
    schema_version: u32,
    exported_at: String,
    profiles: Vec<Profile>,
}
impl Default for Family {
    fn default() -> Self {
        Self {
            active: 0,
            profiles: vec![Profile {
                id: "principal".into(),
                name: "Principal".into(),
                ..Default::default()
            }],
            options: BTreeMap::new(),
            previous: None,
        }
    }
}
impl Family {
    pub fn me(&self) -> &Profile {
        &self.profiles[self.active]
    }
    pub fn me_mut(&mut self) -> &mut Profile {
        // A later edit (including a new playback position) supersedes undo.
        self.previous = None;
        &mut self.profiles[self.active]
    }
    pub fn edit(&mut self, changed: Profile) {
        let previous = std::mem::replace(self.me_mut(), changed);
        if !previous.is_child {
            self.previous = Some(Box::new(previous));
        }
    }
    pub fn can_undo(&self) -> bool {
        !self.me().is_child && self.previous.as_ref().is_some_and(|p| p.id == self.me().id)
    }
    pub fn undo(&mut self) -> bool {
        if !self.can_undo() {
            return false;
        }
        let profile = self.previous.take().unwrap();
        *self.me_mut() = *profile;
        true
    }
    pub fn options(&mut self) -> &mut Appearance {
        let id = self.me().id.clone();
        self.options.entry(id).or_default()
    }
    pub fn valid(&self) -> bool {
        self.active < self.profiles.len()
            && self.profiles.len() <= MAX_PROFILES
            && self.profiles.iter().any(|p| !p.is_child)
            && unique(self.profiles.iter().map(|p| p.id.as_str()))
            && self.profiles.iter().all(Profile::validate)
    }
    pub fn backup(&self, now: i64) -> Result<String, &'static str> {
        if !self.valid() {
            return Err("Profil invalide.");
        }
        let raw = serde_json::to_string(&Backup {
            format: VERSION.into(),
            schema_version: 1,
            exported_at: stamp(now),
            profiles: self.profiles.clone(),
        })
        .map_err(|_| "Export impossible.")?;
        if raw.len() > MAX_BACKUP {
            return Err("La sauvegarde dépasse 2 Mio.");
        }
        dock_core::portable::preview(raw.as_bytes()).map_err(|_| "Sauvegarde incompatible.")?;
        Ok(raw)
    }
    pub fn restore(raw: &str) -> Result<Self, &'static str> {
        let error = "Format ou contenu de sauvegarde invalide.";
        if raw.len() > MAX_BACKUP {
            return Err("La sauvegarde dépasse 2 Mio.");
        }
        let checked = dock_core::portable::preview(raw.as_bytes()).map_err(|_| error)?;
        let doc: Backup = serde_json::from_value(checked).map_err(|_| error)?;
        if doc.format != VERSION
            || doc.schema_version != 1
            || DateTime::parse_from_rfc3339(&doc.exported_at).is_err()
        {
            return Err(error);
        }
        let active = doc.profiles.iter().position(|p| !p.is_child).ok_or(error)?;
        let group = Family {
            profiles: doc.profiles,
            active,
            options: BTreeMap::new(),
            previous: None,
        };
        if !group.valid() {
            return Err(error);
        }
        Ok(group)
    }
}
pub fn due(age: f64, mode: &str, launch: bool) -> bool {
    if age < -60000. {
        return true;
    }
    match mode {
        "manual" => false,
        "launch" => launch,
        "3" => age >= 259200000.,
        _ => age >= 86400000.,
    }
}

/// A declined import must not accidentally activate the same provider's items.
const INERT: &str = "00000000-0000-0000-0000-000000000000";
impl Family {
    fn remap(&mut self, mut alias: impl FnMut(&str) -> String) {
        fn map_id(s: &mut String, f: &mut impl FnMut(&str) -> String) {
            if let Some((a, t)) = s.split_once(':') {
                if a != "unresolved" {
                    *s = format!("{}:{t}", f(a))
                }
            }
        }
        fn map_set(s: &mut BTreeSet<String>, f: &mut impl FnMut(&str) -> String) {
            *s = std::mem::take(s)
                .into_iter()
                .map(|mut id| {
                    map_id(&mut id, f);
                    id
                })
                .collect();
        }
        for p in &mut self.profiles {
            map_set(&mut p.allowed, &mut alias);
            map_set(&mut p.hidden, &mut alias);
            for row in &mut p.hidden_groups {
                row.source = alias(&row.source)
            }
            for l in p
                .collections
                .iter_mut()
                .chain(&mut p.portable_state.favorite_lists)
                .chain(&mut p.portable_state.dock_sections)
            {
                for id in &mut l.ids.order {
                    map_id(id, &mut alias);
                }
                l.ids.index = l.ids.order.iter().cloned().collect();
            }
            for f in &mut p.followed_series {
                map_id(&mut f.id, &mut alias);
                f.source = alias(&f.source);
                map_set(&mut f.episodes, &mut alias);
                map_set(&mut f.new, &mut alias)
            }
            for c in &mut p.overrides {
                map_id(&mut c.id, &mut alias)
            }
            for s in &mut p.smart_shelves {
                if let Some(source) = &mut s.source {
                    *source = alias(source)
                }
            }
            for h in &mut p.portable_state.history {
                map_id(&mut h.id, &mut alias);
                if let Some(id) = &mut h.series_id {
                    map_id(id, &mut alias)
                }
            }
        }
    }
    pub fn aliases(&self) -> BTreeSet<String> {
        let mut result = BTreeSet::new();
        self.clone().remap(|a| {
            if a != INERT {
                result.insert(a.to_owned());
            }
            a.to_owned()
        });
        result
    }
    #[cfg(any(test, feature = "smoke"))]
    pub fn paired(self, source: &str, selected: &str) -> Result<Self, &'static str> {
        self.associate(&[(source.to_owned(), selected.to_owned())])
    }
    /// Pair simultaneously, so A→B and B→A cannot cross or overwrite references.
    pub fn associate(mut self, pairs: &[(String, String)]) -> Result<Self, &'static str> {
        let aliases = self.aliases();
        let mut map = BTreeMap::new();
        let mut reserved = BTreeSet::new();
        for (local, selected) in pairs {
            let local = local.to_ascii_lowercase();
            if local.is_empty() || !reserved.insert(local) {
                return Err("Choix de source invalide.");
            }
            if selected.is_empty() {
                continue;
            }
            if !aliases.contains(selected) {
                return Err("Choix de source invalide.");
            }
        }
        for (local, selected) in pairs.iter().filter(|(_, selected)| !selected.is_empty()) {
            if map
                .insert(selected.to_ascii_lowercase(), local.clone())
                .is_some()
            {
                return Err("Chaque source de la sauvegarde doit être associée une seule fois.");
            }
        }
        // Never bind via an accidental UUID match. Retain the distinct identities of
        // detached catalogues so they can be explicitly associated on a later import.
        for alias in aliases {
            let norm = alias.to_ascii_lowercase();
            if reserved.contains(&norm) && !map.contains_key(&norm) {
                let digest = format!(
                    "{:x}",
                    Sha256::digest(format!("dock-iptv-detached-source-v1:{norm}").as_bytes())
                );
                let detached = format!(
                    "{}-{}-{}-{}-{}",
                    &digest[..8],
                    &digest[8..12],
                    &digest[12..16],
                    &digest[16..20],
                    &digest[20..32]
                );
                if reserved.contains(&detached) {
                    return Err("Conflit entre des références de la sauvegarde.");
                }
                map.insert(norm, detached);
            }
        }
        self.remap(|a| {
            map.get(&a.to_ascii_lowercase())
                .cloned()
                .unwrap_or_else(|| a.into())
        });
        if !self.valid() {
            return Err("Conflit entre des références de la sauvegarde.");
        }
        Ok(self)
    }
}
pub fn episode_numbers(item: &Item) -> (Option<u32>, Option<u32>) {
    let season = item
        .group
        .rsplit_once(" · Saison ")
        .and_then(|(_, s)| s.parse().ok());
    let episode = item
        .title
        .split_whitespace()
        .next()
        .and_then(|s| s.strip_prefix('E'))
        .and_then(|s| s.parse().ok())
        .or_else(|| {
            item.title
                .strip_prefix("Épisode ")
                .and_then(|s| s.parse().ok())
        });
    (season, episode)
}
pub fn natural_key(text: &str) -> String {
    let mut key = String::new();
    let text = fold(text);
    let mut s = text.as_str();
    while !s.is_empty() {
        let digit = s.as_bytes()[0].is_ascii_digit();
        let n = s
            .find(|c: char| c.is_ascii_digit() != digit)
            .unwrap_or(s.len());
        let token = &s[..n];
        s = &s[n..];
        if digit {
            let d = token.trim_start_matches('0');
            key.push_str(&format!("0{:08x}{d}", d.len()));
        } else {
            key.push_str(token)
        }
    }
    key
}
pub fn minutes(detail: &str) -> Option<u16> {
    let s = detail.to_ascii_lowercase();
    let units: Vec<_> = s
        .split(|c: char| !c.is_ascii_alphanumeric() && c != ':')
        .filter(|s| !s.is_empty())
        .collect();
    for (i, &token) in units.iter().enumerate() {
        let next = units.get(i + 1).copied().unwrap_or_default();
        let result = if token.contains(':') {
            let parts = token
                .split(':')
                .map(|s| s.parse::<u32>())
                .collect::<Result<Vec<_>, _>>()
                .ok();
            match parts.as_deref() {
                Some([h, m, s]) if *h <= 24 && *m < 60 && *s < 60 => {
                    Some(h * 60 + m + u32::from(*s > 0))
                }
                Some([m, s]) if *m <= 1440 && *s < 60 => Some(*m + u32::from(*s > 0)),
                _ => None,
            }
        } else if let Some((h, m)) = token.split_once('h') {
            h.parse::<u32>().ok().filter(|h| *h <= 24).and_then(|h| {
                let m = if m.is_empty() {
                    next.parse().unwrap_or(0)
                } else {
                    m.trim_end_matches("min").parse::<u32>().ok()?
                };
                (m < 60).then(|| h * 60 + m)
            })
        } else if next == "h" {
            token
                .parse::<u32>()
                .ok()
                .filter(|h| *h <= 24)
                .and_then(|h| {
                    let m = units
                        .get(i + 2)
                        .and_then(|m| m.parse::<u32>().ok())
                        .unwrap_or_default();
                    (m < 60).then(|| h * 60 + m)
                })
        } else if matches!(next, "min" | "mn" | "minutes" | "minute") {
            token.parse::<u32>().ok()
        } else {
            token.strip_suffix("min").and_then(|s| s.parse().ok())
        };
        if let Some(v) = result.filter(|n| (1..=1440).contains(n)) {
            return Some(v as u16);
        }
    }
    None
}
pub fn year(detail: &str) -> Option<u16> {
    detail
        .split(|c: char| !c.is_ascii_digit())
        .filter(|v| v.len() == 4)
        .filter_map(|s| s.parse().ok())
        .find(|n| (1800..=2199).contains(n))
}
fn any() -> String {
    "any".into()
}
impl Query {
    pub fn normalized(mut self) -> Self {
        self.text = fold(self.text.trim());
        self.genre = fold(self.genre.trim());
        self.person = fold(self.person.trim());
        self
    }
    pub fn accepts(&self, haystack: &str, history: Option<&History>) -> bool {
        if !self
            .text
            .split_whitespace()
            .all(|word| haystack.contains(word))
            || !haystack.contains(&self.genre)
            || !haystack.contains(&self.person)
        {
            return false;
        }
        let seen = history
            .is_some_and(|h| h.completed || h.duration > 0. && h.seconds / h.duration >= 0.95);
        if match self.watched.as_str() {
            "progress" => !history.is_some_and(|h| h.resume() > 0.),
            "seen" => !seen,
            "unseen" => seen,
            _ => false,
        } {
            return false;
        }
        if (self.min_year.is_some() || self.max_year.is_some())
            && !year(haystack).is_some_and(|n| {
                n >= self.min_year.unwrap_or(1800) && n <= self.max_year.unwrap_or(2199)
            })
        {
            return false;
        }
        if (self.min_minutes.is_some() || self.max_minutes.is_some())
            && !minutes(haystack).is_some_and(|n| {
                n >= self.min_minutes.unwrap_or(1) && n <= self.max_minutes.unwrap_or(1440)
            })
        {
            return false;
        }
        true
    }
}
/// A guide identifier is mandatory for live channels. For movies, the year
/// must come from the provider or an explicit tag, never from "2160p" or a
/// title like "1984". Retain words inside names and distinct cuts.
pub fn work_key(it: &Item) -> Option<String> {
    let live = it.kind == Kind::Live;
    if live && it.guide_id.trim().is_empty()
        || !live && (it.kind != Kind::Movie || it.id.starts_with("episode-"))
        || it.title.len() > 800
    {
        return None;
    }
    let mut date = it.year.filter(|v| (1800..=2199).contains(v));
    if !live && date.is_none() && !it.title.contains(['(', '[']) {
        return None;
    }
    let mut parts = Vec::new();
    let mut explicit = false;
    let mut split = false;
    let mut tagged = false;
    let mut full_caps = None;
    for raw in it.title.split_inclusive(|c: char| !c.is_alphanumeric()) {
        let term = raw.trim_end_matches(|c: char| !c.is_alphanumeric());
        if !term.is_empty() {
            let word = fold(term);
            if !live && tagged && term.len() == 4 {
                if let Ok(y @ 1800..=2199) = term.parse::<u16>() {
                    if explicit || date.is_some_and(|known| known != y) {
                        return None;
                    }
                    date = Some(y);
                    explicit = true;
                    tagged = false;
                    continue;
                }
            }
            if matches!(word.as_str(), "episode" | "saison" | "season")
                || word
                    .strip_prefix('s')
                    .and_then(|v| v.split_once('e'))
                    .is_some_and(|(s, e)| s.parse::<u16>().is_ok() && e.parse::<u16>().is_ok())
            {
                return None;
            }
            let technical = match word.as_str() {
                "english" | "french" => {
                    split
                        || term.bytes().all(|c| c.is_ascii_uppercase())
                            && !*full_caps
                                .get_or_insert_with(|| it.title == it.title.to_uppercase())
                }
                "fr" | "en" | "es" | "it" | "de" | "pt" | "nl" | "pl" | "tr" | "ar" | "uk"
                | "ru" | "ja" | "ko" | "zh" => {
                    tagged
                        || parts.is_empty()
                            && it
                                .title
                                .trim_start_matches(['[', '|'])
                                .get(term.len()..)
                                .is_some_and(|s| {
                                    s.trim_start().starts_with([']', '|', '-', ':', '–', '—'])
                                })
                }
                _ => matches!(
                    word.as_str(),
                    "4k" | "uhd"
                        | "fhd"
                        | "hd"
                        | "sd"
                        | "hdr"
                        | "hdr10"
                        | "dv"
                        | "2160p"
                        | "1080p"
                        | "720p"
                        | "480p"
                        | "hevc"
                        | "h264"
                        | "h265"
                        | "x264"
                        | "x265"
                        | "avc"
                        | "bluray"
                        | "bdrip"
                        | "webrip"
                        | "webdl"
                        | "vf"
                        | "vff"
                        | "vfq"
                        | "vo"
                        | "vost"
                        | "vostfr"
                        | "multi"
                        | "truefrench"
                        | "aac"
                        | "ac3"
                        | "dts"
                        | "atmos"
                ),
            };
            parts.push((word, technical));
            split = false;
        }
        match raw.chars().last() {
            Some('(' | '[') => tagged = true,
            Some(')' | ']') => tagged = false,
            Some('|' | '–' | '—' | '-') => split = true,
            _ => (),
        }
    }
    let from = parts.iter().position(|v| !v.1)?;
    let to = parts.iter().rposition(|v| !v.1)?;
    let words = parts[from..=to]
        .iter()
        .map(|(w, _)| w.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    if live {
        Some(format!(
            "live:{}:{}:{words}",
            it.guide_id.trim(),
            fold(&it.group)
        ))
    } else {
        Some(format!("movie:{}:{words}", date?))
    }
}
/// Keep the profile choice independent of the provider's row order. No
/// programme title or guide ID is persisted in clear text.
pub fn version_key(scope: &str, it: &Item) -> Option<String> {
    let identity = work_key(it)?;
    Some(format!(
        "{scope}:version-{:x}",
        Sha256::digest(identity.as_bytes())
    ))
}

pub fn level(label: &str) -> u32 {
    let s = label.to_ascii_lowercase();
    if s.contains("2160") || s.contains("4k") || s.contains("uhd") {
        2160
    } else if s.contains("1080") || s.contains("fhd") {
        1080
    } else if s.contains("720") || s.contains("hd") {
        720
    } else if s.contains("480") || s.contains("sd") {
        480
    } else {
        0
    }
}
pub fn resolve_language(preference: &str, browser: impl FnOnce() -> Vec<String>) -> &'static str {
    fn shipped(locale: &str) -> Option<&'static str> {
        match locale
            .split(['-', '_'])
            .next()?
            .to_ascii_lowercase()
            .as_str()
        {
            "fr" => Some("fr"),
            "en" => Some("en"),
            _ => None,
        }
    }
    shipped(preference)
        .or_else(|| browser().iter().find_map(|s| shipped(s)))
        .unwrap_or("en")
}
