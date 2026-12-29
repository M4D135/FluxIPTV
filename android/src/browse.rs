use dock_core::{Catalog, Item, Kind};
use dock_playback::Library;

#[cfg(test)]
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::time::{Duration, Instant};

// Exactly one completion may replace the catalogue. Dropping this receiver on
// Back also isolates any late result from a subsequent explicit import.
pub type Pending<T> = Option<Receiver<Result<T, String>>>;

pub fn worker<T: Send + 'static>(
    task: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Pending<T> {
    let (send, recv) = channel();
    std::thread::spawn(move || {
        let _ = send.send(task());
    });
    Some(recv)
}

pub fn take_finished<T>(pending: &mut Pending<T>) -> Option<Result<T, String>> {
    let result = match pending.as_ref()?.try_recv() {
        Ok(result) => result,
        Err(TryRecvError::Empty) => return None,
        Err(TryRecvError::Disconnected) => Err("Chargement interrompu.".into()),
    };
    *pending = None;
    Some(result)
}

pub const DEMO: &str = "android.resource://fr.estrasse.flux.rust/raw/mire";
pub const PAGE: usize = 6;
pub const FILTERS: [&str; 6] = ["Tout", "Direct", "Films", "Séries", "Favoris", "Reprendre"];

#[cfg(test)]
pub fn demo() -> Catalog {
    let items = [
        (
            "Mire vidéo hors ligne",
            "H.264   •   2 min   •   sans son",
            Kind::Movie,
        ),
        (
            "Chaîne de démonstration",
            "Direct simulé   •   sans son",
            Kind::Live,
        ),
        (
            "Exemple de série",
            "Deux épisodes de démonstration",
            Kind::Series,
        ),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (name, group, kind))| Item {
        id: format!("demo-{i}"),
        title: name.into(),
        kind,
        group: group.into(),
        url: DEMO.into(),
        ..Default::default()
    })
    .collect();
    Catalog {
        items,
        guide_url: None,
    }
}

#[cfg(test)]
pub fn demo_episodes() -> Vec<Item> {
    (1..=2)
        .map(|i| Item {
            id: format!("example-{i}"),
            kind: Kind::Episode,
            title: format!("S01 · E0{i}   Mire vidéo"),
            url: DEMO.into(),
            group: "Démo hors ligne   •   sans son".into(),
            ..Default::default()
        })
        .collect()
}

