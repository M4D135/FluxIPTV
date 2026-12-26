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
    pub tmdb_id: Option<u64>,
    pub rating: Option<f32>,
    pub trailer: Option<String>,
    pub playback_urls: Vec<String>,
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

fn trailer(rows: [&Value; 2]) -> Option<String> {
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
    Ok(MovieInfo {
        description: text(&["plot", "description", "overview", "storyline"])
            .chars()
            .take(4000)
            .collect(),
        original_title: text(&["o_name", "original_title", "name"]),
        director: text(&["director"]),
        cast: text(&["cast", "actors"]),
        genre: text(&["genre"]),
        release_date: text(&["release_date", "releasedate", "year"]),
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
