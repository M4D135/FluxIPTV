mod directory;
use super::*;
pub use directory::Directory;
use dock_core::portable::{self as wire, item_reference};
use ring::{
    pbkdf2,
    rand::{SecureRandom, SystemRandom},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::num::NonZeroU32;

#[derive(Clone, Serialize, Deserialize)]
pub struct ParentLock {
    salt: [u8; 16],
    digest: [u8; 32],
}
impl ParentLock {
    pub fn new(code: &str) -> Result<Self, &'static str> {
        if !(4..=12).contains(&code.len()) || !code.bytes().all(|c| c.is_ascii_digit()) {
            return Err("Entrez entre 4 et 12 chiffres.");
        }
        let mut v = Self {
            salt: [0; 16],
            digest: [0; 32],
        };
        SystemRandom::new()
            .fill(&mut v.salt)
            .map_err(|_| "Générateur indisponible.")?;
        pbkdf2::derive(
            pbkdf2::PBKDF2_HMAC_SHA256,
            NonZeroU32::new(600000).unwrap(),
            &v.salt,
            code.as_bytes(),
            &mut v.digest,
        );
        Ok(v)
    }
    pub fn accepts(&self, code: &str) -> bool {
        pbkdf2::verify(
            pbkdf2::PBKDF2_HMAC_SHA256,
            NonZeroU32::new(600000).unwrap(),
            &self.salt,
            code.as_bytes(),
            &self.digest,
        )
        .is_ok()
    }
}
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Shelf {
    pub title: String,
    pub items: Vec<String>,
    pub parent: String,
    pub dock: bool,
    pub query: String,
    pub watched: String,
    pub kind: String,
    pub min_year: u32,
    pub max_year: u32,
    pub scope: String,
    pub order: String,
    pub disabled: bool,
    pub languages: Vec<String>,
    pub genre: String,
    pub person: String,
    pub min_minutes: u32,
    pub max_minutes: u32,
    pub custom_id: String,
    pub symbol: String,
}
impl Shelf {
    pub fn toggle(&mut self, id: &str) {
        if let Some(i) = self.items.iter().position(|v| v == id) {
            self.items.remove(i);
        } else {
            self.items.push(id.into());
        }
    }
    pub fn language(&self, code: Option<&str>) -> bool {
        self.languages.is_empty()
            || self
                .languages
                .iter()
                .any(|lang| lang.eq_ignore_ascii_case(code.unwrap_or("unclassified")))
    }
    pub fn available(&self, current: &str) -> bool {
        !self.disabled && (self.scope.is_empty() || self.scope == current)
    }
    pub fn smart(&self) -> bool {
        !self.query.is_empty()
            || !self.watched.is_empty()
            || self.min_year != 0
            || self.max_year != 0
            || !self.languages.is_empty()
            || !self.genre.is_empty()
            || !self.person.is_empty()
            || self.min_minutes != 0
            || self.max_minutes != 0
            || !self.order.is_empty()
    }
    pub fn accepts(&self, it: &Item, l: &Library) -> bool {
        if self.disabled {
            return false;
        }
        if !self.smart() {
            return self.items.contains(&it.id);
        }
        if !self.kind.is_empty() && media(it.kind) != self.kind {
            return false;
        }
        if !self.genre.is_empty()
            && !it
                .genre
                .as_deref()
                .is_some_and(|s| s.to_lowercase().contains(&self.genre.to_lowercase()))
            && !it.group.to_lowercase().contains(&self.genre.to_lowercase())
            && !it
                .description
                .to_lowercase()
                .contains(&self.genre.to_lowercase())
        {
            return false;
        }
        if !self.person.is_empty()
            && !it
                .description
                .to_lowercase()
                .contains(&self.person.to_lowercase())
        {
            return false;
        }
        if self.min_minutes != 0 || self.max_minutes != 0 {
            let mins = crate::home::duration(it, l).unwrap_or_default() / 60000;
            if mins == 0
                || mins < u64::from(self.min_minutes)
                || (self.max_minutes > 0 && mins > u64::from(self.max_minutes))
            {
                return false;
            }
        }
        let needle = self.query.to_lowercase();
        if !needle.is_empty()
            && !it.title.to_lowercase().contains(&needle)
            && !it.group.to_lowercase().contains(&needle)
            && !it.description.to_lowercase().contains(&needle)
        {
            return false;
        }
        if self.min_year != 0 || self.max_year != 0 {
            let year = it
                .year
                .or_else(|| dock_core::discovery::year(&it.title))
                .map(u32::from);
            if !year
                .is_some_and(|y| y >= self.min_year && (self.max_year == 0 || y <= self.max_year))
            {
                return false;
            }
        }
        let started = l.history.contains_key(&it.id);
        match self.watched.as_str() {
            "seen" => started && l.resume(&it.id) == 0,
            "unseen" => !started,
            "progress" => l.resume(&it.id) > 0,
            _ => true,
        }
    }
}
// A previous player used language and display name. Its numeric track IDs
// are not portable across media engines.
#[derive(Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct TrackChoice {
    pub off: bool,
    pub language: String,
    pub label: String,
}