// dock-core supplies opaque, provider-scoped IDs. Never save a playback URL.
#[cfg(test)]
pub fn read_library(file: &Path) -> Library {
    std::fs::read(file)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

#[cfg(test)]
pub fn write_library(library: &Library, file: &Path) -> std::io::Result<()> {
    let temp = file.with_extension("tmp");
    std::fs::write(&temp, serde_json::to_vec(library)?)?;
    std::fs::rename(temp, file)
}

#[derive(Default)]
pub struct Browser {
    pub catalog: Catalog,
    pub details: crate::shelves::Details,
    pub extra: Option<(String, Box<dock_core::enrichment::Extra>)>,
    pub toolbar: Option<crate::multiple::Tool>,
    pub batch: crate::multiple::Batch,
    pub versions: dock_core::versions::Versions,
    pub guide_stations: Vec<Item>,
    pub matches: Vec<usize>,
    pub selected: usize,
    pub filter: usize,
    pub region_label: String,
    pub region_codes: [Vec<String>; 2],
    pub query: String,
    pub episodes: bool,
    pub broadcasts: Vec<(i64, i64)>,
    pub sidebar: std::cell::RefCell<Option<crate::scene::Sidebar>>,
}

impl Browser {
    pub fn extra_for(
        &self,
        item: &Item,
        profile: &crate::house::Member,
    ) -> Option<&dock_core::enrichment::Extra> {
        self.extra
            .as_ref()
            .filter(|(id, _)| {
                id == &item.id
                    && !profile.child
                    && !profile.settings.private
                    && profile.settings.film_facts
            })
            .map(|(_, extra)| extra.as_ref())
    }
    // Prepare the filtered list on the loading thread, not once per remote key press.
    pub fn new(catalog: Catalog, episodes: bool) -> Self {
        let matches = (0..catalog.items.len()).collect();
        Self {
            guide_stations: if episodes {
                Vec::new()
            } else {
                crate::epg::station_index(&catalog.items)
            },
            versions: if episodes {
                Default::default()
            } else {
                dock_core::versions::Versions::new(&catalog)
            },
            catalog,
            episodes,
            matches,
            ..Default::default()
        }
    }

    pub fn refresh(&mut self, library: &Library) {
        self.sidebar.take();
        let kind = match self.filter {
            1 => Some(Kind::Live),
            2 => Some(Kind::Movie),
            3 => Some(Kind::Series),
            _ => None,
        };
        self.matches = self.catalog.search(&self.query, kind, None);
        if matches!(self.filter, 4 | 5) {
            self.matches.retain(|i| {
                if self.filter == 4 {
                    library.favorites.contains(&self.catalog.items[*i].id)
                } else {
                    library.resume(&self.catalog.items[*i].id) > 0
                }
            });
        }
        self.selected = self.selected.min(self.matches.len().saturating_sub(1));
    }

    pub fn step(&mut self, delta: isize) {
        self.selected = self
            .selected
            .saturating_add_signed(delta)
            .min(self.matches.len().saturating_sub(1));
    }

    pub fn current(&self) -> Option<&Item> {
        self.matches
            .get(self.selected)
            .map(|i| &self.catalog.items[*i])
    }

    pub fn switch(&mut self, delta: isize, library: &Library) {
        if self.episodes {
            return;
        }
        self.filter = (self.filter as isize + delta).rem_euclid(FILTERS.len() as isize) as usize;
        self.selected = 0;
        self.refresh(library);
    }
}

pub fn clock(ms: i32) -> String {
    let t = ms.max(0) / 1000;
    format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
}

pub enum Pulse {
    Continue,
    Retry,
    Abort,
    End,
}

pub struct Play {
    pub item: Item,
    pub position: i32,
    pub duration: i32,
    pub paused: bool,
    pub retries: u8,
    pub last_save: Instant,
    pub show_until: Instant,
    pub changed: Instant,
    pub ready: bool,
    pub dvr: bool,
    pub timeout: u8,
    pub progress: VideoProgress,
}

impl Play {
    pub fn opening_expired(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.changed)
            >= Duration::from_secs(u64::from(self.timeout.clamp(5, 90)))
    }

    /// Share the same retry budget across transport, decoder and stall failures.
    /// A rejected address must never be resubmitted without an alternative.
    pub fn failure(&mut self, can_retry: bool) -> Pulse {
        if self.retries >= 2 || !can_retry {
            return Pulse::Abort;
        }
        self.retries += 1;
        Pulse::Retry
    }
    pub fn new(item: Item, position: i32, now: Instant) -> Self {
        Self {
            item,
            position,
            duration: 0,
            paused: false,
            retries: 0,
            last_save: now,
            show_until: now + Duration::from_secs(4),
            changed: now,
            ready: false,
            dvr: false,
            timeout: 20,
            progress: VideoProgress::default(),
        }
    }
    pub fn seek_window(&mut self, delta: i32, now: Instant, unlimited: bool) -> Option<i32> {
        let target = self.seek(delta, now)?;
        if self.item.kind == Kind::Live && !unlimited {
            self.position = target.max(self.duration.saturating_sub(900_000));
        }
        Some(self.position)
    }
    pub fn seek(&mut self, delta: i32, now: Instant) -> Option<i32> {
        if (self.item.kind == Kind::Live && !self.dvr) || self.duration <= 0 {
            return None;
        }
        self.position = self
            .position
            .saturating_add(delta)
            .clamp(0, self.duration.saturating_sub(1));
        self.progress = VideoProgress::default();
        self.changed = now;
        self.show_until = now + Duration::from_secs(3);
        Some(self.position)
    }
    // A live input may report a stale, nonzero PCR even as the video is
    // playing normally. A completed frame counts as progress in that case.
    pub fn rendered(
        &mut self,
        previous: Option<dock_playback::Sample>,
        s: dock_playback::Sample,
        now: Instant,
    ) {
        if s.live && s.playing && !self.paused && s.frames > previous.map_or(0, |p| p.frames) {
            self.changed = now;
        }
    }
    pub fn pulse(&mut self, playing: bool, position: i32, duration: i32, now: Instant) -> Pulse {
        if self.paused {
            self.changed = now;
            return Pulse::Continue;
        }
        if duration > 0 {
            self.duration = duration;
        }
        if playing {
            self.ready = true;
            // Some non-seekable live streams never report a playback clock.
            if self.item.kind == Kind::Live && position <= 0 {
                self.changed = now;
            }
            if position >= 0 && position != self.position {
                self.position = position;
                self.changed = now;
            }
        }
        if !playing
            && self.item.kind != Kind::Live
            && self.ready
            && self.duration > 0
            && self.duration.saturating_sub(self.position) <= 1400
        {
            return Pulse::End;
        }
        if !self.opening_expired(now) {
            return Pulse::Continue;
        }
        if matches!(self.failure(true), Pulse::Abort) {
            return Pulse::Abort;
        }
        self.changed = now;
        self.ready = false;
        if self.item.kind == Kind::Live {
            self.position = 0;
        }
        Pulse::Retry
    }
}

