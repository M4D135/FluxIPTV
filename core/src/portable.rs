//! Portable library v1, shared by native and web clients. Legacy source aliases
//! are never bound merely because a provider or a title has the same name.
use crate::{Item, Source};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
pub const LIMIT: usize = 2 * 1024 * 1024;
pub const FORMAT: &str = "dockiptv-personal-library";
const INVALID: &str = "Sauvegarde personnelle invalide ou incompatible.";
pub fn alias(source: &Source) -> String {
    let id = match source {
        Source::Playlist(_) => source.id(),
        Source::Xtream {
            server, username, ..
        } => {
            let base = url::Url::parse(server)
                .map(|u| format!("{}{}", u.origin().ascii_serialization(), u.path()))
                .unwrap_or_default();
            crate::stable_id(&format!("xtream:{base}:{username}"))
        }
    };
    format!(
        "{}-{}-{}-{}-{}",
        &id[..8],
        &id[8..12],
        &id[12..16],
        &id[16..20],
        &id[20..]
    )
}
fn digits(s: &str) -> bool {
    !s.is_empty() && s.len() <= 32 && s.bytes().all(|b| b.is_ascii_digit())
}
fn hex(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit())
}
fn key(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 256
        && !matches!(s, "__proto__" | "constructor" | "prototype")
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._:-".contains(&b))
}
pub fn reference(source: &Source, id: &str) -> Option<String> {
    let scope = source.id();
    let parts: Vec<_> = id.split(':').collect();
    let tail = match parts.as_slice() {
        [s, k @ ("movie" | "series" | "live"), v] if *s == scope && digits(v) => format!("{k}-{v}"),
        [s, "series", v, "episode", ep] if *s == scope && digits(v) && digits(ep) => {
            format!("episode-{v}-{ep}")
        }
        [v] if hex(v) && matches!(source, Source::Playlist(_)) => format!("m3u-rust-{v}"),
        _ => return None,
    };
    Some(format!("{}:{tail}", alias(source)))
}
pub fn paired(source: &Source, selected_alias: &str, reference: &str) -> Option<String> {
    let (a, t) = reference.split_once(':')?;
    if !a.eq_ignore_ascii_case(selected_alias) || !key(a) || a.eq_ignore_ascii_case("unresolved") {
        return None;
    }
    let scope = source.id();
    let fields: Vec<_> = t.split('-').collect();
    match fields.as_slice() {
        [k @ ("movie" | "series" | "live"), v]
            if digits(v) && matches!(source, Source::Xtream { .. }) =>
        {
            Some(format!("{scope}:{k}:{v}"))
        }
        ["episode", v, ep]
            if digits(v) && digits(ep) && matches!(source, Source::Xtream { .. }) =>
        {
            Some(format!("{scope}:series:{v}:episode:{ep}"))
        }
        ["m3u", "rust", v] if hex(v) && matches!(source, Source::Playlist(_)) => {
            Some((*v).to_owned())
        }
        _ => None,
    }
}
pub fn empty_profile(id: &str, name: &str) -> Value {
    json!({"id":id,"name":name,"isChild":false,"allowedIDs":[],"hiddenIDs":[],"hiddenGroups":[],
        "collections":[],"followedSeries":[],"overrides":[],"smartShelves":[],
        "preferences":{"hideSpoilers":false,"homeSections":["continue","followed","favorites","recent","live","collections","smart"],"availableMinutes":0,"textScale":1,"highContrast":false,"reduceMotion":false},
        "portableState":{"favoriteLists":[],"dockSections":[],"history":[],
            "audioPreferences":{"audioLanguage":"auto","subtitleLanguage":"auto","subtitleMode":"auto"}}})
}
fn safe(s: &str) -> bool {
    let v = s
        .to_ascii_lowercase()
        .split_whitespace()
        .collect::<String>();
    !s.trim().is_empty()
        && !s
            .chars()
            .any(|c| c.is_control() && !c.is_ascii_whitespace())
        && !v.contains("://")
        && !["password", "passwd", "access_token", "api_key"]
            .iter()
            .any(|k| v.contains(&format!("{k}=")) || v.contains(&format!("{k}:")))
}
fn keys(v: &Value, allowed: &str) -> bool {
    v.as_object()
        .is_some_and(|o| o.keys().all(|k| allowed.split_whitespace().any(|a| a == k)))
}
fn ids(v: &Value) -> bool {
    let Some(list) = v.as_array() else {
        return false;
    };
    let mut seen = HashSet::new();
    list.len() <= 100000
        && list
            .iter()
            .all(|x| x.as_str().is_some_and(|s| key(s) && seen.insert(s)))
}
fn valid_time(t: &Value) -> bool {
    t.as_str()
        .is_some_and(|s| chrono::DateTime::parse_from_rfc3339(s).is_ok())
}
fn rows(v: &Value, limit: usize) -> Result<&[Value], String> {
    let items = v.as_array().filter(|a| a.len() <= limit).ok_or(INVALID)?;
    let mut seen = HashSet::new();
    if !items
        .iter()
        .all(|x| x["id"].as_str().is_some_and(|s| key(s) && seen.insert(s)))
    {
        return Err(INVALID.into());
    }
    Ok(items)
}
fn optional(v: &Value, test: impl FnOnce(&Value) -> bool) -> bool {
    v.is_null() || test(v)
}
fn bounded(v: &Value, max: usize, empty: bool) -> bool {
    v.as_str().is_some_and(|s| {
        s.encode_utf16().count() <= max && (empty && s.trim().is_empty() || safe(s))
    })
}
fn integer(v: &Value, lo: u64, hi: u64) -> bool {
    v.as_u64().is_some_and(|n| (lo..=hi).contains(&n))
}
pub fn valid_language(s: &str) -> bool {
    if matches!(s, "auto" | "original" | "off") {
        return true;
    }
    let mut parts = s.split('-');
    let alpha = parts.next().unwrap_or_default();
    (2..=3).contains(&alpha.len())
        && alpha.bytes().all(|c| c.is_ascii_lowercase())
        && parts.enumerate().all(|(i, s)| {
            i < 2 && (2..=8).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_alphanumeric())
        })
}
fn artwork(v: &Value) -> bool {
    let Some(s) = v.as_str().filter(|s| s.len() <= 2048) else {
        return false;
    };
    let Ok(url) = url::Url::parse(s) else {
        return false;
    };
    let Some(url::Host::Domain(host)) = url.host() else {
        return false;
    };
    let path = url.path().to_ascii_lowercase();
    matches!(url.scheme(), "http" | "https")
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && url.query().is_none()
        && url.fragment().is_none()
        && host.contains('.')
        && !host.ends_with('.')
        && ![".local", ".lan", ".internal", ".localhost"]
            .iter()
            .any(|k| host.ends_with(k))
        && !path.contains('%')
        && !path
            .split('/')
            .filter_map(|s| s.split('.').next())
            .any(|s| {
                matches!(
                    s,
                    "live"
                        | "movie"
                        | "series"
                        | "player_api"
                        | "xmltv"
                        | "playlist"
                        | "token"
                        | "password"
                )
            })
        && matches!(
            path.rsplit('.').next(),
            Some("jpg" | "jpeg" | "png" | "webp" | "gif" | "avif")
        )
}
fn rule(row: &Value) -> bool {
    let q = &row["query"];
    if !keys(
        row,
        "id name kind query order sourceID languageCodes enabled",
    ) || !bounded(&row["name"], 60, false)
        || !matches!(row["kind"].as_str(), Some("live" | "movie" | "series"))
        || !matches!(row["order"].as_str(), Some("provider" | "recent" | "name"))
        || !optional(&row["sourceID"], |v| v.as_str().is_some_and(key))
        || !optional(&row["enabled"], Value::is_boolean)
        || !optional(&row["languageCodes"], |v| {
            ids(v)
                && v.as_array().is_some_and(|a| {
                    a.len() <= 60
                        && a.iter().all(|v| {
                            v.as_str().is_some_and(|s| {
                                s == "unclassified"
                                    || (2..=3).contains(&s.len())
                                        && s.bytes().all(|c| c.is_ascii_alphabetic())
                            })
                        })
                })
        })
        || !keys(
            q,
            "text genre person minYear maxYear minMinutes maxMinutes watched",
        )
        || !optional(&q["watched"], |v| {
            matches!(v.as_str(), Some("any" | "seen" | "unseen" | "progress"))
        })
    {
        return false;
    }
    for (field, size) in [("text", 256), ("genre", 100), ("person", 100)] {
        if !optional(&q[field], |v| bounded(v, size, true)) {
            return false;
        }
    }
    for (min, max, low, high) in [
        ("minYear", "maxYear", 1800, 2199),
        ("minMinutes", "maxMinutes", 1, 1440),
    ] {
        if !optional(&q[min], |v| integer(v, low, high))
            || !optional(&q[max], |v| integer(v, low, high))
            || q[min].as_u64().unwrap_or(low) > q[max].as_u64().unwrap_or(high)
        {
            return false;
        }
    }
    true
}
fn validate_extensions(p: &Value) -> Result<(), String> {
    let pref = &p["preferences"];
    if !keys(
        pref,
        "hideSpoilers homeSections availableMinutes textScale highContrast reduceMotion",
    ) || !["hideSpoilers", "highContrast", "reduceMotion"]
        .iter()
        .all(|&k| pref[k].is_boolean())
        || !integer(&pref["availableMinutes"], 0, 1440)
        || !pref["textScale"]
            .as_f64()
            .is_some_and(|x| (1.0..=1.6).contains(&x))
        || !ids(&pref["homeSections"])
        || !pref["homeSections"].as_array().is_some_and(|a| {
            a.iter().all(|v| {
                matches!(
                    v.as_str(),
                    Some(
                        "continue"
                            | "followed"
                            | "favorites"
                            | "recent"
                            | "live"
                            | "collections"
                            | "smart"
                    )
                )
            })
        })
    {
        return Err(INVALID.into());
    }
    let state = &p["portableState"];
    let audio = &state["audioPreferences"];
    if !keys(audio, "audioLanguage subtitleLanguage subtitleMode")
        || !matches!(
            audio["subtitleMode"].as_str(),
            Some("auto" | "off" | "forced" | "always")
        )
        || !["audioLanguage", "subtitleLanguage"]
            .iter()
            .all(|&k| audio[k].as_str().is_some_and(valid_language))
    {
        return Err(INVALID.into());
    }
    let mut groups = HashSet::new();
    for row in p["hiddenGroups"].as_array().ok_or(INVALID)? {
        if !keys(row, "sourceID name")
            || !bounded(&row["name"], 256, false)
            || !groups.insert((row["sourceID"].as_str(), row["name"].as_str()))
        {
            return Err(INVALID.into());
        }
    }
    for row in rows(&p["overrides"], 10000)? {
        if !keys(row, "id title synopsis artworkURL tmdbID")
            || !optional(&row["title"], |v| bounded(v, 256, false))
            || !optional(&row["synopsis"], |v| bounded(v, 10000, true))
            || !optional(&row["artworkURL"], artwork)
            || !optional(&row["tmdbID"], |v| {
                v.as_str()
                    .is_some_and(|s| digits(s) && s.len() <= 10 && !s.starts_with('0'))
            })
        {
            return Err(INVALID.into());
        }
    }
    if !rows(&p["smartShelves"], 100)?.iter().all(rule) {
        return Err(INVALID.into());
    }
    for row in rows(&p["followedSeries"], 2000)? {
        if !keys(
            row,
            "id sourceID name episodeIDs newEpisodeIDs initialized observedAt",
        ) || !row["sourceID"].as_str().is_some_and(key)
            || !row["initialized"].is_boolean()
            || !optional(&row["observedAt"], valid_time)
            || !bounded(&row["name"], 256, false)
        {
            return Err(INVALID.into());
        }
        let ep: HashSet<_> = row["episodeIDs"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .filter_map(Value::as_str)
            .collect();
        if ep.len() > 10000
            || !row["newEpisodeIDs"]
                .as_array()
                .ok_or(INVALID)?
                .iter()
                .all(|e| e.as_str().is_some_and(|s| ep.contains(s)))
        {
            return Err(INVALID.into());
        }
    }
    Ok(())
}
pub fn preview(bytes: &[u8]) -> Result<Value, String> {
    if bytes.len() > LIMIT {
        return Err("La sauvegarde dépasse 2 Mio.".into());
    }
    let data: Value = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
    if !keys(&data, "format schemaVersion exportedAt profiles")
        || data["format"] != FORMAT
        || data["schemaVersion"] != 1
        || !valid_time(&data["exportedAt"])
    {
        return Err(INVALID.into());
    }
    let profiles = rows(&data["profiles"], 12)?;
    if !profiles.iter().any(|p| p["isChild"] == false) {
        return Err(INVALID.into());
    }
    for p in profiles {
        if !keys(p,"id name isChild allowedIDs hiddenIDs hiddenGroups collections followedSeries overrides smartShelves preferences portableState")
        ||!p["name"].as_str().is_some_and(|s|safe(s)&&s.chars().count()<=60)||!p["isChild"].is_boolean()||!ids(&p["allowedIDs"])||!ids(&p["hiddenIDs"])
        || !p["hiddenGroups"].as_array().is_some_and(|a|a.len()<=5000 && a.iter().all(|r|r["sourceID"].as_str().is_some_and(key)&&r["name"].as_str().is_some_and(safe)))
        ||!p["preferences"].is_object(){return Err(INVALID.into())}
        let state = &p["portableState"];
        if !keys(state, "favoriteLists dockSections history audioPreferences")
            || !state["audioPreferences"].is_object()
        {
            return Err(INVALID.into());
        }
        let mut parents = HashMap::new();
        for (list, kind) in [
            (&state["favoriteLists"], 0),
            (&state["dockSections"], 1),
            (&p["collections"], 2),
        ] {
            for row in rows(list, 500)? {
                if !row["name"]
                    .as_str()
                    .is_some_and(|s| safe(s) && s.chars().count() <= 60)
                    || !ids(&row["itemIDs"])
                {
                    return Err(INVALID.into());
                }
                let schema = match kind {
                    0 => "id name kind itemIDs isDefault",
                    1 => "id name itemIDs parentID symbol",
                    _ => "id name itemIDs",
                };
                if !keys(row, schema)
                    || !optional(&row["parentID"], |v| v.as_str().is_some_and(key))
                    || !optional(&row["symbol"], |v| bounded(v, 80, false))
                    || kind == 2 && row["itemIDs"].as_array().is_some_and(|a| a.len() > 10000)
                {
                    return Err(INVALID.into());
                }
                if kind == 0
                    && (!matches!(row["kind"].as_str(), Some("live" | "movie" | "series"))
                        || !row["isDefault"].is_boolean())
                {
                    return Err(INVALID.into());
                }
                if kind == 1 {
                    parents.insert(row["id"].as_str().ok_or(INVALID)?, row["parentID"].as_str());
                }
            }
        }
        for id in parents.keys() {
            let mut cursor = Some(*id);
            let mut visited = HashSet::new();
            while let Some(k) = cursor {
                if !visited.insert(k) {
                    return Err("Dossier du dock circulaire.".into());
                }
                cursor = *parents.get(k).ok_or(INVALID)?;
            }
        }
        for row in rows(&state["history"], 10000)? {
            if !keys(
                row,
                "id seconds duration completed updated resumeAt seriesID season episode",
            ) || !optional(&row["seriesID"], |v| v.as_str().is_some_and(key))
                || !optional(&row["season"], |v| integer(v, 0, 10000))
                || !optional(&row["episode"], |v| integer(v, 0, 100000))
            {
                return Err(INVALID.into());
            }
            let duration = row["duration"]
                .as_f64()
                .filter(|v| (0.0..=604800.).contains(v))
                .ok_or(INVALID)?;
            for field in ["seconds", "resumeAt"] {
                if field == "resumeAt" && row[field].is_null() {
                    continue;
                }
                let pos = row[field].as_f64().ok_or(INVALID)?;
                if !(0.0..=604800.).contains(&pos) || (duration > 0. && pos > duration) {
                    return Err(INVALID.into());
                }
            }
            if !row["completed"].is_boolean() || !valid_time(&row["updated"]) {
                return Err(INVALID.into());
            }
        }
        for row in rows(&p["followedSeries"], 2000)? {
            if !ids(&row["episodeIDs"])
                || !ids(&row["newEpisodeIDs"])
                || !row["name"].as_str().is_some_and(safe)
            {
                return Err(INVALID.into());
            }
        }
        validate_extensions(p)?;
    }
    Ok(data)
}
/// Reference used by the desktop and browser releases for an indexed M3U row.
/// The two checksums operate on UTF-16 as in the original browser client.
pub fn item_reference(scope: &str, item: &Item) -> Option<String> {
    if !key(scope) {
        return None;
    }
    let id: Vec<_> = item.id.split(':').collect();
    let tail = match id.as_slice() {
        [_, k @ ("live" | "movie" | "series"), v] if digits(v) => format!("{k}-{v}"),
        [_, "series", v, "episode", ep] if digits(v) && digits(ep) => format!("episode-{v}-{ep}"),
        [v] if v.starts_with("demo-") && key(v) => v.to_string(),
        _ if !item.url.is_empty() => {
            fn base36(mut n: u32) -> String {
                let mut s = String::new();
                loop {
                    s.push(char::from_digit(n % 36, 36).unwrap());
                    n /= 36;
                    if n == 0 {
                        break;
                    }
                }
                s.chars().rev().collect()
            }
            let mut a = 0x811c9dc5u32;
            let mut b = 5381u32;
            for c in item.url.encode_utf16() {
                a = (a ^ u32::from(c)).wrapping_mul(0x01000193);
                b = b.wrapping_mul(33) ^ u32::from(c)
            }
            format!("m3u-{}-{}", base36(a), base36(b))
        }
        _ => return None,
    };
    Some(format!("{scope}:{tail}"))
}
