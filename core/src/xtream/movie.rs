use super::*;

/// Optional details fetched only when the user opens a movie. Playback URLs can
/// contain account credentials, so keep them out of history and diagnostics.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct MovieInfo {
    pub description: String,
    pub original_title: String,
    pub director: String,
    pub cast: String,
    pub genre: String,
    pub release_date: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backdrop: Option<Box<str>>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub duration: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub country: String,
    pub tmdb_id: Option<u64>,
    pub rating: Option<f32>,
    pub trailer: Option<String>,
    pub playback_urls: Vec<String>,
}

/// Keep the provider's original wording unless only a duration in seconds exists.
fn movie_facts(rows: [&Value; 2]) -> (String, String) {
    let duration = rows
        .iter()
        .map(|r| field(r, &["duration", "runtime", "run_time"]))
        .find(|s| !s.is_empty() && s != "0" && s != "00:00:00")
        .or_else(|| {
            rows.iter().find_map(|r| {
                let seconds = field(r, &["duration_secs", "duration_seconds"])
                    .parse::<u32>()
                    .ok()?;
                (seconds >= 60).then(|| {
                    format!(
                        "{}:{:02}:{:02}",
                        seconds / 3600,
                        seconds / 60 % 60,
                        seconds % 60
                    )
                })
            })
        })
        .unwrap_or_default();
    let country = rows
        .iter()
        .find_map(|r| {
            let text = field(r, &["country", "production_countries", "countries"]);
            if !text.is_empty() && text != "0" {
                return Some(text);
            }
            ["country", "production_countries", "countries"]
                .iter()
                .find_map(|&k| {
                    let list = r[k].as_array()?;
                    let names = list
                        .iter()
                        .filter_map(|v| v.as_str().or_else(|| v["name"].as_str()))
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>();
                    (!names.is_empty()).then(|| names.join(", "))
                })
        })
        .unwrap_or_default();
    (duration, country)
}

fn video_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}

fn youtube(url: &Url) -> Option<String> {
    let id = match url.host_str()? {
        "youtu.be" => url.path().strip_prefix('/')?.to_owned(),
        "youtube.com" | "www.youtube.com" | "m.youtube.com" | "www.youtube-nocookie.com" => {
            let mut path = url.path_segments()?;
            match path.next()? {
                "watch" => {
                    let mut ids = url.query_pairs().filter(|(k, _)| k == "v");
                    let id = ids.next()?.1.into_owned();
                    if ids.next().is_some() {
                        return None;
                    }
                    id
                }
                "embed" | "shorts" | "live" => path.next()?.to_owned(),
                _ => return None,
            }
        }
        _ => return None,
    };
    video_id(&id).then_some(id)
}

pub(super) fn trailer(rows: [&Value; 2]) -> Option<String> {
    let mut fallback = None;
    for row in rows {
        for key in ["trailer_url", "youtube_trailer", "trailer"] {
            let value = field(row, &[key]);
            if video_id(&value) {
                fallback.get_or_insert(value);
                continue;
            }
            let Ok(url) = remote(&value) else { continue };
            if let Some(id) = youtube(&url) {
                fallback.get_or_insert(id);
            } else if url.path().rsplit_once('.').is_some_and(|(_, ext)| {
                matches!(
                    ext.to_ascii_lowercase().as_str(),
                    "m3u8" | "mp4" | "m4v" | "mov" | "mkv" | "webm"
                )
            }) {
                return Some(url.into());
            }
        }
    }
    fallback.map(|id| format!("https://www.youtube.com/watch?v={id}"))
}

