//! Parse optional sheet fields without allowing external lookups to overwrite provider facts.
use super::discovery::*;
use crate::{
    model::{episode_numbers, fold, year},
    provider,
};
use dock_core::{Item, MovieInfo};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Default, Clone)]
pub struct Season {
    pub name: String,
    pub image: String,
    pub summary: String,
    pub released: String,
}
#[derive(Default, Clone)]
pub struct Episode {
    pub image: String,
    pub summary: String,
    pub name: String,
}
#[derive(Default, Clone)]
pub struct Extra {
    pub art: String,
    pub backdrop: String,
    pub credits: BTreeMap<String, String>,
    pub roles: BTreeMap<String, String>,
    pub tags: Vec<String>,
    pub seasons: BTreeMap<u32, Season>,
    pub episodes: BTreeMap<(u32, u32), Episode>,
    pub clips: Vec<Clip>,
    pub searched: bool,
    pub source: String,
    pub original_language: String,
}
pub fn strip_tags(s: &str) -> String {
    let mut hidden = false;
    let mut text = String::new();
    for c in s.chars() {
        if c == '<' {
            hidden = true;
            text.push(' ')
        } else if c == '>' {
            hidden = false
        } else if !hidden {
            text.push(c)
        }
    }
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace("&amp;", "&")
        .replace("&#39;", "'")
        .replace("&quot;", "\"")
}
fn field(v: &Value, names: &[&str]) -> String {
    names
        .iter()
        .map(|k| text(&v[k]))
        .find(|s| !s.is_empty() && !s.eq_ignore_ascii_case("null"))
        .unwrap_or_default()
}
fn art(v: &Value, keys: &[&str]) -> String {
    let s = field(v, keys);
    if provider::remote(&s) {
        s
    } else {
        String::new()
    }
}
pub fn technical(v: &Value) -> Vec<String> {
    let video = &v["video"];
    let audio = &v["audio"];
    let height = integer(&video["height"]).unwrap_or(0);
    let width = integer(&video["width"]).unwrap_or(0);
    let size = if height >= 1600 || width >= 3200 {
        "4K"
    } else if height >= 1000 || width >= 1800 {
        "1080p"
    } else if height >= 700 || width >= 1200 {
        "720p"
    } else if height > 0 {
        "SD"
    } else {
        ""
    };
    let transfer = match text(&video["color_transfer"]).to_ascii_lowercase().as_str() {
        "smpte2084" => {
            let data = video["side_data_list"].to_string().to_ascii_lowercase();
            if data.contains("dovi") || data.contains("dolby vision") {
                "Dolby Vision"
            } else {
                "HDR10"
            }
        }
        "arib-std-b67" => "HLG",
        _ => "",
    };
    let codec = match text(&video["codec_name"]).to_ascii_lowercase().as_str() {
        "hevc" | "h265" => "HEVC",
        "h264" | "avc" => "H.264",
        "av1" => "AV1",
        "vp9" => "VP9",
        "mpeg2video" => "MPEG-2",
        _ => "",
    };
    let sound = match text(&audio["codec_name"]).to_ascii_lowercase().as_str() {
        "eac3" => "Dolby Digital Plus",
        "ac3" => "Dolby Digital",
        "truehd" => "Dolby TrueHD",
        "dts" => "DTS",
        "aac" => "AAC",
        "flac" => "FLAC",
        "opus" => "Opus",
        "mp3" => "MP3",
        _ => "",
    };
    let descr = format!(
        "{} {}",
        text(&audio["profile"]),
        text(&audio["tags"]["title"])
    )
    .to_ascii_lowercase();
    let sound = if matches!(sound, "Dolby Digital Plus" | "Dolby TrueHD")
        && (descr.contains("atmos") || descr.contains("joc"))
    {
        format!("{sound} Atmos")
    } else {
        sound.to_string()
    };
    let layout = match integer(&audio["channels"]).unwrap_or(0) {
        8.. => "7.1",
        6..=7 => "5.1",
        2 => "2.0",
        1 => "1.0",
        _ => "",
    };
    [size, transfer, codec, &sound, layout]
        .into_iter()
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect()
}
pub fn season_name(s: &str) -> String {
    let s = s.trim();
    if s.is_empty() {
        return String::new();
    }
    let lower = s.to_ascii_lowercase();
    for tag in [
        "saison",
        "season",
        "seizoen",
        "staffel",
        "stagione",
        "temporada",
        "sezon",
        "series",
        "serie",
        "s",
    ] {
        let Some(rest) = lower
            .strip_prefix(tag)
            .map(|s| s.trim_start_matches(['.', ' ']))
        else {
            continue;
        };
        if rest.is_empty() {
            return String::new();
        }
        if rest.chars().all(|c| "ivxlcdm".contains(c)) {
            return String::new();
        }
        let n = rest.chars().take_while(char::is_ascii_digit).count();
        if n == 0 {
            continue;
        }
        let mut tail = &rest[n..];
        for suffix in [
            "ième", "ieme", "ème", "eme", "ere", "ère", "er", "th", "st", "nd", "rd", "e",
        ] {
            if let Some(t) = tail.strip_prefix(suffix) {
                tail = t;
                break;
            }
        }
        return s[s.len() - tail.len()..]
            .trim_start_matches([' ', '.', ':', ';', '|', '–', '—', '-'])
            .into();
    }
    s.to_owned()
}
pub fn score(v: &Value) -> Option<f32> {
    let raw = text(&v["rating"]).replace(',', ".");
    let clean = raw
        .split(|c: char| !c.is_ascii_digit() && c != '.')
        .next()?;
    let score = clean.parse::<f32>().ok().map(|n| {
        if n > 10. && !clean.contains('.') {
            n / 10.
        } else {
            n
        }
    });
    score.filter(|n| *n > 0. && *n <= 10.).or_else(|| {
        text(&v["rating_5based"])
            .replace(',', ".")
            .parse::<f32>()
            .ok()
            .filter(|n| *n > 0. && *n <= 5.)
            .map(|n| n * 2.)
    })
}
pub fn provider_sheet(raw: &[u8]) -> (MovieInfo, Extra) {
    let Ok(v) = serde_json::from_slice::<Value>(raw) else {
        return Default::default();
    };
    let row = &v["info"];
    let mut data = MovieInfo {
        description: strip_tags(&field(
            row,
            &["plot", "description", "overview", "storyline"],
        )),
        original_title: field(row, &["original_name", "original_title", "o_name"]),
        director: field(row, &["director", "directors"]),
        cast: field(row, &["cast", "actors"]),
        genre: field(row, &["genre"]),
        release_date: field(row, &["releaseDate", "release_date", "releasedate", "year"]),
        tmdb_id: movie_id(&row["tmdb_id"]).or_else(|| movie_id(&row["tmdb"])),
        rating: score(row),
        ..Default::default()
    };
    for k in [
        "trailer_url",
        "trailer",
        "movie_trailer",
        "youtube_trailer",
        "preview_url",
    ] {
        let url = text(&row[k]);
        match route(&url) {
            Some(Route::Stream(_)) => {
                data.trailer = Some(url);
                break;
            }
            Some(_) => {
                data.trailer.get_or_insert(url);
            }
            None => (),
        }
    }
    let mut extra = Extra {
        art: art(row, &["cover_big", "cover", "movie_image"]),
        backdrop: art(row, &["backdrop_path", "backdrop"]),
        tags: technical(row),
        ..Default::default()
    };
    let country = field(row, &["country", "country_name"]);
    if !country.is_empty() && country.len() < 100 {
        extra.tags.insert(0, country)
    }
    if let Some(seconds) = integer(&row["duration_secs"]).filter(|n| (1..=86400).contains(n)) {
        extra
            .tags
            .insert(0, format!("{} min", seconds.div_ceil(60)))
    }
    for item in list(&v["seasons"]) {
        let Some(n) = integer(&item["season_number"])
            .or_else(|| integer(&item["season"]))
            .filter(|n| *n <= 10000)
        else {
            continue;
        };
        extra.seasons.entry(n as u32).or_insert_with(|| Season {
            name: season_name(&field(item, &["name"])),
            summary: strip_tags(&field(item, &["overview", "plot"])),
            image: art(item, &["cover_big", "cover"]),
            released: field(item, &["air_date"]).chars().take(10).collect(),
        });
    }
    (data, extra)
}
pub fn merge(info: &mut MovieInfo, extra: MovieInfo) {
    for (field, new) in [
        (&mut info.description, extra.description),
        (&mut info.original_title, extra.original_title),
        (&mut info.director, extra.director),
        (&mut info.cast, extra.cast),
        (&mut info.genre, extra.genre),
        (&mut info.release_date, extra.release_date),
    ] {
        if field.is_empty() {
            *field = new
        }
    }
    if info.tmdb_id.is_none() {
        info.tmdb_id = extra.tmdb_id
    }
    if info.rating.is_none() {
        info.rating = extra.rating
    }
    if info.trailer.is_none() {
        info.trailer = extra.trailer
    }
}
pub fn public_summary(v: &Value) -> Option<String> {
    let summary = text(&v["extract"]);
    (v["type"] == "standard" && summary.chars().count() >= 80)
        .then(|| summary.chars().take(4000).collect())
}
pub fn portrait(v: &Value, name: &str) -> Option<String> {
    let key = |s: &str| {
        fold(s)
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect::<String>()
    };
    let who = key(name);
    if who.is_empty() {
        return None;
    }
    let mut hits = list(v)
        .iter()
        .map(|r| &r["person"])
        .filter(|r| key(&text(&r["name"])) == who);
    let url = text(&hits.next()?["image"]["medium"]);
    (hits.next().is_none() && image_host(&url, "static.tvmaze.com")).then_some(url)
}
pub fn people(v: &str) -> impl Iterator<Item = &str> {
    v.split(',').map(str::trim).filter(|s| {
        !s.is_empty()
            && s.len() <= 100
            && !s.contains(['/', '@', '?', '=', ':', '#'])
            && !s.chars().any(char::is_control)
    })
}
pub fn tvmaze(v: &Value, language: &str) -> BTreeMap<(u32, u32), Episode> {
    let mut out = BTreeMap::new();
    for item in list(v).iter().take(20000) {
        let Some(s) = integer(&item["season"]).filter(|n| *n <= 10000) else {
            continue;
        };
        let Some(n) = integer(&item["number"]).filter(|n| *n <= 100000) else {
            continue;
        };
        let image = field(&item["image"], &["medium", "original"]);
        if !image_host(&image, "static.tvmaze.com") {
            continue;
        }
        let summary = if language == "en" {
            strip_tags(&text(&item["summary"]))
        } else {
            String::new()
        };
        out.insert(
            (s as u32, n as u32),
            Episode {
                image,
                summary,
                name: text(&item["name"]),
            },
        );
    }
    out
}
pub fn enrich_episodes(items: &mut [Item], details: &Extra) {
    if details.episodes.is_empty() {
        return;
    }
    let named: BTreeMap<_, _> = details
        .episodes
        .values()
        .filter(|e| !e.name.is_empty())
        .map(|e| (comparable(&e.name), e))
        .collect();
    for i in items {
        let (season, no) = episode_numbers(i);
        let row = no
            .and_then(|n| details.episodes.get(&(season.unwrap_or(1), n)))
            .or_else(|| named.get(&comparable(&i.title)).copied());
        if let Some(row) = row {
            if i.description.is_empty() {
                i.description.clone_from(&row.summary)
            }
            if i.logo.is_empty() {
                i.logo.clone_from(&row.image)
            }
        }
    }
}
fn tmdb_image(path: &Value, size: &str) -> String {
    let path = text(path);
    if !path.starts_with('/')
        || path.len() < 5
        || !path[1..]
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    {
        return String::new();
    }
    format!("https://image.tmdb.org/t/p/{size}{path}")
}
pub fn tmdb(v: &Value, details: &mut Extra) -> MovieInfo {
    let back = tmdb_image(&v["backdrop_path"], "w1280");
    if details.backdrop.is_empty() {
        details.backdrop = back
    }
    if details.art.is_empty() {
        details.art = tmdb_image(&v["poster_path"], "w500")
    }
    let names = list(&v["credits"]["cast"])
        .iter()
        .take(16)
        .filter_map(|row| {
            let name = text(&row["name"]);
            if name.is_empty() {
                return None;
            }
            let art = tmdb_image(&row["profile_path"], "w185");
            if !art.is_empty() {
                details.credits.insert(name.clone(), art);
            }
            let role = text(&row["character"]);
            if !role.is_empty() {
                details.roles.insert(name.clone(), role);
            }
            Some(name)
        })
        .collect::<Vec<_>>()
        .join(", ");
    let released = field(v, &["release_date", "first_air_date"]);
    MovieInfo {
        description: text(&v["overview"]),
        original_title: field(v, &["original_name", "original_title"]),
        director: list(&v["credits"]["crew"])
            .iter()
            .find(|r| r["job"] == "Director")
            .map(|r| text(&r["name"]))
            .unwrap_or_default(),
        cast: names,
        genre: list(&v["genres"])
            .iter()
            .map(|r| text(&r["name"]))
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · "),
        release_date: if year(&released).is_some() {
            released
        } else {
            String::new()
        },
        tmdb_id: movie_id(&v["id"]),
        rating: text(&v["vote_average"])
            .parse::<f32>()
            .ok()
            .filter(|n| *n > 0. && *n <= 10. && integer(&v["vote_count"]).unwrap_or(0) > 20),
        ..Default::default()
    }
}
