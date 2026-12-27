//! Read a single desktop playback snapshot selected by an adult. Never import
//! network settings, inferred title matches or an identifier from another account.
use super::*;
use dock_playback::Bookmark;
use std::collections::{HashMap, HashSet};

const BAD: &str = "Historique PC invalide ou incompatible.";
const MAX: u64 = 16 * 1024 * 1024;
#[derive(Default)]
pub(super) struct History {
    pub marks: BTreeMap<String, Bookmark>,
    pub choices: personal::ImportedTracks,
}

fn track(value: &Value) -> Option<personal::TrackChoice> {
    let mut choice: personal::TrackChoice = serde_json::from_value(value.clone()).ok()?;
    if choice.off {
        return Some(personal::TrackChoice {
            off: true,
            ..Default::default()
        });
    }
    choice.label = choice.label.trim().to_owned();
    if choice.label.len() > 160
        || choice.label.chars().any(char::is_control)
        || choice.label.contains(['/', '@', '?', '='])
    {
        return None;
    }
    choice.language = choice
        .language
        .split(['-', '_'])
        .next()?
        .to_ascii_lowercase();
    if !(2..=3).contains(&choice.language.len())
        || !choice.language.bytes().all(|c| c.is_ascii_lowercase())
        || choice.language == "und"
    {
        choice.language.clear();
    }
    (!choice.label.is_empty() || !choice.language.is_empty()).then_some(choice)
}

