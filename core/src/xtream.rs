use super::*;
use serde::de::{Error, SeqAccess, Visitor};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fmt;

const INVALID: &str = "Réponse Xtream invalide.";
const FALLBACK: &str = "Sans catégorie";
type Bytes = Result<(String, Vec<u8>), String>;

pub(super) fn base_url(server: &str) -> Result<Url, String> {
    let mut base = server_url(server)?;
    base.set_query(None);
    base.set_fragment(None);
    let last = base
        .path()
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if matches!(last.as_str(), "player_api.php" | "get.php" | "xmltv.php") {
        base.path_segments_mut().unwrap().pop_if_empty().pop();
    }
    Ok(base)
}

struct Login<'a> {
    base: Url,
    username: &'a str,
    password: &'a str,
    scope: String,
}

impl<'a> Login<'a> {
    fn new(source: &'a Source) -> Result<Self, String> {
        let Source::Xtream {
            server,
            username,
            password,
        } = source
        else {
            return Err("Compte Xtream requis.".into());
        };
        let username = username.trim();
        if [username, password].into_iter().any(|s| {
            s.is_empty()
                || s.len() > 4096
                || matches!(s, "." | "..")
                || s.chars().any(char::is_control)
        }) {
            return Err("Identifiants Xtream invalides.".into());
        }
        let base = base_url(server)?;
        Ok(Self {
            base,
            username,
            password,
            scope: source.id(),
        })
    }

    fn endpoint(&self, name: &str, action: &str, params: &[(&str, &str)]) -> String {
        let mut url = self.base.clone();
        url.path_segments_mut().unwrap().pop_if_empty().push(name);
        url.query_pairs_mut()
            .append_pair("username", self.username)
            .append_pair("password", self.password);
        if !action.is_empty() {
            url.query_pairs_mut().append_pair("action", action);
        }
        url.query_pairs_mut().extend_pairs(params);
        url.into()
    }

    fn request(
        &self,
        get: &mut impl FnMut(&str) -> Bytes,
        action: &str,
        params: &[(&str, &str)],
    ) -> Result<Vec<u8>, String> {
        let (_, data) = get(&self.endpoint("player_api.php", action, params))?;
        if data.len() > MAX_LIST {
            return Err("Réponse trop volumineuse.".into());
        }
        Ok(data)
    }

    fn stream(&self, route: &str, id: &str, ext: &str) -> String {
        let mut url = self.base.clone();
        url.path_segments_mut().unwrap().pop_if_empty().extend(&[
            route,
            self.username,
            self.password,
            &format!("{id}.{ext}"),
        ]);
        url.into()
    }

    fn media(&self, row: &Value, route: &str, id: &str) -> String {
        for data in [row, &row["info"]] {
            if let Some(url) = direct(&data["direct_source"]) {
                return url;
            }
        }
        let ext = if route == "live" {
            "m3u8".into()
        } else {
            [row, &row["info"]]
                .into_iter()
                .find_map(extension)
                .unwrap_or("mp4")
                .to_ascii_lowercase()
        };
        self.stream(route, id, &ext)
    }
}

fn extension(data: &Value) -> Option<&str> {
    data["container_extension"]
        .as_str()
        .map(str::trim)
        .filter(|e| {
            (2..=6).contains(&e.len())
                && e.bytes().all(|c| c.is_ascii_alphanumeric())
                && !e.eq_ignore_ascii_case("null")
        })
}

fn direct(value: &Value) -> Option<String> {
    remote(value.as_str()?).ok().map(Into::into)
}

fn field(data: &Value, keys: &[&str]) -> String {
    keys.iter()
        .find_map(|key| match &data[key] {
            Value::String(s) if !s.trim().is_empty() && !s.eq_ignore_ascii_case("null") => {
                Some(s.trim().to_owned())
            }
            Value::Number(n) => Some(n.to_string()),
            _ => None,
        })
        .unwrap_or_default()
}

fn identifier(row: &Value, keys: &[&str]) -> Option<String> {
    let id = field(row, keys);
    (!id.is_empty()
        && id.len() <= 256
        && !matches!(id.as_str(), "." | "..")
        && !id.chars().any(char::is_control))
    .then_some(id)
}

fn details(value: &Value) -> String {
    field(value, &["plot", "description", "overview", "storyline"])
        .chars()
        .take(4000)
        .collect()
}