pub const KEYS: [&str; 6] = [
    "abcdefghijklm",
    "nopqrstuvwxyz",
    "0123456789.-_",
    ":/?&=+@#%~;,$",
    "!*()[]{}|^'<>",
    " ",
];

#[derive(Default)]
pub struct Entry {
    pub search: bool,
    pub value: String,
    pub upper: bool,
    pub row: usize,
    pub col: usize,
}
impl Entry {
    pub fn type_character(&mut self, unicode: i32) -> bool {
        let Some(c) = char::from_u32(unicode as u32).filter(|c| !c.is_control()) else {
            return false;
        };
        if self.value.len() + c.len_utf8() <= 32_000 {
            self.value.push(c);
        }
        true
    }
    pub fn horizontal(&mut self, n: isize) {
        self.col = (self.col as isize + n).rem_euclid(if self.row == 5 { 5 } else { 13 }) as usize;
    }
    pub fn vertical(&mut self, n: isize) {
        self.row = (self.row as isize + n).rem_euclid(6) as usize;
        if self.row == 5 {
            self.col = self.col.min(4);
        }
    }
    pub fn label(&self, y: usize, x: usize) -> String {
        if y == 5 {
            return ["Espace", "Maj", "⌫", "Vider", "OK"][x].to_owned();
        }
        let c = KEYS[y].as_bytes()[x] as char;
        if self.upper {
            c.to_ascii_uppercase()
        } else {
            c
        }
        .to_string()
    }
    pub fn apply(&mut self) -> bool {
        match (self.row, self.col) {
            (5, 4) => return true,
            (5, 3) => self.value.clear(),
            (5, 2) => {
                self.value.pop();
            }
            (5, 1) => self.upper = !self.upper,
            (5, 0) if self.value.len() < 32_000 => self.value.push(' '),
            _ if self.value.len() < 32_000 => self.value.push_str(&self.label(self.row, self.col)),
            _ => {}
        }
        false
    }
}

pub fn programmes(
    schedule: &[dock_core::Programme],
    source: &dock_core::Source,
    channel: &Item,
    now: i64,
) -> Browser {
    let mut items = Vec::new();
    let mut current = None;
    let mut broadcasts = Vec::new();
    for programme in schedule {
        let age = programme.start.saturating_sub(now);
        if !(-86400 * 90..=86400 * 7).contains(&age) || programme.end <= programme.start {
            continue;
        }
        let playing = age <= 0 && programme.end > now;
        if playing || (current.is_none() && age > 0) {
            current = Some(items.len());
        }
        let replay = dock_core::replay_url(source, channel, programme, now);
        if !playing && programme.end <= now && replay.is_none() {
            continue;
        }
        let (kind, prefix, url) = if playing {
            (Kind::Live, "En ce moment".into(), channel.url.clone())
        } else if let Some(url) = replay {
            (Kind::Movie, "Replay".into(), url)
        } else {
            (
                Kind::Movie,
                format!("Dans {} min", (age + 59) / 60),
                String::new(),
            )
        };
        broadcasts.push((programme.start, programme.end));
        items.push(Item {
            id: format!("{}-{}", channel.id, programme.start),
            kind,
            url,
            title: format!("{prefix}  ·  {}", programme.title),
            description: programme.description.clone(),
            group: channel.title.clone(),
            ..Default::default()
        });
    }
    let mut browser = Browser::new(
        Catalog {
            items,
            guide_url: None,
        },
        true,
    );
    browser.selected = current.unwrap_or_else(|| browser.matches.len().saturating_sub(1));
    browser.broadcasts = broadcasts;
    browser
}