fn digest(prefix: &str, id: &str) -> String {
    use ring::digest::{Context, SHA256};
    let mut sha = Context::new(&SHA256);
    sha.update(prefix.as_bytes());
    sha.update(b"\n");
    sha.update(id.as_bytes());
    sha.finish()
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn seconds(value: &Value) -> Option<u64> {
    let s = value.as_f64()?;
    (0.0..=31536000.)
        .contains(&s)
        .then(|| (s * 1000.).round() as u64)
}

fn convert(doc: &Value, source: &Source, cat: &Catalog) -> Result<History, String> {
    let dict = doc.as_object().ok_or(BAD)?;
    for (name, value) in dict {
        match name.as_str() {
            "recents" if value.is_array() => {}
            "progress" | "viewed" | "episodeRefs" | "measuredDurations" | "trackChoices"
                if value.is_object() => {}
            _ => return Err(BAD.into()),
        }
    }
    let scope = wire::alias(source);
    let namespace = match source {
        Source::Playlist(_) => "m3u".to_owned(),
        Source::Xtream {
            server, username, ..
        } => {
            let u = url::Url::parse(server).map_err(|_| BAD)?;
            format!(
                "xtream:{}{}:{}",
                u.origin().ascii_serialization(),
                u.path(),
                username
            )
        }
    };
    let recent = doc["recents"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .take(70)
        .enumerate()
        .map(|(pos, key)| (key, 70 - pos as u64))
        .collect::<HashMap<_, _>>();
    let mut keys: HashSet<&str> = recent.keys().copied().collect();
    for field in ["progress", "viewed"] {
        if let Some(fields) = doc[field].as_object() {
            keys.extend(fields.keys().map(String::as_str));
        }
    }
    let saved = doc["trackChoices"].as_object();
    if let Some(tracks) = saved {
        if tracks.len() > 200 {
            return Err(BAD.into());
        }
        keys.extend(
            tracks
                .keys()
                .map(|k| k.strip_prefix("series:").unwrap_or(k)),
        );
    }
    if keys.is_empty() {
        return Err(BAD.into());
    }
    let mut refs: HashMap<String, Option<&str>> = HashMap::new();
    let mut series = HashSet::new();
    for it in &cat.items {
        let Some(reference) = wire::item_reference(&scope, it) else {
            continue;
        };
        if it.kind == Kind::Series {
            series.insert(it.id.as_str());
        }
        let Some((_, tail)) = reference.split_once(':') else {
            continue;
        };
        let hash = digest(&namespace, tail);
        if keys.contains(hash.as_str())
            || keys.contains(reference.as_str())
            || it.kind == Kind::Movie && keys.contains(format!("{scope}:version-{tail}").as_str())
        {
            refs.entry(reference)
                .and_modify(|previous| *previous = None)
                .or_insert(Some(&it.id));
        }
    }
    let mut out = History::default();
    let mut index = HashMap::new();
    for reference in refs.keys() {
        if let Some((_, tail)) = reference.split_once(':') {
            index.insert(digest(&namespace, tail), reference.as_str());
        }
    }
    for k in keys {
        let physical = doc["viewed"][k]["physicalID"].as_str();
        let direct = k
            .strip_prefix(&format!("{scope}:version-"))
            .filter(|v| v.starts_with("movie-"))
            .map(|v| format!("{scope}:{v}"));
        let reference = if let Some(r) = direct.as_deref() {
            r
        } else if let Some(&r) = index.get(k) {
            r
        } else if refs.contains_key(k) {
            k
        } else if let Some(episode) = doc["episodeRefs"][k].as_str() {
            let Some((alias, tail)) = episode.split_once(':') else {
                continue;
            };
            if alias != scope || !tail.starts_with("episode-") || digest(&namespace, tail) != k {
                continue;
            }
            episode
        } else {
            continue;
        };
        if physical.is_some_and(|p| p != reference) {
            continue;
        }
        let id = if let Some(Some(id)) = refs.get(reference) {
            (*id).to_owned()
        } else if let Some(id) = wire::paired(source, &scope, reference) {
            if !id
                .split_once(":episode:")
                .is_some_and(|(parent, _)| series.contains(parent))
            {
                continue;
            }
            id
        } else {
            continue;
        };
        if let Some(saved) = saved {
            let series_key = format!("series:{k}");
            let key = if series.contains(id.as_str()) {
                series_key.as_str()
            } else {
                k
            };
            if let Some(entry) = saved.get(key) {
                let pair = [track(&entry["audio"]), track(&entry["subtitles"])];
                if pair.iter().any(Option::is_some) {
                    out.choices.insert(id.clone(), pair);
                }
            }
        }
        let v = &doc["viewed"][k];
        let length = seconds(&v["duration"])
            .or_else(|| seconds(&doc["measuredDurations"][reference]))
            .unwrap_or(0);
        let at = if v["completed"] == true {
            length
        } else if let Some(at) = seconds(&doc["progress"][k]) {
            at
        } else if let Some(f) = v["fraction"].as_f64().filter(|v| (0.0..=1.0).contains(v)) {
            (length as f64 * f).round() as u64
        } else {
            0
        };
        if at > length || (at == 0 && !recent.contains_key(k) && !v.is_object()) {
            continue;
        }
        let seen = v["time"]
            .as_u64()
            .map(|ms| ms / 1000)
            .filter(|s| *s <= now() + 86400)
            .or_else(|| recent.get(k).copied())
            .unwrap_or_default();
        if out.marks.get(&id).is_none_or(|old| old.seen < seen) {
            out.marks.insert(id, Bookmark { at, length, seen });
        }
    }
    Ok(out)
}

pub(super) fn read(path: PathBuf, source: Source, cat: Catalog) -> Result<Outcome, String> {
    let mut raw = vec![];
    let file = File::open(path).map_err(|_| BAD)?;
    if !file.metadata().is_ok_and(|m| m.is_file() && m.len() <= MAX) {
        return Err(BAD.into());
    }
    file.take(MAX + 1).read_to_end(&mut raw).map_err(|_| BAD)?;
    if raw.len() as u64 > MAX {
        return Err(BAD.into());
    }
    let marks = convert(
        &serde_json::from_slice(&raw).map_err(|_| BAD)?,
        &source,
        &cat,
    )?;
    Ok(Outcome::History(marks))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn exact_account_and_valid_parent_are_required_for_progress() {
        let src =
            Source::parse("https://tv.invalid/get.php?username=test&password=example").unwrap();
        let scope = wire::alias(&src);
        let mut cat = Catalog::default();
        for (kind, tail) in [
            (Kind::Movie, "movie:1"),
            (Kind::Series, "series:2"),
            (Kind::Live, "live:3"),
        ] {
            cat.items.push(Item {
                kind,
                id: format!("{}:{tail}", src.id()),
                ..Default::default()
            });
        }
        let key = |id| digest("xtream:https://tv.invalid/:test", id);
        let ep = key("episode-2-9");
        let movie = key("movie-1");
        let doc = json!({"viewed":{&movie:{"duration":90,"completed":true},"orphan":{"duration":100}},
            "progress":{&ep:32},"episodeRefs":{&ep:format!("{scope}:episode-2-9")},
            "measuredDurations":{format!("{scope}:episode-2-9"):120},"recents":[key("live-3")]});
        let marks = convert(&doc, &src, &cat).unwrap().marks;
        assert_eq!(marks.len(), 3);
        assert_eq!(marks[&cat.items[0].id].at, 90000);
        assert_eq!(marks[&format!("{}:episode:9", cat.items[1].id)].at, 32000);
        cat.items.remove(1);
        assert_eq!(convert(&doc, &src, &cat).unwrap().marks.len(), 2);
        let other =
            Source::parse("https://other.invalid/get.php?username=test&password=example").unwrap();
        assert!(convert(&doc, &other, &cat).unwrap().marks.is_empty());
        assert!(convert(&json!({"recents":{} }), &src, &cat).is_err());
    }

    #[test]
    fn track_only_snapshot_obeys_scope_and_does_not_create_history() {
        let source =
            Source::parse("https://tv.invalid/get.php?username=test&password=example").unwrap();
        let other =
            Source::parse("https://tv.invalid/get.php?username=other&password=example").unwrap();
        let cat = Catalog {
            items: [(Kind::Movie, "movie:1"), (Kind::Series, "series:2")]
                .into_iter()
                .map(|(kind, id)| Item {
                    kind,
                    id: format!("{}:{id}", source.id()),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        };
        let movie = digest("xtream:https://tv.invalid/:test", "movie-1");
        let series = format!(
            "series:{}",
            digest("xtream:https://tv.invalid/:test", "series-2")
        );
        let doc = json!({"trackChoices":{
            &movie:{"audio":{"language":"fr-CA","label":"Français","off":false},"subtitles":{"off":true}},
            &series:{"subtitles":{"language":"en","label":"English"}},
            "unrelated":{"audio":{"language":"de"}}
        }});
        let data = convert(&doc, &source, &cat).unwrap();
        assert!(data.marks.is_empty());
        assert_eq!(data.choices.len(), 2);
        let pair = &data.choices[&cat.items[0].id];
        assert_eq!(pair[0].as_ref().unwrap().language, "fr");
        assert!(pair[1].as_ref().unwrap().off);
        assert!(convert(&doc, &other, &cat).unwrap().choices.is_empty());
        assert!(track(&json!({"label":"https://tv.invalid/","language":"fr"})).is_none());
    }
}
