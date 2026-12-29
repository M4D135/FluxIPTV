//! Profile state lives in private app storage, separate from the encrypted
//! provider snapshots. A child only sees material granted by an adult.
pub mod choices;
pub mod regions;
pub mod sidebar;
use super::browse::Browser;
use dock_core::{Item, Kind};
use dock_playback::Library;
use ring::{
    pbkdf2,
    rand::{SecureRandom, SystemRandom},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    num::NonZeroU32,
    path::Path,
};
pub type Set = BTreeSet<String>;
#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Engine {
    #[default]
    Auto,
    Hardware,
    Software,
    Android,
}
impl Engine {
    // The VLC sharpen filter requires CPU frames. Never let a saved VOD
    // preference switch live TV from hardware to software decoding.
    pub fn vlc_options(self, kind: Kind, enhance: bool) -> (bool, bool, bool) {
        let sharpen = enhance && kind != Kind::Live;
        (
            self != Self::Software && !sharpen,
            self == Self::Hardware && !sharpen,
            sharpen,
        )
    }

    pub fn automatic_retry(self, attempt: u8, live: bool, rendered: bool, relay: bool) -> Self {
        // After a working live decoder, give the larger network cache one
        // chance before forcing software decoding on a low-power TV box.
        if live && !relay && self == Self::Auto && attempt == 1 && rendered {
            Self::Auto
        } else if attempt == 1 || relay || (live && self == Self::Auto) {
            Self::Software
        } else {
            Self::Android
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Auto => Self::Hardware,
            Self::Hardware => Self::Software,
            Self::Software => Self::Android,
            Self::Android => Self::Auto,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "Automatique",
            Self::Hardware => "VLC matériel",
            Self::Software => "VLC logiciel",
            Self::Android => "Android",
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub engine: Engine,
    pub cache: u32,
    pub speed: u32,
    pub subtitle_delay: i32,
    pub audio: String,
    pub sub: String,
    pub sub_mode: String,
    pub spdif: bool,
    pub relay: bool,
    /// Zero still means off in profiles saved by earlier versions.
    pub preview_delay: u8,
    pub preview_interval: u8,
    pub quality: u8,
    pub language: u8,
    pub timeout: u8,
    pub glass: bool,
    pub horizontal: bool,
    pub red: u8,
    pub remote: crate::remote::Remote,
    pub visuals: bool,
    pub dock_visible: bool,
    pub dock_top: bool,
    pub dock_side: u8,
    pub dock_look: u8,
    pub dock_resume: bool,
    pub dock_recent: u8,
    pub art: u8,
    pub selection: u8,
    pub magnify: u8,
    pub zoom: u8,
    pub theme: u8,
    pub looks: [crate::scene::studio::Look; 8],
    pub trailers: bool,
    pub film_facts: bool,
    pub size: u8,
    pub contrast: bool,
    pub no_motion: bool,
    pub autoplay: bool,
    pub offer_resume: bool,
    pub start_playing: bool,
    pub unlimited_live: bool,
    pub muted: bool,
    pub private: bool,
    pub spoilers: bool,
    pub diagnose: bool,
    pub auto_sync: bool,
    pub sleep: u32,
    pub minutes: u32,
    pub skip: u32,
}
impl Settings {
    pub fn level(&self) -> u8 {
        if self.quality > 2 {
            crate::quality::automatic()
        } else {
            self.quality
        }
    }
    pub fn custom_graphics(&self) -> bool {
        let fluid = self.level() == 2;
        self.glass == fluid || self.no_motion != fluid
    }
    pub fn toggle_glass(&mut self) {
        self.quality = self.level();
        self.glass = !self.glass;
    }
    pub fn toggle_motion(&mut self) {
        self.quality = self.level();
        self.no_motion = !self.no_motion;
    }
    pub fn interval(&self) -> u8 {
        match (self.preview_delay, self.preview_interval) {
            (0, n @ (1 | 3 | 5 | 10)) | (n @ (1 | 3 | 5 | 10), _) => n,
            _ => 1,
        }
    }
    pub fn enable_preview(&mut self, enabled: bool) {
        self.preview_interval = self.interval();
        self.preview_delay = if enabled { self.preview_interval } else { 0 };
    }
    pub fn cycle_interval(&mut self) {
        self.move_interval(choices::Direction::Next);
    }
    pub fn preset(&mut self, quality: u8) {
        self.quality = quality;
        let fluid = self.level() == 2;
        self.glass = !fluid;
        self.no_motion = fluid;
        self.enable_preview(!fluid);
    }
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            engine: Engine::Auto,
            cache: 1500,
            speed: 100,
            subtitle_delay: 0,
            audio: "auto".into(),
            sub: "auto".into(),
            sub_mode: "auto".into(),
            spdif: false,
            relay: false,
            preview_delay: if crate::quality::automatic() == 2 {
                0
            } else {
                1
            },
            preview_interval: 1,
            quality: 3,
            language: 0,
            timeout: 20,
            glass: crate::quality::automatic() != 2,
            horizontal: false,
            red: 0,
            remote: Default::default(),
            visuals: true,
            dock_visible: false,
            dock_top: false,
            dock_side: 0,
            dock_look: 0,
            dock_resume: true,
            dock_recent: 3,
            art: 0,
            selection: 0,
            magnify: 2,
            zoom: 0,
            theme: 0,
            looks: Default::default(),
            trailers: true,
            film_facts: true,
            size: 100,
            contrast: false,
            no_motion: crate::quality::automatic() == 2,
            autoplay: true,
            offer_resume: true,
            start_playing: true,
            unlimited_live: false,
            muted: false,
            private: false,
            spoilers: false,
            diagnose: false,
            auto_sync: true,
            sleep: 0,
            minutes: 0,
            skip: 15,
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Section {
    Dock,
    Collection,
    Favorites(Kind),
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Folder {
    pub section: Section,
    pub name: String,
    pub ids: Vec<String>,
    pub parent: Option<usize>,
}
impl Folder {
    pub fn toggle(&mut self, id: &str) {
        if self.ids.iter().any(|s| s == id) {
            self.ids.retain(|s| s != id);
        } else if self.ids.len() < 10000 {
            self.ids.push(id.to_string());
        }
    }
}
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Follow {
    pub name: String,
    pub episodes: Set,
    pub new: Set,
    pub initialized: bool,
}
impl Follow {
    pub fn observe(&mut self, items: &[Item]) {
        let ids: Set = items.iter().map(|i| i.id.clone()).collect();
        if self.initialized {
            self.new.retain(|i| ids.contains(i));
            self.new.extend(ids.difference(&self.episodes).cloned());
        }
        self.episodes = ids;
        self.initialized = true;
    }
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Member {
    pub name: String,
    pub child: bool,
    pub library: Library,
    pub settings: Settings,
    pub allowed: Set,
    pub hidden: Set,
    pub groups: BTreeSet<(String, String)>,
    pub follows: BTreeMap<String, Follow>,
    pub folders: Vec<Folder>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub locations: Vec<crate::storage::Location>,
    pub dock: crate::dock::Dock,
    pub titles: BTreeMap<String, String>,
    pub smart: Vec<Rule>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    regions: BTreeMap<String, Vec<String>>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    categories: BTreeMap<String, dock_core::sidebar::CategoryOrder>,
    pub last_live: String,
    pub seen: Set,
    pub versions: Set,
    pub tracks: crate::tracks::Choices,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Rule {
    pub bound: String,
    pub disabled: bool,
    pub name: String,
    pub text: String,
    pub kind: Kind,
    pub language: String,
    pub languages: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub countries: Vec<String>,
    pub criteria: crate::shelves::Criteria,
    pub watched: u8,
    pub sort: u8,
}
impl Member {
    pub fn new(name: &str, child: bool) -> Self {
        Self {
            name: name.into(),
            child,
            library: Library {
                volume: 100,
                ..Default::default()
            },
            ..Default::default()
        }
    }
    pub fn title<'a>(&'a self, item: &'a Item) -> &'a str {
        self.titles.get(&item.id).unwrap_or(&item.title)
    }
    pub fn visible(&self, item: &Item, scope: &str) -> bool {
        (!self.child || self.allowed.contains(&item.id))
            && !self.hidden.contains(&item.id)
            && (self.groups.is_empty()
                || !self.groups.contains(&(scope.into(), item.group.clone())))
    }
    pub fn completed(&self, id: &str) -> bool {
        self.seen.contains(id)
            || self
                .library
                .history
                .get(id)
                .is_some_and(|b| b.length > 0 && b.at >= b.length - b.length / 50)
    }
    pub fn record(&mut self, item: &Item, at: u64, duration: u64, now: u64) {
        if self.settings.private || item.id.is_empty() {
            return;
        }
        if item.kind == Kind::Live {
            self.last_live = item.id.clone();
            return;
        }
        self.library.record(&item.id, at, duration, now);
        if at > 1000 && duration >= at {
            self.seen.remove(&item.id);
        }
    }
    pub fn toggle_seen(&mut self, id: &str) {
        if self.completed(id) {
            self.seen.remove(id);
            self.library.history.remove(id);
        } else {
            self.seen.insert(id.into());
        }
    }
    pub fn resume(&self, id: &str) -> u64 {
        if self.seen.contains(id) || self.settings.private || !self.settings.offer_resume {
            0
        } else {
            self.library.resume(id)
        }
    }
    pub fn purge(&mut self) {
        self.library.history.clear();
        self.tracks = Default::default();
        self.last_live.clear();
        self.seen.clear();
        self.dock.shelf = Default::default();
        if matches!(self.dock.focus.as_ref(),Some(crate::dock::Key::Title(s)) if !self.dock.pins.contains(s))
        {
            self.dock.focus = None;
        }
    }
}
pub fn toggle(set: &mut Set, id: &str) {
    if !set.remove(id) {
        set.insert(id.into());
    }
}
pub fn label(raw: &str) -> Option<String> {
    checked_text(raw, 60)
}
pub fn checked_text(raw: &str, max: usize) -> Option<String> {
    let raw = raw.trim();
    let l = raw.to_ascii_lowercase();
    (!raw.is_empty()
        && raw.chars().count() <= max
        && !raw.chars().any(char::is_control)
        && !raw.contains("://")
        && !["password", "passwd", "token", "api_key", "username"]
            .iter()
            .any(|k| l.contains(&format!("{k}=")) || l.contains(&format!("{k}:"))))
    .then(|| raw.to_string())
}
#[derive(Clone, Default)]
pub struct Selection {
    pub group: String,
    pub languages: Vec<String>,
    pub countries: Vec<String>,
    pub criteria: crate::shelves::Criteria,
    pub sort: u8,
    pub watched: u8,
    pub deck: Deck,
}
#[derive(Clone, Copy, Default, Eq, PartialEq)]
pub enum Deck {
    #[default]
    All,
    Folder(usize),
    Following,
    Recent,
    Hidden,
    Fresh,
}
impl Selection {
    /// Position changes alone do not reorder the ordinary channel or movie grid.
    pub fn affected_by_history(&self, b: &Browser, m: &Member) -> bool {
        b.filter == 5
            || matches!(self.deck, Deck::Recent | Deck::Fresh)
            || self.sort == 2
            || self.watched != 0
            || m.settings.minutes > 0
    }
    pub fn refine(&self, b: &mut Browser, p: &Member, scope: &str) {
        if b.episodes {
            return;
        }
        b.region_label = self.region_label(b.filter, p.settings.language);
        b.region_codes[0].clone_from(&self.languages);
        b.region_codes[1].clone_from(&self.countries);
        let folder = if let Deck::Folder(i) = self.deck {
            p.folders.get(i)
        } else {
            None
        };
        let rank: BTreeMap<&str, usize> = folder
            .into_iter()
            .flat_map(|f| f.ids.iter().enumerate().map(|(i, k)| (k.as_str(), i)))
            .collect();
        let items = &b.catalog.items;
        b.matches.retain(|&i| {
            let it = &items[i];
            let id = &it.id;
            let eligible = match self.deck {
                Deck::Hidden => !p.child && !p.visible(it, scope),
                Deck::Folder(_) => rank.contains_key(id.as_str()),
                Deck::Following => p.follows.contains_key(id),
                Deck::Recent => p.library.history.contains_key(id) || p.seen.contains(id),
                Deck::Fresh => p.follows.get(id).is_some_and(|f| !f.new.is_empty()),
                Deck::All => true,
            };
            if !eligible
                || (self.deck != Deck::Hidden && !p.visible(it, scope))
                || (b.filter == 5 && p.resume(id) == 0)
            {
                return false;
            }
            if !self.group.is_empty() && it.group != self.group
                || !regions::matches(it, &self.languages, &self.countries)
                || !self.criteria.matches(it, p, &b.details)
            {
                return false;
            }
            if let Some(book) = p.library.history.get(id) {
                if p.settings.minutes > 0
                    && book.length.saturating_sub(p.resume(id)) > p.settings.minutes as u64 * 60000
                {
                    return false;
                }
            }
            match self.watched {
                1 => p.completed(id),
                2 => !p.completed(id),
                3 => p.resume(id) > 0,
                _ => true,
            }
        });
        let seen = |i: &usize| {
            std::cmp::Reverse(p.library.history.get(&items[*i].id).map_or(0, |h| h.seen))
        };
        match self.sort {
            1 => b
                .matches
                .sort_by_cached_key(|&i| p.title(&items[i]).to_lowercase()),
            2 => b.matches.sort_by_key(seen),
            3 => b.matches.reverse(),
            // The wire order "recent" is the provider's addition date, not
            // the date that this member last played a title.
            4 => b
                .matches
                .sort_by_key(|&i| std::cmp::Reverse(items[i].added_on)),
            5 => b.matches.sort_by_key(|&i| std::cmp::Reverse(items[i].year)),
            6 => b
                .matches
                .sort_by_key(|&i| std::cmp::Reverse(items[i].rating_milli)),
            _ if folder.is_some() => b.matches.sort_by_key(|&i| rank[items[i].id.as_str()]),
            _ if b.filter == 5 || self.deck == Deck::Recent => b.matches.sort_by_key(seen),
            _ => {}
        }
        // Filter and sort real versions first. Hidden entries stay separate
        // so an adult may independently restore each version.
        if self.deck != Deck::Hidden {
            let mut shown = std::collections::HashSet::new();
            let mut matches = std::mem::take(&mut b.matches);
            matches.retain(|&i| b.movie_group(i).is_none_or(|key| shown.insert(key)));
            b.matches = matches;
        }
        b.selected = b.selected.min(b.matches.len().saturating_sub(1));
    }
    pub fn apply(&self, b: &mut Browser, p: &Member, scope: &str) {
        if b.episodes {
            return;
        }
        let selected = b.matches.get(b.selected).copied();
        b.refresh(&p.library);
        self.refine(b, p, scope);
        // Keep the title, not the ordinal, when sorting or closing a detail.
        if let Some(i) = selected.filter(|i| b.matches.get(b.selected) != Some(i)) {
            if let Some(position) = b.work_position(i) {
                b.selected = position
            }
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
struct Lock {
    salt: [u8; 16],
    hash: [u8; 32],
    failed: u8,
    retry: u64,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct House {
    pub current: Member,
    pub others: Vec<Member>,
    pub slot: Option<u8>,
    pub names: BTreeMap<u8, String>,
    pin: Option<Lock>,
}
impl Default for House {
    fn default() -> Self {
        Self {
            current: Member::new("Maison", false),
            others: Vec::new(),
            slot: None,
            names: BTreeMap::new(),
            pin: None,
        }
    }
}
const ITER: NonZeroU32 = NonZeroU32::new(210000).unwrap();
impl House {
    pub fn protected(&self) -> bool {
        self.pin.is_some()
    }
    pub fn set_pin(&mut self, pin: &str) -> bool {
        if self.current.child
            || !(4..=8).contains(&pin.len())
            || !pin.bytes().all(|b| b.is_ascii_digit())
        {
            return false;
        }
        let mut lock = Lock {
            salt: [0; 16],
            hash: [0; 32],
            failed: 0,
            retry: 0,
        };
        if SystemRandom::new().fill(&mut lock.salt).is_err() {
            return false;
        }
        pbkdf2::derive(
            pbkdf2::PBKDF2_HMAC_SHA256,
            ITER,
            &lock.salt,
            pin.as_bytes(),
            &mut lock.hash,
        );
        self.pin = Some(lock);
        true
    }
    pub fn switch(&mut self, n: usize, pin: &str, now: u64) -> Result<(), String> {
        let Some(next) = self.others.get_mut(n) else {
            return Err("Profil absent.".into());
        };
        if self.current.child {
            let lock = self.pin.as_mut().ok_or("Code parental absent.")?;
            if now < lock.retry {
                return Err(format!("Réessayez dans {} s.", lock.retry - now));
            }
            if pbkdf2::verify(
                pbkdf2::PBKDF2_HMAC_SHA256,
                ITER,
                &lock.salt,
                pin.as_bytes(),
                &lock.hash,
            )
            .is_err()
            {
                lock.failed += 1;
                if lock.failed >= 5 {
                    lock.failed = 0;
                    lock.retry = now.saturating_add(60);
                }
                return Err("Code incorrect.".into());
            }
            lock.failed = 0;
            lock.retry = 0;
        }
        if next.child && self.pin.is_none() {
            return Err("Choisissez un code parental avant de continuer.".into());
        }
        std::mem::swap(&mut self.current, next);
        Ok(())
    }
    pub fn add(&mut self, name: &str, child: bool) -> Result<(), String> {
        if self.current.child || child && !self.protected() {
            return Err("Définissez un code parental.".into());
        }
        let name = label(name).ok_or("Nom invalide.")?;
        if self.others.len() >= 11
            || std::iter::once(&self.current)
                .chain(&self.others)
                .any(|p| p.name.to_lowercase() == name.to_lowercase())
        {
            return Err("Nom déjà pris ou limite de 12 profils atteinte.".into());
        }
        self.others.push(Member::new(&name, child));
        Ok(())
    }
    pub fn open(dir: &Path) -> io::Result<Self> {
        let file = dir.join("profiles.json");
        if file.exists() {
            let value: House = serde_json::from_slice(&fs::read(file)?)?;
            if value.current.child && value.pin.is_none() {
                return Err(io::Error::other("Profil verrouillé."));
            }
            return Ok(value);
        }
        let mut value = Self::default();
        let old = dir.join("library.json");
        if old.exists() {
            value.current.library = serde_json::from_slice(&fs::read(old)?)?;
            value.current.library.volume = 100;
        }
        Ok(value)
    }
    pub fn save(&self, dir: &Path) -> io::Result<()> {
        let t = dir.join("profiles.pending");
        let file = fs::File::create(&t)?;
        {
            use std::io::Write;
            let mut out = io::BufWriter::new(&file);
            serde_json::to_writer(&mut out, self)?;
            out.flush()?;
        }
        file.sync_all()?;
        fs::rename(t, dir.join("profiles.json"))
    }
}
#[cfg(test)]
#[path = "../tests/unit/house.rs"]
mod tests;