pub fn movie_info_with(
    source: &Source,
    movie: &Item,
    mut get: impl FnMut(&str) -> Bytes,
) -> Result<MovieInfo, String> {
    let login = Login::new(source)?;
    let id = movie
        .id
        .strip_prefix(&format!("{}:movie:", login.scope))
        .filter(|s| !s.is_empty() && movie.kind == Kind::Movie)
        .ok_or("Film invalide pour cette source.")?;
    let data = json(&login.request(&mut get, "get_vod_info", &[("vod_id", id)])?)?;
    let rows = [&data["info"], &data["movie_data"]];
    if !rows
        .iter()
        .any(|r| r.as_object().is_some_and(|o| !o.is_empty()))
        || !data["error"].is_null()
        || !data["message"].is_null()
        || data["status"] == "error"
        || data["code"].as_u64().is_some_and(|n| n >= 400)
    {
        return Err(INVALID.into());
    }
    let text = |keys: &[&str]| {
        rows.into_iter()
            .map(|r| field(r, keys))
            .find(|s| !s.is_empty())
            .unwrap_or_default()
    };
    let score = |key, upper| {
        text(&[key])
            .replace(',', ".")
            .parse::<f32>()
            .ok()
            .filter(|v| (0.0..=upper).contains(v))
    };
    let rating = score("rating", 10.0);
    let half = score("rating_5based", 5.0).map(|r| 2.0 * r);
    let mut playback_urls = Vec::new();
    if let Some(ext) = rows.into_iter().rev().find_map(extension) {
        playback_urls.push(login.stream("movie", id, &ext.to_ascii_lowercase()));
    }
    for url in rows
        .into_iter()
        .rev()
        .filter_map(|row| direct(&row["direct_source"]))
        .chain(remote(&movie.url).ok().map(String::from))
    {
        if !playback_urls.contains(&url) {
            playback_urls.push(url);
        }
    }
    let (duration, country) = movie_facts(rows);
    let backdrop = rows
        .into_iter()
        .find_map(backdrop)
        .or_else(|| backdrop(&data))
        .or_else(|| movie.backdrop.clone());
    Ok(MovieInfo {
        description: text(&["plot", "description", "overview", "storyline"])
            .chars()
            .take(4000)
            .collect(),
        original_title: text(&["o_name", "original_title", "name"]),
        director: text(&["director"]),
        cast: text(&["cast", "actors"]),
        genre: text(&["genre"]),
        backdrop,
        release_date: text(&["release_date", "releaseDate", "releasedate", "year"]),
        duration,
        country,
        tmdb_id: text(&["tmdb_id", "tmdb"]).parse().ok().filter(|n| *n != 0),
        rating: rating.filter(|v| *v > 0.0).or(half).or(rating),
        trailer: trailer(rows),
        playback_urls,
    })
}

pub fn movie_info(source: &Source, movie: &Item) -> Result<MovieInfo, String> {
    #[cfg(feature = "network")]
    {
        let client = client()?;
        movie_info_with(source, movie, |url| fetch(&client, url, 4 * 1024 * 1024))
    }
    #[cfg(not(feature = "network"))]
    {
        let _ = (source, movie);
        Err("Le transport réseau doit être fourni par l’application.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenes_use_valid_remote_images_and_allow_legacy_catalogues() {
        let row = serde_json::json!({
            "backdrop_path": [null, 1, "ftp://invalid/b.jpg", "https://user@example.org/b.jpg",
                "https://img.example/first.jpg", "https://img.example/second.jpg"],
            "backdrop": "https://img.example/other.jpg",
            "duration": "0", "episode_run_time": 44
        });
        assert_eq!(
            backdrop(&row).as_deref(),
            Some("https://img.example/first.jpg")
        );
        assert_eq!(runtime(&row).as_deref(), Some("44"));
        assert_eq!(backdrop(&serde_json::json!({"backdrop_path": "file:///x", "backdrop":"https://img.example/b.jpg"})).as_deref(), Some("https://img.example/b.jpg"));
        assert_eq!(
            backdrop(&serde_json::json!({"backdrop_path": [null, 1]})),
            None
        );
        let v = serde_json::to_value(Item::default()).unwrap();
        assert!(v.get("backdrop").is_none() && v.get("runtime").is_none());
        let item = serde_json::from_value::<Item>(v).unwrap();
        assert!(item.backdrop.is_none() && item.runtime.is_none());
        let v = serde_json::to_value(MovieInfo::default()).unwrap();
        assert!(v.get("backdrop").is_none());
        assert!(serde_json::from_value::<MovieInfo>(v)
            .unwrap()
            .backdrop
            .is_none());
    }

    #[test]
    fn movie_facts_support_alternate_units_and_legacy_cached_movies() {
        let row = serde_json::json!({"duration":"00:00:00","duration_secs":"6480","production_countries":[{"name":"France"},"Italie"]});
        assert_eq!(
            movie_facts([&row, &Value::Null]),
            ("1:48:00".into(), "France, Italie".into())
        );
        let other = serde_json::json!({"runtime": 108,"country":"France"});
        assert_eq!(movie_facts([&other, &row]), ("108".into(), "France".into()));
        let old = serde_json::to_value(MovieInfo::default()).unwrap();
        assert!(old.get("country").is_none() && old.get("duration").is_none());
        let info: MovieInfo = serde_json::from_value(old).unwrap();
        assert!(info.duration.is_empty() && info.country.is_empty());
    }
}