pub type ImportedTracks = BTreeMap<String, [Option<TrackChoice>; 2]>;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Person {
    pub child: bool,
    pub allowed: BTreeSet<String>,
    pub hidden: BTreeSet<String>,
    pub hidden_groups: BTreeSet<String>,
    pub groups_by_source: BTreeMap<String, BTreeSet<String>>,
    // Opaque source id -> television (including guide), films, series.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub catalog_preferences: BTreeMap<String, [crate::grouping::Preferences; 3]>,
    #[serde(skip)]
    pub active_source: String,
    pub shelves: Vec<Shelf>,
    pub credits: BTreeMap<String, String>,
    pub followed: BTreeMap<String, Vec<String>>,
    pub fresh: BTreeSet<String>,
    pub new_episodes: BTreeSet<String>,
    pub spoiler: bool,
    pub autoplay: bool,
    pub episode_labels: BTreeMap<String, String>,
    pub last_episode: BTreeMap<String, String>,
    pub contrast: bool,
    pub still: bool,
    pub no_resume_prompt: bool,
    pub audio: String,
    pub sub: String,
    pub pinned: Vec<String>,
    pub scale: u16,
    pub available_minutes: u16,
    pub home_sections: Option<Vec<String>>,
    pub tracks: BTreeMap<String, (Option<i32>, Option<i32>)>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub imported_tracks: ImportedTracks,
    #[serde(skip_serializing_if = "crate::session::tracks::Memory::empty")]
    pub track_memory: crate::session::tracks::Memory,
}
impl Person {
    pub fn permits(&self, it: &Item) -> bool {
        (!self.child || self.allowed.contains(&it.id))
            && !self.hidden.contains(&it.id)
            && !self.hidden_groups.contains(&it.group)
            && !self
                .groups_by_source
                .get(&self.active_source)
                .is_some_and(|groups| groups.contains(&it.group))
    }
    pub fn acknowledge(&mut self, id: &str) {
        self.fresh.remove(id);
        let prefix = format!("{id}:episode:");
        self.new_episodes.retain(|e| !e.starts_with(&prefix));
    }
    pub fn observe(&mut self, id: &str, episodes: &[Item]) {
        if let Some(old) = self.followed.get_mut(id) {
            let next: Vec<_> = episodes.iter().map(|it| it.id.clone()).collect();
            if !old.is_empty() && next.iter().any(|e| !old.contains(e)) {
                self.new_episodes
                    .extend(next.iter().filter(|e| !old.contains(*e)).cloned());
                self.fresh.insert(id.into());
            }
            if !next.is_empty() {
                *old = next;
            }
        }
    }
    pub fn caption<'a>(&'a self, it: &'a Item) -> &'a str {
        self.credits.get(&it.id).map_or(&it.title, String::as_str)
    }
}
#[derive(Default, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Home {
    pub manual_updates: bool,
    pub people: BTreeMap<String, Person>,
    pub lock: Option<ParentLock>,
    pub order: Vec<usize>,
    pub edge: usize,
    pub hide_bar: bool,
    pub theme: usize,
    pub theme_target: usize,
    pub zoom: usize,
    pub themes: BTreeMap<usize, usize>,
    pub scene: usize,
    pub scenes: BTreeMap<usize, usize>,
    pub shows: BTreeMap<usize, studio::Slides>,
    pub grid: bool,
    pub display: usize,
    pub spacing: usize,
    pub grouping: crate::grouping::By,
    pub source_order: bool,
    pub compact: bool,
    pub title_order: usize,
    pub show_titles: bool,
    pub case_format: usize,
    pub collector: bool,
    pub horizontal: bool,
    pub focus: usize,
    pub recent_off: bool,
    pub remote: bool,
    pub accents: BTreeMap<usize, [u8; 3]>,
    pub cache: u32,
    pub detail: bool,
    pub live_history: crate::live::Mode,
    pub engine: crate::engine::Engine,
    pub selection: usize,
    pub shade: crate::backdrop::Shade,
    pub back_mode: usize,
    pub seek_seconds: u32,
    pub disable_glass: bool,
    pub sound_delay: i32,
    pub external: bool,
    pub auto_preview: bool,
    pub preview_delay: u32,
    pub sources: Vec<SavedSource>,
    pub startup: String,
    pub list_refresh: crate::source_refresh::Interval,
    pub guide_override: bool,
    pub english: bool,
    pub device_language: bool,
    pub silver_remote: bool,
    pub hide_artwork: bool,
    pub no_trailer_search: bool,
    pub tmdb: bool,
    pub environments: BTreeMap<usize, usize>,
    pub flush: u64,
}
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct SavedSource {
    pub id: String,
    pub name: String,
    pub titles: usize,
    pub provider: bool,
}
impl Home {
    pub fn seek_seconds(&self) -> u32 {
        match self.seek_seconds {
            5 | 10 | 15 | 30 | 60 | 120 => self.seek_seconds,
            _ => 15,
        }
    }

