//! Optional public metadata shared by the native and WebAssembly clients.
//! Keep provider playback addresses, bookmarks and credentials out of lookups.
use crate::{discovery::*, MovieInfo};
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
pub fn merge(info: &mut MovieInfo, extra: MovieInfo) {
    for (field, new) in [
        (&mut info.description, extra.description),
        (&mut info.original_title, extra.original_title),
        (&mut info.director, extra.director),
        (&mut info.cast, extra.cast),
        (&mut info.genre, extra.genre),
        (&mut info.release_date, extra.release_date),
        (&mut info.duration, extra.duration),
        (&mut info.country, extra.country),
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
        duration: integer(&v["runtime"])
            .filter(|n| (1..=1440).contains(n))
            .map(|n| format!("{}:{:02}:00", n / 60, n % 60))
            .unwrap_or_default(),
        country: list(&v["production_countries"])
            .iter()
            .filter_map(|row| row["name"].as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .take(12)
            .collect::<Vec<_>>()
            .join(", "),
        tmdb_id: movie_id(&v["id"]),
        rating: text(&v["vote_average"])
            .parse::<f32>()
            .ok()
            .filter(|n| *n > 0. && *n <= 10. && integer(&v["vote_count"]).unwrap_or(0) > 20),
        ..Default::default()
    }
}

pub fn title_duration(raw: &str) -> String {
    let s = raw.trim();
    if matches!(s, "" | "0" | "00:00:00") {
        return String::new();
    }
    let minutes = if s.contains(':') {
        let fields = s
            .split(':')
            .map(str::parse::<u32>)
            .collect::<Result<Vec<_>, _>>()
            .unwrap_or_default();
        match fields.as_slice() {
            [h, m, ss] if *h <= 24 && *m < 60 && *ss < 60 => h * 60 + m,
            [m, ss] if *m <= 1440 && *ss < 60 => *m,
            _ => 0,
        }
    } else {
        let digits = s.trim_end_matches(|c: char| !c.is_ascii_digit());
        let suffix = s[digits.len()..]
            .trim()
            .trim_end_matches('.')
            .to_ascii_lowercase();
        if matches!(suffix.as_str(), "" | "min" | "mn" | "mins" | "minutes") {
            digits
                .parse::<u32>()
                .ok()
                .filter(|n| *n < 1000)
                .unwrap_or_default()
        } else {
            0
        }
    };
    match minutes {
        0 | 1441.. => s.into(),
        1..=59 => format!("{minutes} min"),
        _ => format!("{} h {:02}", minutes / 60, minutes % 60),
    }
}
