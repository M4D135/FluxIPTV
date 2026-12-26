use dock_core::{Catalog, Item, Kind};
use dock_playback::Library;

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
pub fn read_library(file: &Path) -> Library {
    std::fs::read(file)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn write_library(library: &Library, file: &Path) -> std::io::Result<()> {
    let temp = file.with_extension("tmp");
    std::fs::write(&temp, serde_json::to_vec(library)?)?;
    std::fs::rename(temp, file)
}

#[derive(Default)]
pub struct Browser {
    pub catalog: Catalog,
    pub matches: Vec<usize>,
    pub selected: usize,
    pub filter: usize,
    pub query: String,
    pub episodes: bool,
}

impl Browser {
    // Prepare the filtered list on the loading thread, not once per remote key press.
    pub fn new(catalog: Catalog, episodes: bool) -> Self {
        let matches = (0..catalog.items.len()).collect();
        Self {
            catalog,
            episodes,
            matches,
            ..Default::default()
        }
    }

    pub fn refresh(&mut self, library: &Library) {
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
}

impl Play {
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
        }
    }
    pub fn seek(&mut self, delta: i32, now: Instant) -> Option<i32> {
        if self.item.kind == Kind::Live || self.duration <= 0 {
            return None;
        }
        self.position = self
            .position
            .saturating_add(delta)
            .clamp(0, self.duration.saturating_sub(1));
        self.changed = now;
        self.show_until = now + Duration::from_secs(3);
        Some(self.position)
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
            && self.ready
            && self.duration > 0
            && self.duration.saturating_sub(self.position) <= 1400
        {
            return Pulse::End;
        }
        if now.duration_since(self.changed) < Duration::from_secs(20) {
            return Pulse::Continue;
        }
        if self.retries >= 2 {
            return Pulse::Abort;
        }
        self.retries += 1;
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
    pub value: String,
    pub search: bool,
    pub upper: bool,
    pub row: usize,
    pub col: usize,
}
impl Entry {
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
            (5, 0) => self.value.push(' '),
            _ => self.value.push_str(&self.label(self.row, self.col)),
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
    let mut current = 0;
    for programme in schedule {
        let age = programme.start.saturating_sub(now);
        if !(-86400 * 14..=86400).contains(&age) {
            continue;
        }
        let playing = age <= 0 && programme.end > now;
        if playing {
            current = items.len();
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
    browser.selected = current;
    browser
}

#[cfg(test)]
#[path = "../tests/unit/browse.rs"]
mod tests;