    pub fn stored(&mut self, s: &Source, name: &str, count: usize, updating: bool) {
        if updating {
            let id = s.id();
            if let Some(record) = self.sources.iter_mut().find(|r| r.id == id) {
                record.titles = count;
            }
        } else {
            self.remember(s, name, count);
        }
    }

    pub fn remember(&mut self, s: &Source, name: &str, count: usize) {
        let id = s.id();
        let fallback = format!("Source {}", self.sources.len() + 1);
        let existing = self.sources.iter().position(|v| v.id == id);
        let mut label = name.trim().to_owned();
        if label.is_empty() || label.contains("://") || label.contains('=') || label.contains('/') {
            label = existing.map_or(fallback, |i| self.sources[i].name.clone());
        }
        let record = SavedSource {
            id: id.clone(),
            name: label,
            titles: count,
            provider: matches!(s, Source::Xtream { .. }),
        };
        if let Some(i) = existing {
            self.sources[i] = record;
        } else {
            self.sources.push(record);
        }
        self.startup = id;
    }
}
pub fn media(k: Kind) -> &'static str {
    match k {
        Kind::Live => "live",
        Kind::Movie => "movie",
        _ => "series",
    }
}
fn stamp_iso(t: u64) -> String {
    chrono::DateTime::from_timestamp(t.min(253402300799) as i64, 0)
        .unwrap()
        .to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}