// The common array case holds only one untyped row in addition to the output.
// A malformed array must not leak its partial results into the catalogue.
struct Rows<F>(F);
impl<'de, F: FnMut(Value)> Visitor<'de> for Rows<F> {
    type Value = ();
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("une liste")
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        let mut push = self.0;
        let mut some = false;
        let mut valid = false;
        while let Some(row) = seq.next_element::<Value>()? {
            some = true;
            if row.is_object() {
                push(row);
                valid = true;
            }
        }
        if some && !valid {
            return Err(A::Error::custom(INVALID));
        }
        Ok(())
    }
}

fn json(data: &[u8]) -> Result<Value, String> {
    serde_json::from_slice(data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data))
        .map_err(|_| INVALID.into())
}

fn rows(data: &[u8], mut push: impl FnMut(Value)) -> Result<(), String> {
    let data = data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data);
    if data.iter().find(|c| !c.is_ascii_whitespace()) == Some(&b'[') {
        use serde::de::Deserializer;
        let mut parser = serde_json::Deserializer::from_slice(data);
        (&mut parser)
            .deserialize_seq(Rows(push))
            .and_then(|_| parser.end())
            .map_err(|_| INVALID.to_owned())?;
        return Ok(());
    }
    let Value::Object(mut object) = json(data)? else {
        return Err(INVALID.into());
    };
    if object.contains_key("error")
        || object.contains_key("message")
        || object.get("code").is_some_and(|c| c != 0 && c != "0")
    {
        return Err(INVALID.into());
    }
    for key in ["data", "streams", "series", "categories"] {
        if let Some(Value::Array(entries)) = object.remove(key) {
            if !entries.is_empty() && !entries.iter().any(Value::is_object) {
                return Err(INVALID.into());
            }
            for row in entries.into_iter().filter(Value::is_object) {
                push(row);
            }
            return Ok(());
        }
    }
    let mut sorted = Vec::new();
    for (key, row) in object {
        let pos = key.parse::<usize>().map_err(|_| INVALID)?;
        if row.is_object() {
            sorted.push((pos, key, row));
        }
    }
    if sorted.is_empty() {
        return Err(INVALID.into());
    }
    sorted.sort_unstable_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    for (_, _, row) in sorted {
        push(row);
    }
    Ok(())
}

fn http_status(message: &str) -> Option<u16> {
    let code = message
        .split_once("HTTP ")?
        .1
        .split(|c: char| !c.is_ascii_digit())
        .next()?
        .parse()
        .ok()?;
    (100..=599).contains(&code).then_some(code)
}

pub(super) fn catalog(
    source: &Source,
    mut get: impl FnMut(&str) -> Bytes,
) -> Result<Catalog, String> {
    let login = Login::new(source)?;
    let account = json(
        &login
            .request(&mut get, "", &[])
            .map_err(|e| format!("Vérification du compte impossible. {e}"))?,
    )?;
    let user = &account["user_info"];
    match field(user, &["status"]).to_ascii_lowercase().as_str() {
        "expired" => return Err("Abonnement expiré.".into()),
        "disabled" | "banned" => return Err("Compte désactivé.".into()),
        _ => {}
    }
    if field(user, &["auth"]) != "1" && user["auth"] != true {
        return Err("Connexion Xtream refusée.".into());
    }
    let zone = field(&account["server_info"], &["timezone"]);
    let mut items = Vec::new();
    let mut statuses = Vec::new();
    let mut last_error = None;
    for (kind, route, streams, categories) in [
        (
            Kind::Live,
            "live",
            "get_live_streams",
            "get_live_categories",
        ),
        (
            Kind::Movie,
            "movie",
            "get_vod_streams",
            "get_vod_categories",
        ),
        (
            Kind::Series,
            "series",
            "get_series",
            "get_series_categories",
        ),
    ] {
        let mut groups = HashMap::new();
        if let Err(e) = login.request(&mut get, categories, &[]).and_then(|data| {
            rows(&data, |row| {
                let name = field(&row, &["category_name"]);
                if let Some(id) = identifier(&row, &["category_id"]) {
                    if !name.is_empty() {
                        groups.insert(id, name);
                    }
                }
            })
        }) {
            // Categories are optional. A failed category cannot turn a
            // successful but empty stream response into a loading error.
            if let Some(code) = http_status(&e) {
                statuses.push(code);
            }
        }
        let before = items.len();
        let mut seen = HashSet::new();
        let result = login.request(&mut get, streams, &[]).and_then(|data| {
            rows(&data, |row| {
                let key = if kind == Kind::Series {
                    "series_id"
                } else {
                    "stream_id"
                };
                let Some(id) = identifier(&row, &[key]) else {
                    return;
                };
                let title = field(&row, &["name", "title"]);
                if title.is_empty() || !seen.insert(id.clone()) {
                    return;
                }
                let group = groups
                    .get(&field(&row, &["category_id"]))
                    .cloned()
                    .unwrap_or_else(|| FALLBACK.into());
                let catchup = if kind == Kind::Live
                    && (field(&row, &["tv_archive"]) == "1" || row["tv_archive"] == true)
                {
                    field(&row, &["tv_archive_duration"])
                        .parse::<u32>()
                        .ok()
                        .filter(|days| *days > 0)
                        .map(|days| Catchup {
                            days,
                            mode: "xc".into(),
                            timezone: zone.clone(),
                            ..Default::default()
                        })
                } else {
                    None
                };
                items.push(Item {
                    id: format!("{}:{route}:{id}", login.scope),
                    title,
                    group,
                    kind,
                    catchup,
                    logo: direct(&row["stream_icon"])
                        .or_else(|| direct(&row["cover"]))
                        .unwrap_or_default(),
                    url: if kind == Kind::Series {
                        String::new()
                    } else {
                        login.media(&row, route, &id)
                    },
                    guide_id: field(&row, &["epg_channel_id", "tvg_id"]),
                    description: details(&row),
                });
            })
        });
        if let Err(e) = result {
            items.truncate(before);
            if let Some(code) = http_status(&e) {
                statuses.push(code);
            }
            last_error = Some(e);
        }
    }
    if items.is_empty() {
        let Some(error) = last_error else {
            return Err("Catalogue vide.".into());
        };
        let mut message = format!("Compte vérifié. Catalogue indisponible. {error}");
        let mut included = HashSet::new();
        if let Some(code) = http_status(&error) {
            included.insert(code);
        }
        for code in statuses {
            if included.insert(code) {
                message.push_str(&format!(" · HTTP {code}"));
            }
        }
        return Err(message);
    }
    Ok(Catalog {
        items,
        guide_url: Some(login.endpoint("xmltv.php", "", &[])),
    })
}

