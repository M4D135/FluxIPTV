//! Browser-compatible personal library v1. The user explicitly chooses one
//! previous source alias to bind. No URL, login, lock or key crosses devices.
mod file;
use super::house::*;
use chrono::{DateTime, Utc};
use dock_core::{portable as wire, Catalog, Kind, Source};
pub use file::{drive_file, Preview};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
fn date(now: u64) -> String {
    DateTime::<Utc>::from_timestamp(now as i64, 0)
        .unwrap_or_default()
        .to_rfc3339()
}
fn value(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn kind_name(k: Kind) -> &'static str {
    match k {
        Kind::Live => "live",
        Kind::Movie => "movie",
        _ => "series",
    }
}
fn kind(v: &Value) -> Kind {
    match value(v) {
        "movie" => Kind::Movie,
        "series" => Kind::Series,
        _ => Kind::Live,
    }
}
fn lang(s: &str) -> String {
    let v = s.split('-').next().unwrap_or_default();
    if (matches!(s, "original" | "auto" | "off") || (2..=3).contains(&v.len()))
        && v.bytes().all(|c| c.is_ascii_lowercase())
    {
        v.into()
    } else {
        "auto".into()
    }
}
fn mode(s: &str) -> String {
    if matches!(s, "forced" | "off" | "always") {
        s.into()
    } else {
        "auto".into()
    }
}
struct Links<'a> {
    source: &'a Source,
    scope: String,
    forward: HashMap<&'a str, (String, Kind)>,
    reverse: HashMap<String, Option<&'a str>>,
}
impl<'a> Links<'a> {
    fn new(source: &'a Source, catalog: &'a Catalog) -> Self {
        let mut links = Self {
            source,
            scope: wire::alias(source),
            forward: HashMap::new(),
            reverse: HashMap::new(),
        };
        for item in &catalog.items {
            if let Some(reference) = wire::item_reference(&links.scope, item) {
                if let Some((_, tail)) = reference.split_once(':') {
                    let local = links.reverse.entry(tail.into()).or_insert(Some(&item.id));
                    if *local != Some(&item.id) {
                        *local = None;
                    }
                }
                links.forward.insert(&item.id, (reference, item.kind));
            }
        }
        links
    }
    fn from(&self, alias: &str, x: &Value) -> Option<String> {
        let s = value(x);
        let (prefix, tail) = s.split_once(':')?;
        if !prefix.eq_ignore_ascii_case(alias) || alias.eq_ignore_ascii_case("unresolved") {
            return None;
        }
        if let Some(link) = self.reverse.get(tail) {
            return link.map(str::to_string);
        }
        let id = wire::paired(self.source, alias, s)?;
        // Old Rust M3U references are meaningful only in their original catalogue.
        if matches!(self.source, Source::Playlist(_)) && !self.forward.contains_key(id.as_str()) {
            return None;
        }
        Some(id)
    }
    fn to(&self, id: &str) -> Option<String> {
        if let Some((reference, _)) = self.forward.get(id) {
            return Some(reference.clone());
        }
        if matches!(self.source, Source::Playlist(_)) {
            return None;
        }
        wire::reference(self.source, id)
    }
    fn map<'s>(&self, ids: impl IntoIterator<Item = &'s String>) -> Vec<String> {
        ids.into_iter().filter_map(|s| self.to(s)).collect()
    }
    fn unmap(&self, alias: &str, v: &Value) -> Vec<String> {
        list(v)
            .iter()
            .filter_map(|id| self.from(alias, id))
            .collect()
    }
}
pub fn export(
    house: &House,
    source: &Source,
    catalog: &Catalog,
    now: u64,
) -> Result<String, String> {
    if house.current.child {
        return Err("Profil adulte nécessaire.".into());
    }
    let l = Links::new(source, catalog);
    let mut profiles = vec![];
    for (index, m) in std::iter::once(&house.current)
        .chain(&house.others)
        .enumerate()
    {
        let mut p = wire::empty_profile(&format!("tv-{index}"), &m.name);
        p["isChild"] = json!(m.child);
        p["allowedIDs"] = json!(l.map(&m.allowed));
        p["hiddenIDs"] = json!(l.map(&m.hidden));
        p["hiddenGroups"] = json!(m
            .groups
            .iter()
            .filter(|(scope, _)| scope == &l.scope)
            .filter_map(|(_, n)| Some(json!({"sourceID":l.scope,"name":label(n)?})))
            .collect::<Vec<_>>());
        let mut collections = vec![];
        let mut dock = vec![];
        let pins = l.map(&m.dock.pins);
        if !pins.is_empty() {
            dock.push(json!({"name":"Raccourcis","id":"shortcuts","itemIDs":pins,"symbol":"star"}));
        }
        let mut stars = vec![];
        for k in [Kind::Live, Kind::Movie, Kind::Series] {
            let refs = l.map(m.library.favorites.iter().filter(|s| {
                l.forward
                    .get(s.as_str())
                    .is_some_and(|(_, v)| kind_name(*v) == kind_name(k))
                    || (k == Kind::Series && s.contains(":episode:"))
            }));
            if !refs.is_empty() {
                stars.push(json!({"id":format!("tv-{}",kind_name(k)),"name":"Favoris","isDefault":true,"kind":kind_name(k),"itemIDs":refs}))
            }
        }
        for (i, f) in m.folders.iter().enumerate() {
            let mut row =
                json!({"name":f.name,"id":format!("tv-folder-{i}"),"itemIDs":l.map(&f.ids)});
            match f.section {
                Section::Dock => {
                    if let Some(parent) = f.parent {
                        row["parentID"] = json!(format!("tv-folder-{parent}"))
                    }
                    dock.push(row)
                }
                Section::Collection => collections.push(row),
                Section::Favorites(k) => {
                    row["kind"] = json!(kind_name(k));
                    row["isDefault"] = json!(false);
                    stars.push(row)
                }
            }
        }
        p["collections"] = json!(collections);
        p["portableState"]["dockSections"] = json!(dock);
        p["portableState"]["favoriteLists"] = json!(stars);
        let mut history = vec![];
        for id in m
            .library
            .history
            .keys()
            .chain(m.seen.iter())
            .collect::<BTreeSet<_>>()
        {
            let Some(reference) = l.to(id) else { continue };
            let book = m.library.history.get(id);
            let duration = book.map_or(0, |b| b.length) as f64 / 1000.;
            let seconds = book.map_or(0, |b| b.at) as f64 / 1000.;
            let mut r = json!({"id":reference,"seconds":seconds,"duration":duration,"completed":m.completed(id),"updated":date(book.map_or(now,|b|b.seen))});
            if m.seen.contains(id) && m.library.resume(id) > 0 {
                r["resumeAt"] = json!(seconds)
            }
            history.push(r);
        }
        p["portableState"]["history"] = json!(history);
        p["followedSeries"]=json!(m.follows.iter().filter_map(|(id,f)|Some(json!({"id":l.to(id)?,"name":label(&f.name)?,"sourceID":l.scope,"episodeIDs":l.map(&f.episodes),"newEpisodeIDs":l.map(&f.new),"initialized":f.initialized}))).collect::<Vec<_>>());
        p["overrides"] = json!(m
            .titles
            .iter()
            .filter_map(|(id, t)| Some(json!({"id":l.to(id)?,"title":label(t)?})))
            .collect::<Vec<_>>());
        let mut shelves = vec![];
        for (i, r) in m.smart.iter().enumerate() {
            if !r.bound.is_empty() && r.bound != l.scope {
                continue;
            }
            let mut query = json!(r.criteria);
            query["text"] = json!(r.text);
            query["watched"] =
                json!(["any", "seen", "unseen", "progress"][r.watched.min(3) as usize]);
            // The portable shelf schema calls this field languageCodes for
            // both kinds. Live uses country codes (as in the web client).
            let codes = if r.kind == Kind::Live && !r.countries.is_empty() {
                r.countries.clone()
            } else if r.language.is_empty() {
                r.languages.clone()
            } else {
                vec![r.language.clone()]
            };
            let mut shelf = json!({"id":format!("tv-rule-{i}"),"name":r.name,"kind":kind_name(r.kind),"query":query,"order":(match r.sort {1 => "name", 4 => "recent", _ => "provider"}),"languageCodes":codes});
            if !r.bound.is_empty() {
                shelf["sourceID"] = json!(l.scope);
            }
            if r.disabled {
                shelf["enabled"] = json!(false);
            }
            shelves.push(shelf);
        }
        p["smartShelves"] = json!(shelves);
        let s = &m.settings;
        p["preferences"]["hideSpoilers"] = json!(s.spoilers);
        p["preferences"]["textScale"] = json!(s.size as f64 / 100.);
        p["preferences"]["availableMinutes"] = json!(s.minutes);
        p["preferences"]["highContrast"] = json!(s.contrast);
        p["preferences"]["reduceMotion"] = json!(s.no_motion);
        p["portableState"]["audioPreferences"] = json!({"audioLanguage":lang(&s.audio),"subtitleLanguage":lang(&s.sub),"subtitleMode":mode(&s.sub_mode)});
        profiles.push(p)
    }
    let json =
        json!({"format":wire::FORMAT,"schemaVersion":1,"exportedAt":date(now),"profiles":profiles})
            .to_string();
    wire::preview(json.as_bytes())?;
    Ok(json)
}
pub fn aliases(v: &Value) -> Set {
    fn visit(s: &mut Set, v: &Value) {
        match v {
            Value::Array(a) => {
                for item in a {
                    visit(s, item)
                }
            }
            Value::Object(o) => {
                for (k, v) in o {
                    if matches!(
                        k.as_str(),
                        "itemIDs"
                            | "allowedIDs"
                            | "hiddenIDs"
                            | "id"
                            | "episodeIDs"
                            | "newEpisodeIDs"
                            | "sourceID"
                    ) {
                        for raw in list(v).iter().chain(std::iter::once(v)) {
                            let raw = value(raw);
                            let prefix = if k == "sourceID" {
                                raw
                            } else {
                                raw.split_once(':').map_or("", |t| t.0)
                            };
                            if !prefix.is_empty()
                                && !prefix.eq_ignore_ascii_case("unresolved")
                                && prefix.len() <= 256
                                && prefix
                                    .bytes()
                                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
                            {
                                s.insert(prefix.into());
                            }
                        }
                    }
                    visit(s, v);
                }
            }
            _ => {}
        }
    }
    let mut set = Set::default();
    visit(&mut set, v);
    set
}
/// Append profiles as new entries. Never replace local progress, locks or
/// grants. With no alias the import includes only settings and empty folders.
pub fn append(
    house: &mut House,
    src: &Source,
    c: &Catalog,
    v: &Value,
    alias: &str,
) -> Result<usize, String> {
    let profiles = list(&v["profiles"]);
    if house.current.child || profiles.len() + house.others.len() > 11 {
        return Err("Un profil adulte et des emplacements libres sont nécessaires.".into());
    }
    if profiles.iter().any(|p| p["isChild"] == true) && !house.protected() {
        return Err("Choisissez d’abord un code parental local.".into());
    }
    if !alias.is_empty() && !aliases(v).contains(alias) {
        return Err("Association invalide.".into());
    }
    let l = Links::new(src, c);
    let mut incoming = vec![];
    for p in profiles {
        let name = label(value(&p["name"])).ok_or("Nom de profil invalide.")?;
        let mut m = Member::new(&name, p["isChild"] == true);
        let prefs = &p["preferences"];
        m.settings.spoilers = prefs["hideSpoilers"] == true;
        m.settings.contrast = prefs["highContrast"] == true;
        m.settings.no_motion = prefs["reduceMotion"] == true;
        m.settings.minutes = prefs["availableMinutes"]
            .as_u64()
            .unwrap_or_default()
            .min(1440) as u32;
        m.settings.size =
            (prefs["textScale"].as_f64().unwrap_or(1.).clamp(1., 1.6) * 100.).round() as u8;
        let state = &p["portableState"];
        let aud = &state["audioPreferences"];
        m.settings.audio = lang(value(&aud["audioLanguage"]));
        m.settings.sub = lang(value(&aud["subtitleLanguage"]));
        m.settings.sub_mode = mode(value(&aud["subtitleMode"]));
        m.allowed.extend(l.unmap(alias, &p["allowedIDs"]));
        m.hidden.extend(l.unmap(alias, &p["hiddenIDs"]));
        for g in list(&p["hiddenGroups"])
            .iter()
            .filter(|g| g["sourceID"] == alias)
        {
            if let Some(name) = label(value(&g["name"])) {
                m.groups.insert((l.scope.clone(), name));
            }
        }
        for (folders, section) in [
            (&state["dockSections"], Section::Dock),
            (&p["collections"], Section::Collection),
            (&state["favoriteLists"], Section::Favorites(Kind::Live)),
        ] {
            // The first web section holds loose shortcuts. It is not a folder
            // and must not shift parent indices of the actual folders.
            let shortcut = |row: &Value| section == Section::Dock && row["id"] == "shortcuts";
            let ids: BTreeMap<_, _> = list(folders)
                .iter()
                .filter(|row| !shortcut(row))
                .enumerate()
                .map(|(i, d)| (value(&d["id"]), i + m.folders.len()))
                .collect();
            for row in list(folders) {
                let items = l.unmap(alias, &row["itemIDs"]);
                if shortcut(row) {
                    m.dock.pins = items;
                    continue;
                }
                let section = if matches!(section, Section::Favorites(_)) {
                    if row["isDefault"] == true {
                        m.library.favorites.extend(items);
                        continue;
                    }
                    Section::Favorites(kind(&row["kind"]))
                } else {
                    section
                };
                let parent = if section == Section::Dock {
                    ids.get(value(&row["parentID"])).copied()
                } else {
                    None
                };
                m.folders.push(Folder {
                    section,
                    name: label(value(&row["name"])).ok_or("Nom de dossier invalide.")?,
                    ids: items,
                    parent,
                });
            }
        }
        for r in list(&state["history"]) {
            let Some(id) = l.from(alias, &r["id"]) else {
                continue;
            };
            let at = r["resumeAt"]
                .as_f64()
                .or_else(|| r["seconds"].as_f64())
                .unwrap_or_default();
            let updated = DateTime::parse_from_rfc3339(value(&r["updated"]))
                .map(|d| d.timestamp().max(0) as u64)
                .unwrap_or_default();
            m.library.record(
                &id,
                (at * 1000.).round() as u64,
                (r["duration"].as_f64().unwrap_or_default() * 1000.).round() as u64,
                updated,
            );
            if r["completed"] == true {
                m.seen.insert(id);
            }
        }
        for r in list(&p["overrides"]) {
            if let (Some(id), Some(title)) = (l.from(alias, &r["id"]), label(value(&r["title"]))) {
                m.titles.insert(id, title);
            }
        }
        for r in list(&p["followedSeries"]) {
            if let (Some(id), Some(name)) = (l.from(alias, &r["id"]), label(value(&r["name"]))) {
                let episodes: Set = l.unmap(alias, &r["episodeIDs"]).into_iter().collect();
                let new = l
                    .unmap(alias, &r["newEpisodeIDs"])
                    .into_iter()
                    .filter(|k| episodes.contains(k))
                    .collect();
                m.follows.insert(
                    id,
                    Follow {
                        name,
                        episodes,
                        new,
                        initialized: r["initialized"] == true,
                    },
                );
            }
        }
        for r in list(&p["smartShelves"]) {
            let scoped = !r["sourceID"].is_null();
            if scoped && r["sourceID"] != alias {
                continue;
            }
            if let Some(name) = label(value(&r["name"])) {
                let text = checked_text(value(&r["query"]["text"]), 256).unwrap_or_default();
                let mut criteria: crate::shelves::Criteria =
                    serde_json::from_value(r["query"].clone()).unwrap_or_default();
                criteria.genre = checked_text(&criteria.genre, 100).unwrap_or_default();
                criteria.person = checked_text(&criteria.person, 100).unwrap_or_default();
                let mut languages = list(&r["languageCodes"])
                    .iter()
                    .filter_map(|v| label(value(v)))
                    .collect::<Vec<_>>();
                let kind = kind(&r["kind"]);
                // Preserve older Android rules containing lowercase language
                // codes even on live shelves.
                let countries = if kind == Kind::Live
                    && languages
                        .iter()
                        .all(|c| c == "unclassified" || c.bytes().all(|b| b.is_ascii_uppercase()))
                {
                    std::mem::take(&mut languages)
                } else {
                    vec![]
                };
                let language = if languages.len() == 1 {
                    languages.remove(0)
                } else {
                    String::new()
                };
                m.smart.push(Rule {
                    name,
                    text,
                    criteria,
                    languages,
                    countries,
                    bound: if scoped {
                        l.scope.clone()
                    } else {
                        String::new()
                    },
                    disabled: r["enabled"] == false,
                    kind,
                    language,
                    watched: match value(&r["query"]["watched"]) {
                        "seen" => 1,
                        "unseen" => 2,
                        "progress" => 3,
                        _ => 0,
                    },
                    sort: match value(&r["order"]) {
                        "name" => 1,
                        "recent" => 4,
                        _ => 0,
                    },
                });
            }
        }
        incoming.push(m);
    }
    house.others.extend(incoming);
    Ok(profiles.len())
}
#[cfg(test)]
#[path = "../tests/unit/backup.rs"]
mod tests;