#[cfg(test)]
#[path = "../tests/unit/browse.rs"]
mod tests;
/// The deferred selection owns the item ID as well as the slot. A refresh
/// can reorder or shorten the visible list during the 220 ms before tuning.
pub struct PendingZap {
    pub slot: usize,
    id: String,
    pub due: Instant,
}
impl PendingZap {
    pub fn target<'a>(&self, browser: &'a Browser) -> Option<&'a Item> {
        browser
            .catalog
            .items
            .get(*browser.matches.get(self.slot)?)
            .filter(|it| it.id == self.id)
    }
    pub fn step(pending: &mut Option<Self>, b: &Browser, playing: &Item, next: bool, now: Instant) {
        let kind = playing.kind;
        if !matches!(kind, Kind::Live | Kind::Episode) {
            return;
        }
        let from = pending
            .as_ref()
            .and_then(|zap| zap.target(b))
            .filter(|it| it.kind == kind)
            .unwrap_or(playing);
        if let Some(slot) = adjacent(b, from, next, kind, kind == Kind::Live) {
            let item = &b.catalog.items[b.matches[slot]];
            // Going out and back before the deadline keeps the existing decoder.
            *pending = (item.id != playing.id).then(|| Self {
                slot,
                id: item.id.clone(),
                due: now + Duration::from_millis(220),
            });
        }
    }
}

pub fn adjacent(
    browser: &Browser,
    item: &Item,
    next: bool,
    kind: Kind,
    wrap: bool,
) -> Option<usize> {
    let matching = |i: &usize| browser.catalog.items[browser.matches[*i]].kind == kind;
    let order = 0..browser.matches.len();
    let selected = order
        .clone()
        .find(|i| browser.catalog.items[browser.matches[*i]].id == item.id)?;
    let other = |i: &usize| *i != selected && matching(i);
    if next {
        order.clone().skip(selected + 1).find(other).or_else(|| {
            if wrap {
                order.take(selected).find(other)
            } else {
                None
            }
        })
    } else {
        order.clone().take(selected).rev().find(other).or_else(|| {
            if wrap {
                order.skip(selected + 1).rev().find(other)
            } else {
                None
            }
        })
    }
}
/// Wait for a seek to settle before persisting a playback clock. Some providers
/// reply from zero or deliver a clock from the previous decoder during a seek.
#[derive(Default)]
pub struct Landing {
    target: i32,
    since: Option<Instant>,
    retried: bool,
    last: Option<(i32, Instant)>,
    corrections: u8,
    corrected: Option<Instant>,
}
impl Landing {
    pub fn expect(&mut self, at: i32, now: Instant) {
        // A rewind to the beginning also needs acknowledgement. Otherwise
        // the decoder's previous timestamp can overwrite the zero seek.
        *self = Self {
            target: at,
            since: Some(now),
            ..Default::default()
        };
    }
    pub fn pending(&self) -> bool {
        self.since.is_some()
    }
    fn plausible(target: i32, pos: i32, age: Duration) -> bool {
        // The fastest playback setting is 2x. Allow keyframe rounding
        // behind the requested point, never elapsed time backwards.
        let forward = age.as_millis().min(10_000) as i32 * 2;
        pos >= 0
            && pos >= target.saturating_sub(4000)
            && pos <= target.saturating_add(4000 + forward)
    }
    pub fn clock(&mut self, pos: i32, now: Instant, auto_sync: bool) -> LandingState {
        if auto_sync && !self.pending() {
            if let Some((good, when)) = self.last {
                let age = now.saturating_duration_since(when);
                if !Self::plausible(good, pos, age) {
                    if self
                        .corrected
                        .is_none_or(|t| now.saturating_duration_since(t) >= Duration::from_secs(30))
                    {
                        self.corrections = 0;
                    }
                    if self.corrections >= 2 {
                        return LandingState::Failed;
                    }
                    self.corrections += 1;
                    self.corrected = Some(now);
                    self.target = good;
                    self.since = Some(now);
                    self.retried = true;
                    return LandingState::Seek(good);
                }
            }
        }
        let state = self.observe(pos, now);
        if state == LandingState::Ready {
            self.last = Some((pos, now));
        }
        state
    }
    pub fn observe(&mut self, pos: i32, now: Instant) -> LandingState {
        let Some(start) = self.since else {
            return LandingState::Ready;
        };
        let age = now.saturating_duration_since(start);
        if Self::plausible(self.target, pos, age) {
            self.since = None;
            return LandingState::Ready;
        }
        if age >= Duration::from_secs(10) {
            return LandingState::Failed;
        }
        if age >= Duration::from_secs(2) && !self.retried {
            self.retried = true;
            return LandingState::Seek(self.target);
        }
        LandingState::Wait
    }
}
/// Numeric tuning is scoped to the visible list. Prefer the provider's
/// number to a positional fallback when the two would collide.
impl Browser {
    pub fn channel(&self, number: u32) -> Option<usize> {
        let mut fallback = None;
        for (i, &j) in self.matches.iter().enumerate() {
            let item = &self.catalog.items[j];
            if item.kind != Kind::Live {
                continue;
            }
            if item.channel_number == Some(number) {
                return Some(i);
            }
            if item.channel_number.is_none() && number as usize == i + 1 {
                fallback = Some(i);
            }
        }
        fallback
    }
}
#[derive(Default)]
pub struct Digits(Option<(u32, Instant)>);
impl Digits {
    pub fn push(&mut self, digit: u32, now: Instant) {
        let n = self.0.filter(|&(_, end)| now < end).map_or(0, |(n, _)| n);
        let next = n * 10 + digit;
        self.0 = Some((
            if next > 100_000 { digit } else { next },
            now + Duration::from_millis(1500),
        ));
    }
    pub fn number(&self) -> Option<u32> {
        self.0.map(|(n, _)| n)
    }
    pub fn take(&mut self, now: Instant, confirm: bool) -> Option<u32> {
        if self.0.is_some_and(|(_, end)| confirm || now >= end) {
            self.0.take().map(|(n, _)| n)
        } else {
            None
        }
    }
}
#[derive(Debug, PartialEq, Eq)]
pub enum LandingState {
    Ready,
    Wait,
    Seek(i32),
    Failed,
}
const DEMO_MOVIE: &str = "android.resource://fr.estrasse.flux.rust/raw/cinema";
const DEMO_SERIES: &str = "android.resource://fr.estrasse.flux.rust/raw/series";
pub fn selected_video(uri: &str, mime: &str, video_picker: bool) -> bool {
    uri.starts_with("content://")
        && !uri.chars().any(char::is_control)
        && (video_picker
            || mime.starts_with("video/")
            || dock_core::media::video_name(uri.split(['?', '#']).next().unwrap_or_default()))
}
/// Only ambiguous picks from the playlist chooser need a provider round trip.
pub fn picked_video<E>(
    uri: &str,
    video_picker: bool,
    mime: impl FnOnce() -> Result<String, E>,
) -> Result<bool, E> {
    if selected_video(uri, "", video_picker) {
        return Ok(true);
    }
    Ok(!video_picker && selected_video(uri, &mime()?, false))
}

