//! Portable v1 is a second, validated copy alongside the full device snapshot.
//! Only provider aliases and item references travel, never playlist or media URLs.
use crate::*;
use chrono::{DateTime, Utc};
use dock_core::{portable, Source};
use serde_json::{json, Value};
const LANG: [&str; 10] = ["auto", "fr", "en", "de", "es", "it", "pt", "nl", "ar", "ja"];
const INVALID: &str = "Profils ou dossiers incompatibles avec cette Apple TV.";

fn time(epoch: u64) -> String {
    DateTime::<Utc>::from_timestamp(epoch.min(i64::MAX as u64) as i64, 0)
        .unwrap_or_default()
        .to_rfc3339()
}
fn token(scope: &str, item: &Item) -> Option<String> {
    if scope == "demo" {
        return Some(format!("demo:{}", item.id));
    }
    portable::item_reference(scope, item)
}
impl Personal {
    pub fn remember_episode(&mut self, source: Option<&Source>, episode: &Item) {
        let Some(source) = source else {
            return;
        };
        if episode.kind != Kind::Episode {
            return;
        }
        if let Some(reference) = portable::reference(source, &episode.id) {
            self.episode_refs
                .insert(item_key(&source.id(), episode), reference);
        }
    }
}
pub fn export(
    lib: &Library,
    source: Option<&Source>,
    catalog: &Catalog,
    source_id: &str,
    index: &Index,
    now: u64,
) -> Result<String, String> {
    let scope = source.map_or_else(|| "demo".to_owned(), portable::alias);
    let mut profiles = vec![];
    for (n, (name, p)) in std::iter::once((&lib.name, &lib.current))
        .chain(lib.others.iter())
        .enumerate()
    {
        let resolve = |id: &str| {
            index
                .lookup
                .get(id)
                .and_then(|&n| token(&scope, &catalog.items[n]))
                .or_else(|| p.episode_refs.get(id).cloned())
                .unwrap_or_else(|| format!("unresolved:tv-{id}"))
        };
        let items = |list: &[String]| list.iter().map(|s| resolve(s)).collect::<Vec<_>>();
        let mut profile = portable::empty_profile(&format!("tv-{n}"), name);
        profile["isChild"] = json!(p.child);
        profile["allowedIDs"] = json!(p.allowed.iter().map(|s| resolve(s)).collect::<Vec<_>>());
        profile["hiddenIDs"] = json!(p
            .hidden_items
            .iter()
            .map(|s| resolve(s))
            .collect::<Vec<_>>());
        let mut groups = BTreeSet::new();
        if !p.hidden.is_empty() {
            for row in &catalog.items {
                if !row.group.is_empty() {
                    groups.insert(row.group.as_str());
                }
            }
            profile["hiddenGroups"] = json!(groups
                .into_iter()
                .filter(|s| p.hidden.contains(&digest(&format!("{source_id}/{s}"))))
                .map(|name| json!({"sourceID":scope,"name":name}))
                .collect::<Vec<_>>());
        }
        let mut collections = vec![];
        let mut folders = vec![];
        if !p.pinned.is_empty() {
            let pins = p
                .pinned
                .iter()
                .map(|id| {
                    p.episode_pins
                        .get(id)
                        .and_then(|episode| p.episode_refs.get(episode))
                        .cloned()
                        .unwrap_or_else(|| resolve(id))
                })
                .collect::<Vec<_>>();
            folders.push(json!({"id":"tv-pins","name":"Épinglés","itemIDs":pins}));
        }
        for (i, l) in p.lists.iter().enumerate() {
            let mut value =
                json!({"id":format!("tv-list-{i}"),"name":l.name,"itemIDs":items(&l.ids)});
            if l.pinned || l.parent.is_some() || p.lists.iter().any(|v| v.parent == Some(i)) {
                if let Some(parent) = l.parent {
                    value["parentID"] = json!(format!("tv-list-{parent}"));
                }
                folders.push(value)
            } else {
                collections.push(value)
            }
        }
        profile["collections"] = Value::Array(collections);
        let state = &mut profile["portableState"];
        state["dockSections"] = Value::Array(folders);
        let mut favorites = vec![];
        for (category, kind) in [
            (Kind::Live, "live"),
            (Kind::Series, "series"),
            (Kind::Movie, "movie"),
        ] {
            let ids: Vec<_> = p
                .data
                .favorites
                .iter()
                .filter(|s| {
                    index.lookup.get(*s).map_or(category == Kind::Movie, |&i| {
                        catalog.items[i].kind == category
                    })
                })
                .map(|s| resolve(s))
                .collect();
            favorites.push(json!({"id":format!("tv-{kind}"),"name":"Favoris","kind":kind,"isDefault":true,"itemIDs":ids}));
        }
        state["favoriteLists"] = Value::Array(favorites);
        let mut history = vec![];
        let mut seen = BTreeSet::new();
        for id in p
            .recent
            .iter()
            .chain(p.last_episode.values())
            .chain(p.data.history.keys())
            .chain(p.watched.iter())
        {
            if !seen.insert(id) {
                continue;
            }
            let b = p.data.history.get(id);
            let mut row = json!({"id":resolve(id),"seconds":b.map_or(0.,|b|b.at as f64/1000.),"duration":b.map_or(0.,|b|b.length as f64/1000.),"completed":p.watched.contains(id),"updated":time(b.map_or(now,|b|b.seen))});
            if let Some((parent, _)) = p.last_episode.iter().find(|(_, episode)| *episode == id) {
                row["seriesID"] = json!(resolve(parent));
            }
            history.push(row);
        }
        state["history"] = Value::Array(history);
        let s = &p.settings;
        state["audioPreferences"] = json!({"audioLanguage":LANG[s.audio%10],"subtitleLanguage":LANG[s.subtitles%10],"subtitleMode":if s.captions{"auto"}else{"off"}});
        profiles.push(profile)
    }
    let raw=json!({"format":portable::FORMAT,"schemaVersion":1,"exportedAt":time(now),"profiles":profiles}).to_string();
    portable::preview(raw.as_bytes())?;
    Ok(raw)
}
/// Read after validation. A foreign alias is never paired by display name.
pub fn restore(
    bytes: &[u8],
    source: Option<&Source>,
    catalog: &Catalog,
    source_id: &str,
    index: &Index,
) -> Result<(Library, usize), String> {
    let payload = portable::preview(bytes)?;
    let scope = source.map_or_else(|| "demo".to_owned(), portable::alias);
    let mut table = HashMap::new();
    for (n, item) in catalog.items.iter().enumerate() {
        if let Some(token) = token(&scope, item) {
            table.insert(token, index.keys[n].clone());
        }
    }
    let episode = |id: &str| -> Option<(String, String)> {
        let full = portable::paired(source?, &scope, id)?;
        let (series, _) = full.split_once(":episode:")?;
        let parent = digest(&format!("{source_id}/{series}"));
        let child = digest(&format!("{source_id}/{full}"));
        index
            .lookup
            .contains_key(&parent)
            .then_some((parent, child))
    };
    let skipped = std::cell::Cell::new(0);
    let get = |v: &Value| {
        let id = v.as_str()?;
        if let Some(key) = table.get(id) {
            return Some(key.clone());
        }
        if let Some(key) = id
            .strip_prefix("unresolved:tv-")
            .filter(|k| k.len() == 64 && k.bytes().all(|c| c.is_ascii_hexdigit()))
        {
            return Some(key.to_string());
        }
        if let Some((_, child)) = episode(id) {
            return Some(child);
        }
        skipped.set(skipped.get() + 1);
        None
    };
    let ids = |v: &Value| {
        v.as_array()
            .into_iter()
            .flatten()
            .filter_map(get)
            .collect::<Vec<String>>()
    };
    let mut library = Library::default();
    let mut active = false;
    for entry in payload["profiles"].as_array().ok_or(INVALID)? {
        let name = valid_name(entry["name"].as_str().ok_or(INVALID)?).ok_or(INVALID)?;
        let mut p = Personal {
            child: entry["isChild"] == true,
            ..Default::default()
        };
        p.allowed = ids(&entry["allowedIDs"]).into_iter().collect();
        p.hidden_items = ids(&entry["hiddenIDs"]).into_iter().collect();
        p.allowed.retain(|id| !p.hidden_items.contains(id));
        for g in entry["hiddenGroups"].as_array().ok_or(INVALID)? {
            if g["sourceID"] == scope {
                p.hidden.insert(digest(&format!(
                    "{source_id}/{}",
                    g["name"].as_str().ok_or(INVALID)?
                )));
            } else {
                skipped.set(skipped.get() + 1);
            }
        }
        let state = &entry["portableState"];
        let audio = &state["audioPreferences"];
        let language = |key: &str| {
            LANG.iter()
                .position(|code| audio[key] == *code)
                .unwrap_or(0)
        };
        p.settings.audio = language("audioLanguage");
        p.settings.subtitles = language("subtitleLanguage");
        p.settings.captions = audio["subtitleMode"] != "off";
        let mut parents = vec![];
        let mut folders = HashMap::new();
        for (key, rows) in [
            ("favorite", &state["favoriteLists"]),
            ("collection", &entry["collections"]),
            ("dock", &state["dockSections"]),
        ] {
            for row in rows.as_array().ok_or(INVALID)? {
                let items = ids(&row["itemIDs"]);
                let id = row["id"].as_str().ok_or(INVALID)?;
                if key == "favorite" && row["isDefault"] == true {
                    p.data.favorites.extend(items);
                    continue;
                }
                if key == "dock" && id == "tv-pins" {
                    let mut pins = items;
                    for row_id in row["itemIDs"]
                        .as_array()
                        .ok_or(INVALID)?
                        .iter()
                        .filter_map(Value::as_str)
                    {
                        if let Some((parent, child)) = episode(row_id) {
                            if let Some(pin) = pins.iter_mut().find(|value| **value == child) {
                                *pin = parent.clone();
                                p.episode_refs.insert(child.clone(), row_id.to_owned());
                                p.episode_pins.insert(parent, child);
                            }
                        }
                    }
                    p.pinned = pins;
                    continue;
                }
                let name = row["name"].as_str().ok_or(INVALID)?;
                let n = p.add_list(name, None).ok_or(INVALID)?;
                p.lists[n].ids = items;
                p.lists[n].pinned = key == "dock";
                if key == "dock" {
                    folders.insert(id, n);
                    if let Some(parent) = row["parentID"].as_str() {
                        parents.push((n, parent))
                    }
                }
            }
        }
        for (i, parent) in parents {
            if !p.move_list(i, Some(*folders.get(parent).ok_or(INVALID)?)) {
                return Err(INVALID.into());
            }
        }
        for row in state["history"].as_array().ok_or(INVALID)?.iter().rev() {
            if let Some(id) = get(&row["id"]) {
                let seen = DateTime::parse_from_rfc3339(row["updated"].as_str().ok_or(INVALID)?)
                    .map_err(|_| INVALID)?
                    .timestamp()
                    .max(0) as u64;
                let seconds = row["resumeAt"]
                    .as_f64()
                    .or_else(|| row["seconds"].as_f64())
                    .unwrap_or_default();
                p.record(
                    &id,
                    seconds,
                    row["duration"].as_f64().unwrap_or_default(),
                    seen,
                );
                if row["completed"] == true {
                    p.watched.insert(id.clone());
                }
                let reference = row["id"].as_str().ok_or(INVALID)?;
                if let Some((parent, _)) = episode(reference) {
                    p.episode_refs.insert(id.clone(), reference.into());
                    p.recent.retain(|item| *item != id);
                    if let Some(target) = get(&row["seriesID"]) {
                        if target != parent {
                            return Err(INVALID.into());
                        }
                        p.last_episode.insert(parent, id);
                    }
                } else if let Some(parent) = get(&row["seriesID"]) {
                    p.last_episode.insert(parent, id);
                }
            }
        }
        if !active && !p.child {
            library.current = p;
            library.name = name;
            active = true;
        } else if library.others.insert(name, p).is_some() {
            return Err(INVALID.into());
        }
    }
    if !active || library.others.contains_key(&library.name) {
        return Err(INVALID.into());
    }
    Ok((library, skipped.get()))
}