pub(super) fn episodes(
    source: &Source,
    series: &Item,
    mut get: impl FnMut(&str) -> Bytes,
) -> Result<Vec<Item>, String> {
    let login = Login::new(source)?;
    let id = series
        .id
        .strip_prefix(&format!("{}:series:", login.scope))
        .ok_or("Cette série appartient à une autre source.")?;
    if series.kind != Kind::Series || id.is_empty() {
        return Err("Série invalide.".into());
    }
    let data = json(&login.request(&mut get, "get_series_info", &[("series_id", id)])?)?;
    let mut seen = HashSet::new();
    let mut episodes = Vec::new();
    let mut add = |season: Option<u32>, row: &Value| {
        let Some(id) = identifier(row, &["id", "episode_id", "stream_id"]) else {
            return;
        };
        if !seen.insert(id.clone()) {
            return;
        }
        let season = season
            .or_else(|| field(row, &["season"]).parse().ok())
            .unwrap_or_default();
        let number = field(row, &["episode_num"])
            .parse::<u32>()
            .unwrap_or_default();
        let title = field(row, &["title", "name"]);
        let title = match (number, title.is_empty()) {
            (0, true) => "Épisode".into(),
            (_, true) => format!("Épisode {number}"),
            (0, false) => title,
            _ => format!("E{number} · {title}"),
        };
        let info = &row["info"];
        let detail = details(info);
        episodes.push((
            season,
            number,
            Item {
                id: format!("{}:episode:{id}", series.id),
                title,
                group: format!("{} · Saison {season}", series.title),
                kind: Kind::Episode,
                url: login.media(row, "series", &id),
                logo: direct(&info["movie_image"])
                    .or_else(|| direct(&row["movie_image"]))
                    .or_else(|| direct(&info["cover"]))
                    .unwrap_or_else(|| series.logo.clone()),
                description: if detail.is_empty() {
                    details(row)
                } else {
                    detail
                },
                ..Default::default()
            },
        ));
    };
    match &data["episodes"] {
        Value::Object(seasons) => {
            for (key, entries) in seasons {
                if let Some(entries) = entries.as_array() {
                    for row in entries {
                        add(key.parse().ok(), row);
                    }
                }
            }
        }
        Value::Array(entries) => {
            for (i, entry) in entries.iter().enumerate() {
                if let Some(entries) = entry.as_array() {
                    for row in entries {
                        add(
                            field(row, &["season"])
                                .parse()
                                .ok()
                                .or(Some((i + 1) as u32)),
                            row,
                        );
                    }
                } else {
                    add(None, entry);
                }
            }
        }
        _ => return Err(INVALID.into()),
    }
    episodes.sort_by_key(|(season, number, _)| (*season, *number));
    if episodes.is_empty() {
        return Err("Aucun épisode disponible.".into());
    }
    Ok(episodes.into_iter().map(|(_, _, item)| item).collect())
}