/// A bounded hint for the first open of a regular document. Unknown size
/// (pipe), empty file, restart and seek all use VLC's normal access pattern.
pub fn document_read_ahead(size: i64, position: i32, retries: u8) -> Option<i32> {
    (position == 0 && retries == 0 && size > 0).then(|| size.min(512 * 1024) as i32)
}

pub fn local(url: &str) -> bool {
    matches!(url, DEMO | DEMO_MOVIE | DEMO_SERIES)
}
/// The offline catalogue from desktop.mjs, with Android resource playback.
pub fn showroom() -> Catalog {
    let groups = [
        "Actualités",
        "Cinéma",
        "Culture et découverte",
        "Jeunesse",
        "Musique",
        "Sports",
    ];
    let names = [
        "Horizon",
        "Panorama",
        "Grand écran",
        "Découverte",
        "Évasion",
        "Scène",
    ];
    let films = [
        "La dernière séance",
        "Au-delà des dunes",
        "Les lumières du port",
        "L’été suspendu",
        "Les passagers du ciel",
        "La ville endormie",
        "Sur la route du nord",
        "Le jardin des possibles",
        "Un monde à part",
        "Les jours bleus",
        "La mémoire des vagues",
        "Le grand départ",
    ];
    let mut items: Vec<_> = (0..24)
        .map(|i| Item {
            id: format!("demo-tv-{i}"),
            title: format!("{} {}", names[i % 6], i + 1),
            group: groups[i % 6].into(),
            kind: Kind::Live,
            logo: format!("assets/demo/tv-{i}.png"),
            url: DEMO.into(),
            ..Default::default()
        })
        .collect();
    items.extend(films.iter().enumerate().map(|(i,title)|Item{id:format!("demo-film-{i}"),kind:Kind::Movie,title:title.to_string(),group:if i%2==1{"Cinéma · Classiques"}else{"Cinéma · Aventure"}.into(),logo:format!("assets/demo/film-{i}.png"),url:DEMO_MOVIE.into(),description:"Une équipe rejoint un observatoire isolé pour une dernière nuit sous les étoiles. Les souvenirs des voyageurs se croisent et font naître une nouvelle aventure.".into(),..Default::default()}));
    items.push(Item {
        id: "demo-serie".into(),
        kind: Kind::Series,
        title: "Les saisons".into(),
        group: "Séries · Drame".into(),
        logo: "assets/demo/series.png".into(),
        ..Default::default()
    });
    Catalog {
        items,
        guide_url: None,
    }
}
pub fn showroom_episodes() -> Vec<Item> {
    (0..192)
        .map(|i| Item {
            id: format!("demo-ep-{i}"),
            logo: format!("assets/demo/wide-{}.png", i % 4),
            kind: Kind::Episode,
            title: format!("S{:02}   ·   Épisode {}", i / 16 + 1, i % 16 + 1),
            group: format!("Saison {}", i / 16 + 1),
            description: "Épisode de démonstration locale.".into(),
            url: DEMO_SERIES.into(),
            ..Default::default()
        })
        .collect()
}