fn opaque(k: &str) -> String {
    let bytes = ring::digest::digest(&ring::digest::SHA256, k.as_bytes());
    bytes.as_ref()[..16]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
#[cfg(test)]
pub fn export(
    profiles: &Profiles,
    home: &Home,
    source: &Source,
    c: &Catalog,
) -> Result<Vec<u8>, String> {
    let mut d = Directory::for_export(profiles, home);
    d.add(&wire::alias(source), source, c)?;
    encode(profiles, home, &d)
}
pub fn encode(profiles: &Profiles, home: &Home, d: &Directory) -> Result<Vec<u8>, String> {
    let reference = |id: &String| d.reference(id);
    let mut list = Vec::new();
    for name in profiles.names() {
        let l = profiles.get(name).unwrap();
        let p = home.people.get(name).cloned().unwrap_or_default();
        let mut v = wire::empty_profile(&opaque(name), name);
        v["isChild"] = json!(p.child);
        v["allowedIDs"] = json!(p.allowed.iter().filter_map(reference).collect::<Vec<_>>());
        v["hiddenIDs"] = json!(p.hidden.iter().filter_map(reference).collect::<Vec<_>>());
        v["hiddenGroups"] = json!(d.hidden(&p));
        let mut fav = vec![];
        for k in ["live", "movie", "series"] {
            let ids: Vec<_> = l
                .favorites
                .iter()
                .filter(|id| d.entry(id).is_some_and(|it| media(it.kind) == k))
                .filter_map(reference)
                .collect();
            fav.push(json!({"id":format!("default-{k}"),"kind":k,"name":"Favoris","isDefault":true,"itemIDs":ids}));
        }
        let mut dock = vec![];
        let mut collections = vec![];
        let mut smart = vec![];
        for sh in &p.shelves {
            let key = opaque(&sh.title);
            let mut row = json!({"id":key,"name":sh.title,"itemIDs":sh.items.iter().filter_map(reference).collect::<Vec<_>>()});
            if sh.smart() {
                let mut query = json!({"text":sh.query,"watched":if sh.watched.is_empty(){"any"}else{&sh.watched}});
                if sh.min_year > 0 {
                    query["minYear"] = json!(sh.min_year)
                }
                if sh.max_year > 0 {
                    query["maxYear"] = json!(sh.max_year)
                }
                let mut rule = json!({"id":key,"name":sh.title,"kind":if sh.kind.is_empty(){"movie"}else{&sh.kind},"query":query,"order":if sh.order.is_empty(){"provider"}else{&sh.order},"enabled":!sh.disabled,"languageCodes":sh.languages});
                if !sh.scope.is_empty() {
                    let Some(alias) = d.alias(&sh.scope) else {
                        continue;
                    };
                    rule["sourceID"] = json!(alias);
                }
                for (field, word) in [("genre", &sh.genre), ("person", &sh.person)] {
                    if !word.is_empty() {
                        rule["query"][field] = json!(word);
                    }
                }
                for (field, duration) in [
                    ("minMinutes", sh.min_minutes),
                    ("maxMinutes", sh.max_minutes),
                ] {
                    if duration > 0 {
                        rule["query"][field] = json!(duration);
                    }
                }
                smart.push(rule);
            } else if sh.dock {
                if !sh.parent.is_empty() {
                    row["parentID"] = json!(opaque(&sh.parent))
                }
                if art::FOLDERS.iter().any(|(key, _)| *key == sh.symbol) {
                    row["symbol"] = json!(sh.symbol);
                }
                dock.push(row);
            } else if !sh.kind.is_empty() {
                row["kind"] = json!(sh.kind);
                row["isDefault"] = json!(false);
                fav.push(row)
            } else {
                collections.push(row)
            }
        }
        if !p.pinned.is_empty() {
            dock.push(json!({"id":"dock-pin","name":"Raccourcis","itemIDs":p.pinned.iter().filter_map(reference).collect::<Vec<_>>()}));
        }
        let mut history = Vec::new();
        for (id, b) in &l.history {
            let Some(r) = reference(id) else { continue };
            let mut row = json!({"id":r,"seconds":b.at as f64/1000.,"duration":b.length as f64/1000.,"completed":b.length>0&&b.at>=b.length-b.length/50,"updated":stamp_iso(b.seen)});
            if let Some((parent, _)) = id.split_once(":episode:") {
                if let Some(key) = reference(&parent.to_string()) {
                    row["seriesID"] = json!(key);
                }
                if let Some((season, ep)) = p
                    .episode_labels
                    .get(id)
                    .and_then(|b| b.strip_prefix('S'))
                    .and_then(|s| s.split_once("·E"))
                {
                    if let (Ok(s @ 0..=10000), Ok(e @ 0..=100000)) =
                        (season.parse::<u32>(), ep.parse::<u32>())
                    {
                        row["season"] = json!(s);
                        row["episode"] = json!(e);
                    }
                }
            }
            history.push(row);
        }
        v["collections"] = json!(collections);
        v["smartShelves"] = json!(smart);
        v["overrides"] = json!(p
            .credits
            .iter()
            .filter_map(|(id, t)| Some(json!({"id":reference(id)?,"title":t})))
            .collect::<Vec<_>>());
        v["followedSeries"]=json!(p.followed.iter().filter_map(|(id,eps)|{
            let key=reference(id)?;
            let scope=key.split_once(':')?.0;
            let episodes=eps.iter().filter_map(reference).collect::<Vec<_>>();
            let fresh=eps.iter().filter(|ep|p.new_episodes.contains(*ep)).filter_map(reference).collect::<Vec<_>>();
            Some(json!({"id":key,"sourceID":scope,"name":d.entry(id)?.title,"episodeIDs":episodes,"newEpisodeIDs":fresh,"initialized":!eps.is_empty()}))
        }).collect::<Vec<_>>());
        v["preferences"]["homeSections"] = json!(p.sections());
        v["preferences"]["availableMinutes"] = json!(p.available_minutes);
        v["preferences"]["hideSpoilers"] = json!(p.spoiler);
        v["preferences"]["highContrast"] = json!(p.contrast);
        v["preferences"]["reduceMotion"] = json!(p.still);
        v["preferences"]["textScale"] = json!((p.scale.clamp(100, 160) as f32) / 100.);
        v["portableState"]["history"] = json!(history);
        v["portableState"]["favoriteLists"] = json!(fav);
        v["portableState"]["dockSections"] = json!(dock);
        for (field, val) in [("audioLanguage", p.audio), ("subtitleLanguage", p.sub)] {
            if wire::valid_language(&val) {
                v["portableState"]["audioPreferences"][field] = json!(val)
            }
        }
        list.push(v);
    }
    let bytes=serde_json::to_vec_pretty(&json!({"format":wire::FORMAT,"schemaVersion":1,"exportedAt":stamp_iso(now()),"profiles":list})).map_err(|_|"Échec de sérialisation.")?;
    wire::preview(&bytes)?;
    Ok(bytes)
}
pub fn aliases(v: &Value, out: &mut BTreeSet<String>) {
    match v {
        Value::Array(a) => {
            for s in a {
                aliases(s, out)
            }
        }
        Value::Object(o) => {
            for (k, s) in o {
                if k == "sourceID" {
                    if let Some(id) = s.as_str() {
                        out.insert(id.to_owned());
                    }
                } else {
                    aliases(s, out)
                }
            }
        }
        Value::String(s) => {
            if let Some((id, _)) = s.split_once(':') {
                if id.len() == 36 && id.chars().all(|c| c == '-' || c.is_ascii_hexdigit()) {
                    out.insert(id.to_owned());
                }
            }
        }
        _ => {}
    }
}
#[cfg(test)]
pub fn restore(
    data: &Value,
    alias: &str,
    catalog: &Catalog,
    source: &Source,
    home: &mut Home,
    profiles: &mut Profiles,
) -> Result<usize, String> {
    let mut d = Directory::for_import(data);
    d.add(alias, source, catalog)?;
    restore_selected(data, &d, home, profiles)
}
pub fn restore_selected(
    data: &Value,
    d: &Directory,
    home: &mut Home,
    profiles: &mut Profiles,
) -> Result<usize, String> {
    let verified = wire::preview(&serde_json::to_vec(data).map_err(|_| "Format invalide.")?)?;
    let map = |id: &str| d.resolve(id);
    let ids = |v: &Value| {
        v.as_array()
            .into_iter()
            .flatten()
            .filter_map(|s| map(s.as_str()?))
            .collect::<Vec<String>>()
    };
    let mut imported = profiles.clone();
    let mut people = home.people.clone();
    let start = profiles.current();
    let mut count = 0;
    for raw in verified["profiles"].as_array().unwrap() {
        let name = raw["name"]
            .as_str()
            .unwrap()
            .trim()
            .chars()
            .take(24)
            .collect::<String>();
        let mut candidate = name.clone();
        let mut seq = 1;
        while imported.get(&candidate).is_some() {
            seq += 1;
            candidate = format!("{name} ({seq})")
        }
        imported.select(&candidate)?;
        let mut p = Person {
            child: raw["isChild"] == true,
            allowed: ids(&raw["allowedIDs"]).into_iter().collect(),
            hidden: ids(&raw["hiddenIDs"]).into_iter().collect(),
            spoiler: raw["preferences"]["hideSpoilers"] == true,
            contrast: raw["preferences"]["highContrast"] == true,
            still: raw["preferences"]["reduceMotion"] == true,
            home_sections: raw["preferences"]["homeSections"].as_array().map(|a| {
                a.iter()
                    .filter_map(|s| s.as_str().map(str::to_owned))
                    .collect()
            }),
            available_minutes: raw["preferences"]["availableMinutes"]
                .as_u64()
                .unwrap_or_default() as u16,
            scale: (raw["preferences"]["textScale"]
                .as_f64()
                .unwrap_or(1.)
                .clamp(1., 1.6)
                * 100.) as u16,
            ..Default::default()
        };
        if p.child && home.lock.is_none() {
            return Err("Créez un code parental avant l’import de profils enfants.".into());
        }
        let mut l = imported.library().clone();
        for group in raw["hiddenGroups"].as_array().unwrap() {
            if let Some(local) = group["sourceID"].as_str().and_then(|a| d.local(a)) {
                p.groups_by_source
                    .entry(local.into())
                    .or_default()
                    .insert(group["name"].as_str().unwrap().into());
            }
        }
        let state = &raw["portableState"];
        let text = |v: &Value| v.as_str().unwrap_or("").to_string();
        let parents: HashMap<_, _> = state["dockSections"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| (text(&s["id"]), text(&s["name"])))
            .collect();
        for (list, dock) in [
            (&state["favoriteLists"], false),
            (&state["dockSections"], true),
            (&raw["collections"], false),
            (&raw["smartShelves"], false),
        ] {
            for row in list.as_array().unwrap() {
                let items = ids(&row["itemIDs"]);
                count += items.len();
                if row["isDefault"] == true {
                    l.favorites.extend(items);
                } else if dock && row["id"] == "dock-pin" {
                    p.pinned = items;
                } else {
                    let scope = match row["sourceID"].as_str() {
                        Some(key) => match d.local(key) {
                            Some(id) => id.to_owned(),
                            None => continue,
                        },
                        None => String::new(),
                    };
                    p.shelves.push(Shelf {
                        scope,
                        order: text(&row["order"]),
                        disabled: row["enabled"] == false,
                        genre: text(&row["query"]["genre"]),
                        person: text(&row["query"]["person"]),
                        languages: row["languageCodes"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .map(text)
                            .collect(),
                        min_minutes: row["query"]["minMinutes"].as_u64().unwrap_or_default() as u32,
                        max_minutes: row["query"]["maxMinutes"].as_u64().unwrap_or_default() as u32,
                        title: text(&row["name"]),
                        items,
                        dock,
                        parent: parents
                            .get(&text(&row["parentID"]))
                            .cloned()
                            .unwrap_or_default(),
                        kind: text(&row["kind"]),
                        symbol: text(&row["symbol"]),
                        query: text(&row["query"]["text"]),
                        watched: text(&row["query"]["watched"]),
                        min_year: row["query"]["minYear"].as_u64().unwrap_or_default() as u32,
                        max_year: row["query"]["maxYear"].as_u64().unwrap_or_default() as u32,
                        ..Default::default()
                    })
                }
            }
        }
        for row in state["history"].as_array().unwrap() {
            let Some(id) = map(row["id"].as_str().unwrap()) else {
                continue;
            };
            let duration = (row["duration"].as_f64().unwrap() * 1000.).round() as u64;
            let at = if row["completed"] == true {
                duration
            } else {
                (row["resumeAt"]
                    .as_f64()
                    .unwrap_or_else(|| row["seconds"].as_f64().unwrap())
                    * 1000.)
                    .round() as u64
            };
            let seen = chrono::DateTime::parse_from_rfc3339(row["updated"].as_str().unwrap())
                .unwrap()
                .timestamp()
                .max(0) as u64;
            if duration == 0 && d.entry(&id).is_some_and(|it| it.kind == Kind::Live) {
                history::visit(&mut l, &id, seen);
            } else {
                l.record(&id, at, duration, seen);
            }
            if id.contains(":episode:") {
                if let (Some(s), Some(e)) = (row["season"].as_u64(), row["episode"].as_u64()) {
                    p.episode_labels.insert(id.clone(), format!("S{s}·E{e}"));
                }
            }
            count += 1;
        }
        for row in raw["overrides"].as_array().unwrap() {
            if let (Some(id), Some(label)) = (map(&text(&row["id"])), row["title"].as_str()) {
                p.credits.insert(id, label.into());
            }
        }
        for row in raw["followedSeries"].as_array().unwrap() {
            if let Some(id) = map(&text(&row["id"])) {
                let prefix = format!("{id}:episode:");
                let episodes = ids(&row["episodeIDs"])
                    .into_iter()
                    .filter(|e| e.starts_with(&prefix))
                    .collect::<Vec<_>>();
                let fresh = ids(&row["newEpisodeIDs"])
                    .into_iter()
                    .filter(|e| episodes.contains(e))
                    .collect::<Vec<_>>();
                if !fresh.is_empty() {
                    p.fresh.insert(id.clone());
                    p.new_episodes.extend(fresh);
                }
                p.followed.insert(id, episodes);
            }
        }
        p.audio = text(&state["audioPreferences"]["audioLanguage"]);
        p.sub = text(&state["audioPreferences"]["subtitleLanguage"]);
        imported.update(&l);
        people.insert(candidate, p);
    }
    imported.select(start)?;
    *profiles = imported;
    home.people = people;
    Ok(count)
}