pub(super) fn matches_channel(source: &Source, item: &Item, id: &str, url: &Url) -> bool {
    let Ok(login) = Login::new(source) else {
        return false;
    };
    item.id == format!("{}:live:{id}", login.scope)
        && ["ts", "m3u8"]
            .iter()
            .any(|extension| login.stream("live", id, extension) == url.as_str())
}

fn epg_text(row: &Value, key: &str, max: usize) -> String {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let raw = row[key].as_str().unwrap_or("").trim();
    // Some portals mix unencoded words, encoded UTF-8 and numeric timestamps.
    let decoded = (raw.len() <= max * 2)
        .then(|| STANDARD.decode(raw).ok())
        .flatten()
        .and_then(|b| String::from_utf8(b).ok())
        .filter(|s| !s.chars().any(|c| c.is_control() && !c.is_whitespace()));
    decoded
        .as_deref()
        .unwrap_or(raw)
        .trim()
        .chars()
        .take(max)
        .collect()
}

fn epg_time(row: &Value, timestamp: &str, dates: &[&str]) -> Option<i64> {
    use chrono::{DateTime, NaiveDateTime};
    if let Some(seconds) = field(row, &[timestamp])
        .parse::<i64>()
        .ok()
        .filter(|s| (1..=253402300799).contains(s))
    {
        return Some(seconds);
    }
    dates.iter().find_map(|key| {
        let text = row[key].as_str()?.trim();
        if let Ok(date) = DateTime::parse_from_rfc3339(text) {
            return Some(date.timestamp());
        }
        NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S")
            .ok()
            .map(|d| d.and_utc().timestamp())
    })
}

pub fn parse_xtream_guide(data: &[u8]) -> Result<Vec<Programme>, String> {
    if data.len() > 4 * 1024 * 1024 {
        return Err("Guide de chaîne trop volumineux.".into());
    }
    let body = json(data)?;
    let entries = body["epg_listings"].as_array().ok_or(INVALID)?;
    let mut list = Vec::new();
    for row in entries {
        let Some(start) = epg_time(row, "start_timestamp", &["start"]) else {
            continue;
        };
        let Some(end) = epg_time(row, "stop_timestamp", &["end", "stop"]) else {
            continue;
        };
        if end <= start {
            continue;
        }
        let title = epg_text(row, "title", 1024);
        if title.is_empty() {
            continue;
        }
        list.push(Programme {
            start,
            end,
            title,
            description: epg_text(row, "description", 8192),
            category: epg_text(row, "category", 1024),
        });
    }
    if !entries.is_empty() && list.is_empty() {
        return Err(INVALID.into());
    }
    list.sort_by_key(|row| (row.start, row.description.is_empty()));
    list.dedup_by_key(|row| row.start);
    Ok(list)
}

pub fn channel_programmes_with(
    source: &Source,
    channel: &Item,
    mut get: impl FnMut(&str) -> Bytes,
) -> Result<Vec<Programme>, String> {
    let login = Login::new(source)?;
    let stream = channel
        .id
        .strip_prefix(&format!("{}:live:", login.scope))
        .filter(|s| !s.is_empty() && channel.kind == Kind::Live)
        .ok_or("Chaîne invalide pour cette source.")?;
    let full = login
        .request(&mut get, "get_simple_data_table", &[("stream_id", stream)])
        .and_then(|data| parse_xtream_guide(&data));
    if full.as_ref().is_ok_and(|list| !list.is_empty()) {
        return full;
    }
    let short = login
        .request(
            &mut get,
            "get_short_epg",
            &[("stream_id", stream), ("limit", "12")],
        )
        .and_then(|data| parse_xtream_guide(&data));
    match (full, short) {
        (Ok(empty), Err(error)) if http_status(&error) == Some(404) => Ok(empty),
        (Err(first), Err(second)) => match http_status(&first) {
            Some(code) if Some(code) != http_status(&second) => {
                Err(format!("{second} · Guide complet HTTP {code}"))
            }
            _ => Err(second),
        },
        (_, other) => other,
    }
}

mod movie;
pub use movie::{movie_info, movie_info_with, MovieInfo};