/// Resolve Enter / D-pad center on release. Long press opens exactly one
/// context menu, without activating the row focused in that new menu.
pub fn center_key(
    held: &mut bool,
    code: i32,
    down: bool,
    repeat: i32,
    cancelled: bool,
) -> Option<i32> {
    if down {
        if repeat == 0 {
            *held = false;
            return None;
        }
        if !*held {
            *held = true;
            return Some(186);
        }
    } else if !*held && !cancelled {
        return Some(code);
    }
    None
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditAction {
    Continue,
    Submit,
    Cancel,
    Paste,
}
impl Entry {
    pub fn remote(&mut self, code: i32) -> EditAction {
        match code {
            4 => return EditAction::Cancel,
            19 => self.vertical(-1),
            20 => self.vertical(1),
            21 => self.horizontal(-1),
            22 => self.horizontal(1),
            23 | 66 => {
                if self.apply() {
                    return EditAction::Submit;
                }
            }
            7..=16 if self.value.len() < 32_000 => {
                self.value.push((b'0' + (code - 7) as u8) as char)
            }
            67 => {
                self.value.pop();
            }
            82 => return EditAction::Paste,
            85 | 126 => return EditAction::Submit,
            _ => {}
        }
        EditAction::Continue
    }
}
/// Read just the selected M3U. Never interpret a document as a path or a
/// provider endpoint. Reopening an imported file uses its encrypted snapshot.
pub fn document(data: &[u8]) -> Result<String, String> {
    if data.len() > 16 * 1024 * 1024 {
        return Err("Fichier supérieur à 16 Mio.".into());
    }
    let text = String::from_utf8_lossy(data);
    let raw = text.trim_start_matches('\u{feff}').trim();
    if !raw.starts_with("#EXTM3U") {
        return Err("Choisissez une liste au format M3U.".into());
    }
    Ok(raw.into())
}

/// Some live streams have no progressing playback clock. Watch the rendered
/// frames directly, including the case where video never produces frame one.
/// Radio stations and unavailable statistics must not trigger a restart.
#[derive(Default)]
pub struct VideoProgress {
    previous: Option<dock_playback::Sample>,
    since: Option<dock_playback::Sample>,
    stable: Option<u64>,
}
impl VideoProgress {
    pub fn observe(&mut self, s: dock_playback::Sample, video: bool, retries: &mut u8) -> bool {
        let Some(last) = self.previous.replace(s) else {
            return false;
        };
        if !s.playing
            || !last.playing
            || !video
            || s.clock <= last.clock
            || s.clock - last.clock > 2000
            || s.frames < last.frames
            || s.audio < last.audio
            || s.lost < last.lost
            || (!s.live && s.position.abs_diff(last.position) > 3000)
        {
            self.since = None;
            self.stable = None;
            return false;
        }
        if s.frames > last.frames {
            self.since = None;
            if s.clock - *self.stable.get_or_insert(last.clock) >= 30000 {
                *retries = 0;
            }
            return false;
        }
        self.stable = None;
        let first = *self.since.get_or_insert(last);
        let stalled =
            s.clock - first.clock >= 8000 && (s.audio > first.audio || s.lost > first.lost);
        if stalled {
            *self = Self::default();
        }
        stalled
    }
}

pub fn season(item: &Item) -> String {
    let parts = item.title.split_whitespace().next().unwrap_or_default();
    let raw = parts
        .strip_prefix('S')
        .or_else(|| parts.strip_prefix('s'))
        .unwrap_or("");
    let v: String = raw.chars().take_while(|c| c.is_ascii_digit()).collect();
    if v.is_empty() {
        item.group.clone()
    } else {
        format!("Saison {v}")
    }
}

/// Keep the same bounded range on screen and in the image loader, including at the
/// two ends of a season. A season can contain specials without numbered titles.
pub fn visible_items(at: usize, len: usize, count: usize) -> std::ops::Range<usize> {
    let start = at.saturating_sub(count / 2).min(len.saturating_sub(count));
    start..(start + count).min(len)
}
pub const EPISODE_COUNT: usize = 6;
impl Browser {
    pub fn episode_range(&self) -> std::ops::Range<usize> {
        let Some(&cursor) = self.matches.get(self.selected) else {
            return 0..0;
        };
        let items = &self.catalog.items;
        let name = season(&items[cursor]);
        let start = (0..cursor)
            .rev()
            .find(|&i| season(&items[i]) != name)
            .map_or(0, |i| i + 1);
        let end = (cursor + 1..items.len())
            .find(|&i| season(&items[i]) != name)
            .unwrap_or(items.len());
        let shown = visible_items(cursor - start, end - start, EPISODE_COUNT);
        (start + shown.start)..(start + shown.end)
    }
    pub fn episode_key(&mut self, code: i32) {
        match code {
            19 | 20 => self.change_season(code == 20),
            21 | 22 => self.step(if code == 21 { -1 } else { 1 }),
            _ => {}
        }
    }
}

impl Browser {
    // Keep provider episode order even for specials and non-numeric seasons.
    pub fn change_season(&mut self, forward: bool) {
        let Some(i) = self.matches.get(self.selected).copied() else {
            return;
        };
        let all = &self.catalog.items;
        if !self.episodes || all[i].kind != Kind::Episode {
            return;
        }
        let current = season(&all[i]);
        let target = if forward {
            ((i + 1)..all.len()).find(|&j| season(&all[j]) != current)
        } else {
            (0..i).rev().find(|&j| season(&all[j]) != current).map(|j| {
                let label = season(&all[j]);
                (0..j)
                    .rev()
                    .find(|&k| season(&all[k]) != label)
                    .map_or(0, |k| k + 1)
            })
        };
        if let Some(index) = target {
            if self.matches.len() == all.len() {
                self.selected = index;
            } else {
                let name = season(&all[index]);
                self.matches = (0..all.len())
                    .filter(|&j| season(&all[j]) == name)
                    .collect();
                self.selected = 0;
            }
        }
    }
}

impl Browser {
    pub fn update_guide(&mut self, source: &dock_core::Source, channel: &Item, now: i64) -> bool {
        let mut changed = false;
        for (i, (&(a, z), it)) in self
            .broadcasts
            .iter()
            .zip(&mut self.catalog.items)
            .enumerate()
        {
            let live = a <= now && now < z;
            let expired = channel
                .catchup
                .as_ref()
                .is_some_and(|c| a < now.saturating_sub(i64::from(c.days) * 86400));
            if live == (it.kind == Kind::Live)
                && (live
                    || z > now
                    || (expired && it.url.is_empty())
                    || (i != self.selected && !expired && !it.url.is_empty()))
            {
                continue;
            }
            // Re-evaluate the selected replay just before playback. Some
            // templates include the current UTC time and can expire in-place.
            let (kind, url, label) = if live {
                (Kind::Live, channel.url.clone(), "En ce moment")
            } else if a > now {
                (Kind::Movie, String::new(), "À venir")
            } else {
                let u = dock_core::replay_url(
                    source,
                    channel,
                    &dock_core::Programme {
                        start: a,
                        end: z,
                        ..Default::default()
                    },
                    now,
                );
                let label = if u.is_some() { "Replay" } else { "Terminé" };
                (Kind::Movie, u.unwrap_or_default(), label)
            };
            if it.kind != kind || it.url.is_empty() != url.is_empty() {
                changed = true;
                let title = it
                    .title
                    .split_once("  ·  ")
                    .map_or(it.title.as_str(), |(_, t)| t);
                it.title = format!("{label}  ·  {title}");
            }
            it.kind = kind;
            it.url = url;
        }
        changed
    }
    pub fn jump_day(&mut self, forward: bool, day: impl Fn(i64) -> i64) {
        let Some(&(stamp, _)) = self.broadcasts.get(self.selected) else {
            return;
        };
        let today = day(stamp);
        let target = if forward {
            self.broadcasts.iter().position(|&(t, _)| day(t) > today)
        } else {
            self.broadcasts
                .iter()
                .rev()
                .map(|&(t, _)| day(t))
                .find(|&d| d < today)
                .and_then(|prev| self.broadcasts.iter().position(|&(t, _)| day(t) == prev))
        };
        if let Some(i) = target {
            self.selected = i;
        }
    }
    pub fn on_air(&mut self, now: i64) {
        if let Some(n) = self
            .broadcasts
            .iter()
            .position(|&(a, b)| a <= now && now < b)
        {
            self.selected = n;
        }
    }
}

impl Browser {
    /// Versions are stored in catalogue order. Use the smallest index only
    /// as a group key, never to display a filtered or unauthorised title.
    pub fn movie_group(&self, n: usize) -> Option<usize> {
        if self.episodes || self.catalog.items.get(n)?.kind != Kind::Movie {
            return None;
        }
        self.versions.others(n).next().map(|other| n.min(other))
    }
    pub fn work_position(&self, n: usize) -> Option<usize> {
        self.matches.iter().position(|&i| i == n).or_else(|| {
            let key = self.movie_group(n)?;
            self.matches
                .iter()
                .position(|&i| self.movie_group(i) == Some(key))
        })
    }
    /// The last recorded progress wins even if a different encode is now
    /// preferred. Do not copy records or look at another profile's grants.
    pub fn resume(&self, p: &crate::house::Member, scope: &str, item: &Item) -> u64 {
        if item.kind != Kind::Movie || p.settings.private {
            return p.resume(&item.id);
        }
        let group = self.variants(p, scope);
        let id = if group.iter().any(|&i| self.catalog.items[i].id == item.id) {
            group
                .into_iter()
                .map(|i| &self.catalog.items[i].id)
                .filter_map(|id| {
                    let book = p.library.history.get(id)?;
                    if let Some(target) = p.library.history.get(&item.id) {
                        if id != &item.id && !crate::versions::same_cut(book.length, target.length)
                        {
                            return None;
                        }
                    }
                    Some((book.seen, id))
                })
                .max_by_key(|(seen, _)| *seen)
                .map(|(_, id)| id)
                .unwrap_or(&item.id)
        } else {
            &item.id
        };
        p.resume(id)
    }
    /// Alternatives are catalogue positions; only the provider-scoped IDs are
    /// persisted. Recheck permissions after a profile or source change.
    pub fn variants(&self, p: &crate::house::Member, scope: &str) -> Vec<usize> {
        let Some(&n) = self.matches.get(self.selected) else {
            return vec![];
        };
        let it = &self.catalog.items[n];
        if self.episodes || it.kind != Kind::Movie || !p.visible(it, scope) {
            return vec![];
        }
        let mut permitted: Vec<_> = self
            .versions
            .others(n)
            .filter(|&j| p.visible(&self.catalog.items[j], scope))
            .collect();
        if !permitted.is_empty() {
            permitted.push(n);
            permitted.sort_unstable();
        }
        permitted
    }
    pub fn choose_variant(
        &self,
        p: &mut crate::house::Member,
        scope: &str,
        wanted: Option<usize>,
    ) -> bool {
        let choices = self.variants(p, scope);
        if choices.is_empty() || wanted.is_some_and(|n| !choices.contains(&n)) {
            return false;
        }
        for n in choices {
            p.versions.remove(&self.catalog.items[n].id);
        }
        if let Some(n) = wanted {
            p.versions.insert(self.catalog.items[n].id.clone());
        }
        true
    }
    /// The visible title is the catalogue anchor. The selected version owns
    /// its synopsis, artwork, resume point and playback URLs.
    pub fn effective(&self, p: &crate::house::Member, scope: &str) -> Option<&Item> {
        self.preferred(p, scope).or_else(|| self.current())
    }
    pub fn preferred(&self, p: &crate::house::Member, scope: &str) -> Option<&Item> {
        if p.versions.is_empty() {
            return None;
        }
        self.variants(p, scope)
            .into_iter()
            .map(|n| &self.catalog.items[n])
            .find(|it| p.versions.contains(&it.id))
    }
}