/// NSUserDefaults on tvOS has a single, small quota. Snapshots can be
/// larger than the current library. Keep compressed copies atomically
/// alongside older plain-string values, with a bound on decompression.
pub fn pack(text: &str) -> Option<Vec<u8>> {
    use std::io::Write;
    if text.is_empty() || text.len() > portable::LIMIT {
        return None;
    }
    let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    enc.write_all(text.as_bytes()).ok()?;
    enc.finish().ok()
}
pub fn unpack(data: &[u8]) -> Option<String> {
    use std::io::Read;
    let mut text = String::new();
    flate2::read::GzDecoder::new(data)
        .take((portable::LIMIT + 1) as u64)
        .read_to_string(&mut text)
        .ok()?;
    (text.len() <= portable::LIMIT).then_some(text)
}

/// Merge a validated snapshot without replacing any profile or its parental controls.
pub fn append_profiles(current: &Library, imported: Library) -> Result<Library, String> {
    if current.others.len() + imported.others.len() + 2 > 12 {
        return Err("La restauration dépasserait la limite de douze profils.".into());
    }
    let mut next = current.clone();
    for (name, person) in std::iter::once((imported.name, imported.current)).chain(imported.others)
    {
        let mut candidate = name.clone();
        let mut n = 1;
        while next.name == candidate || next.others.contains_key(&candidate) {
            n += 1;
            candidate = format!("{} ({n})", name.chars().take(30).collect::<String>());
        }
        next.others.insert(candidate, person);
    }
    Ok(next)
}
#[cfg(test)]
mod merge_tests {
    use super::*;
    #[test]
    fn cloud_preserves_local_profiles_and_child_flags() {
        let mut imported = Library::default();
        imported.others.insert(
            "Famille".into(),
            Personal {
                child: true,
                ..Default::default()
            },
        );
        let current = Library::default();
        let mut next = append_profiles(&current, imported).unwrap();
        assert!(next.others["Famille"].child);
        assert!(next.others.contains_key("Principal (2)"));
        assert!(current.others.is_empty());
        for i in 0..9 {
            next.others.insert(i.to_string(), Personal::default());
        }
        assert!(append_profiles(&next, Library::default()).is_err());
    }
}
