//! Only public title words and individual credit names enter a lookup.
//! Never forward the source, provider links or credentials to a public service.
use crate::digest;
use dock_core::{
    discovery::{self, Film, Route},
    Item, MovieInfo,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    io::Read,
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex, OnceLock,
    },
    time::Duration,
};
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

fn field(value: &str) -> &str {
    match value.trim() {
        "0" => "",
        text => text,
    }
}
pub fn genre_or_group(item: &Item) -> &str {
    item.genre
        .as_deref()
        .map(field)
        .filter(|v| !v.is_empty())
        .unwrap_or(&item.group)
}
/// Provider metadata wins. Do not copy the provider's category into a genre.
pub fn complete_from_catalogue(info: &mut MovieInfo, item: &Item) {
    if matches!(field(&info.duration), "" | "00:00:00") {
        info.duration = item.runtime.as_deref().unwrap_or_default().into();
    }
    if info.backdrop.is_none() {
        info.backdrop.clone_from(&item.backdrop);
    }
    if field(&info.genre).is_empty() {
        info.genre = item.genre.as_deref().map(field).unwrap_or_default().into();
    }
    if matches!(info.release_date.trim(), "" | "0") {
        if let Some(year) = item.year {
            info.release_date = year.to_string();
        }
    }
    if !info.rating.is_some_and(|v| v.is_finite() && v > 0.) {
        info.rating = item.rating_milli.map(|value| value as f32 / 1000.);
    }
}
pub fn names(cast: &str) -> impl Iterator<Item = &str> {
    let mut seen = std::collections::BTreeSet::new();
    field(cast)
        .split([',', ';', '|', '/', '·', '\n'])
        .map(str::trim)
        .filter(move |s| !s.is_empty() && seen.insert(*s))
}

/// The original 1,836-point strip reserves two 48-point controls and
/// 18-point gaps around 148-point portrait cards.
const CAST_CAPACITY: usize = (1836 - 96 - 2 * 18) / (148 + 18);

pub fn cast_page(cast: &str, requested: usize) -> (usize, usize, Vec<&str>) {
    let names = names(cast).collect::<Vec<_>>();
    let pages = names.len().div_ceil(CAST_CAPACITY).max(1);
    let current = requested.min(pages - 1);
    (
        current,
        pages,
        names
            .into_iter()
            .skip(current * CAST_CAPACITY)
            .take(CAST_CAPACITY)
            .collect(),
    )
}

/// The title sheet keeps the release date. The selection banner uses its year.
pub fn year(value: &str) -> &str {
    let date = field(value);
    date.as_bytes()
        .windows(4)
        .find_map(|s| {
            let n = std::str::from_utf8(s).ok()?;
            (1800..2200).contains(&n.parse::<u16>().ok()?).then_some(n)
        })
        .unwrap_or(date)
}
pub fn rating(info: &MovieInfo) -> Option<String> {
    info.rating
        .filter(|v| v.is_finite() && *v > 0.)
        .map(|v| format!("{v:.1}").replace('.', ","))
}
pub fn card_facts(item: &Item) -> String {
    let parts = [
        item.year.map(|year| year.to_string()).unwrap_or_default(),
        dock_core::enrichment::title_duration(item.runtime.as_deref().unwrap_or_default()),
        item.rating_milli
            .filter(|n| *n > 0)
            .map(|score| format!("Note {:.1}", f32::from(score) / 1000.).replace('.', ","))
            .unwrap_or_default(),
        names(item.genre.as_deref().unwrap_or_default())
            .take(2)
            .collect::<Vec<_>>()
            .join(", "),
    ];
    let facts = parts
        .iter()
        .filter(|s| !s.is_empty())
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(" · ");
    if facts.is_empty() {
        item.group.clone()
    } else {
        facts
    }
}

pub fn facts(info: &MovieInfo) -> String {
    [
        year(&info.release_date).into(),
        dock_core::enrichment::title_duration(&info.duration),
        names(&info.genre).take(3).collect::<Vec<_>>().join(", "),
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join("  ·  ")
}
pub fn credits(info: &MovieInfo) -> String {
    [
        ("Avec ", &info.cast, 3),
        ("Réalisation : ", &info.director, 2),
    ]
    .into_iter()
    .filter_map(|(prefix, list, n)| {
        let names = names(list).take(n).collect::<Vec<_>>().join(", ");
        (!names.is_empty()).then(|| format!("{prefix}{names}"))
    })
    .collect::<Vec<_>>()
    .join("   ·   ")
}
pub fn stream(address: &str) -> Option<String> {
    match discovery::route(address)? {
        Route::Stream(url) => Some(url),
        _ => None,
    }
}
pub fn film(name: &str, info: &MovieInfo) -> Film {
    let mut film = Film::default();
    film.add(name);
    film.add(&info.original_title);
    film.year = film.year.or_else(|| {
        info.release_date
            .split(|c: char| !c.is_ascii_digit())
            .find_map(|s| s.parse::<u16>().ok().filter(|y| (1800..=2199).contains(y)))
    });
    film
}
fn complete(f: &Film, info: &mut MovieInfo, answer: &Value) -> bool {
    let Some(Route::Stream(url)) = f.match_store(answer) else {
        return false;
    };
    let mut hits = discovery::list(&answer["results"]).iter().filter(|m| {
        m["kind"] == "feature-movie"
            && f.matches(&discovery::text(&m["trackName"]))
            && m["previewUrl"] == url
    });
    let Some(row) = hits.next() else { return false };
    if hits.next().is_some()
        || discovery::list(&answer["results"])
            .iter()
            .filter(|m| {
                m["kind"] == "feature-movie"
                    && f.matches(&discovery::text(&m["trackName"]))
                    && f.dated(
                        discovery::text(&m["releaseDate"])
                            .get(..4)
                            .and_then(|s| s.parse().ok()),
                    )
            })
            .count()
            != 1
    {
        return false;
    }
    for (field, key) in [
        (&mut info.description, "longDescription"),
        (&mut info.director, "artistName"),
        (&mut info.genre, "primaryGenreName"),
    ] {
        if field.is_empty() {
            *field = discovery::text(&row[key]).chars().take(4000).collect();
        }
    }
    if info.release_date.is_empty() {
        info.release_date = discovery::text(&row["releaseDate"])
            .chars()
            .take(10)
            .collect();
    }
    if info.duration.is_empty() {
        if let Some(minutes) = row["trackTimeMillis"]
            .as_u64()
            .map(|t| t / 60000)
            .filter(|m| (1..1000).contains(m))
        {
            info.duration = minutes.to_string();
        }
    }
    info.trailer = Some(url);
    true
}
fn public_name(name: &str) -> bool {
    !name.is_empty()
        && name.chars().count() <= 100
        && name.chars().any(|c| c.is_alphabetic())
        && name
            .chars()
            .all(|c| c.is_alphabetic() || is_combining_mark(c) || " .-'’".contains(c))
}
fn portrait(name: &str, answer: &Value) -> Option<String> {
    let normalized = |s: &str| {
        s.nfd()
            .filter(|ch| ch.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect::<String>()
    };
    let wanted = normalized(name);
    if wanted.is_empty() || !public_name(name) {
        return None;
    }
    let mut exact = answer
        .as_array()?
        .iter()
        .map(|row| &row["person"])
        .filter(|p| normalized(&discovery::text(&p["name"])) == wanted);
    let link = exact.next()?["image"]["medium"].as_str()?;
    (exact.next().is_none() && safe_portrait(link)).then(|| link.to_owned())
}
fn safe_portrait(link: &str) -> bool {
    link.len() <= 500
        && discovery::image_host(link, "static.tvmaze.com")
        && !link.contains(['?', '#'])
}
#[derive(Default, Serialize, Deserialize)]
struct PhotoCache(BTreeMap<String, (i64, Option<String>)>);
impl PhotoCache {
    fn entry(name: &str) -> String {
        digest(
            &name
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase(),
        )
    }
    fn get(&self, name: &str, now: i64) -> Option<Option<String>> {
        let (asked, url) = self.0.get(&Self::entry(name))?;
        let ttl = if url.is_some() { 60 } else { 14 };
        if !(0..ttl * 86400).contains(&now.saturating_sub(*asked))
            || url.as_deref().is_some_and(|s| !safe_portrait(s))
        {
            return None;
        }
        Some(url.clone())
    }
    fn keep(&mut self, name: &str, url: Option<String>, now: i64) {
        if self.0.len() >= 2000 {
            let mut rows = std::mem::take(&mut self.0).into_iter().collect::<Vec<_>>();
            rows.sort_by_key(|(_, (t, _))| std::cmp::Reverse(*t));
            self.0.extend(rows.into_iter().take(1000));
        }
        self.0.insert(Self::entry(name), (now, url));
    }
    fn load(path: &Path) -> Self {
        std::fs::File::open(path)
            .ok()
            .and_then(|file| serde_json::from_reader(file.take(1024 * 1024)).ok())
            .unwrap_or_default()
    }
    fn save(&self, path: &Path) {
        let Some(dir) = path.parent() else { return };
        if std::fs::create_dir_all(dir).is_err() {
            return;
        }
        let Ok(data) = serde_json::to_vec(self) else {
            return;
        };
        let tmp = path.with_extension("temp");
        if data.len() <= 1024 * 1024 && std::fs::write(&tmp, data).is_ok() {
            let _ = std::fs::rename(tmp, path);
        }
    }
}

pub enum Update {
    Details(Box<MovieInfo>),
    Faces(BTreeMap<String, String>),
}
fn fill_sheet(details: &mut MovieInfo, result: dock_core::online::ResultSet) {
    dock_core::enrichment::merge(details, result.info);
    if details.trailer.as_deref().and_then(stream).is_none() {
        if let Some(url) = result
            .extra
            .clips
            .into_iter()
            .find_map(|clip| match clip.route {
                Route::Stream(url) => stream(&url),
                _ => None,
            })
        {
            details.trailer = Some(url);
        }
    }
}
pub fn lookup(
    name: &str,
    mut details: MovieInfo,
    english: bool,
    at: i64,
    cancel: &AtomicBool,
    tx: std::sync::mpsc::Sender<Update>,
    extended: bool,
) {
    static DIRECTORY: Mutex<i64> = Mutex::new(0);
    static CLIENT: OnceLock<Option<reqwest::blocking::Client>> = OnceLock::new();
    let Some(client) = CLIENT.get_or_init(|| {
        reqwest::blocking::Client::builder()
            .https_only(true)
            .connect_timeout(Duration::from_secs(3))
            .timeout(Duration::from_secs(5))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .ok()
    }) else {
        return;
    };
    let get = |url: String| -> Option<Value> {
        if cancel.load(Ordering::Acquire) {
            return None;
        }
        let response = client.get(url).send().ok()?;
        if response.status() != 200 {
            return None;
        }
        serde_json::from_reader(response.take(1024 * 1024)).ok()
    };
    if extended {
        // Only on explicit request. No catalogue address or performer names.
        let query = dock_core::online::Query {
            film: film(name, &details),
            actors: vec![],
            lang: if english { "en" } else { "fr" },
            metadata: true,
            clips: true,
            tmdb: false,
        };
        let start = std::time::Instant::now();
        if let Ok(result) = dock_core::online::query(query, "", |url| {
            if start.elapsed() < Duration::from_secs(18) {
                get(url.to_owned()).unwrap_or_default()
            } else {
                Value::Null
            }
        }) {
            fill_sheet(&mut details, result)
        }
    } else if details.trailer.as_deref().and_then(stream).is_none() {
        let f = film(name, &details);
        let terms = f.store_terms();
        'stores: for country in if english {
            ["US", "GB", "FR"]
        } else {
            ["FR", "CA", "US"]
        } {
            for term in terms.iter().take(2) {
                let url = discovery::url(
                    "https://itunes.apple.com/search",
                    &[
                        ("term", term),
                        ("country", country),
                        ("media", "movie"),
                        ("entity", "movie"),
                        ("limit", "12"),
                    ],
                );
                let Some(answer) = get(url) else {
                    break 'stores;
                };
                if complete(&f, &mut details, &answer) {
                    break 'stores;
                }
            }
        }
    }
    let names = names(&details.cast)
        .take(4)
        .filter(|s| public_name(s))
        .map(String::from)
        .collect::<Vec<_>>();
    if cancel.load(Ordering::Acquire)
        || tx.send(Update::Details(Box::new(details))).is_err()
        || names.is_empty()
    {
        return;
    }
    let Some(home) = std::env::var_os("HOME") else {
        return;
    };
    let file = Path::new(&home).join("Library/Caches/DockIPTV/portraits-v1.json");
    // Serialize the directory, including its negative answers and one-minute cool-down.
    let Ok(mut resting) = DIRECTORY.lock() else {
        return;
    };
    if cancel.load(Ordering::Acquire) {
        return;
    }
    let mut cache = PhotoCache::load(&file);
    let mut portraits = BTreeMap::new();
    let mut changed = false;
    for name in names {
        if cancel.load(Ordering::Acquire) {
            break;
        }
        let link = if let Some(value) = cache.get(&name, at) {
            value
        } else {
            if *resting > at {
                continue;
            }
            let Some(answer) = get(discovery::url(
                "https://api.tvmaze.com/search/people",
                &[("q", &name)],
            ))
            .filter(Value::is_array) else {
                if !cancel.load(Ordering::Acquire) {
                    *resting = at.saturating_add(60)
                }
                continue;
            };
            let url = portrait(&name, &answer);
            cache.keep(&name, url.clone(), at);
            changed = true;
            url
        };
        if let Some(url) = link {
            portraits.insert(name, url);
        }
    }
    if changed {
        cache.save(&file);
    }
    if !portraits.is_empty() {
        let _ = tx.send(Update::Faces(portraits));
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_respects_catalogue_metadata_and_fallback() {
        let mut item = Item {
            group: "Archives".into(),
            ..Item::default()
        };
        assert_eq!(card_facts(&item), "Archives");
        item.year = Some(1989);
        item.genre = Some("Aventure / Comédie / Action".into());
        item.runtime = Some("01:48:00".into());
        item.rating_milli = Some(7300);
        assert_eq!(
            card_facts(&item),
            "1989 · 1 h 48 · Note 7,3 · Aventure, Comédie"
        );
        let mut info = MovieInfo::default();
        complete_from_catalogue(&mut info, &item);
        assert_eq!(info.duration, "01:48:00");
    }

    use serde_json::json;
    #[test]
    fn cast_uses_full_sheet_and_resets_after_metadata_changes() {
        assert_eq!(cast_page("0", 2), (0, 1, vec![]));
        let names = "A, B, B, C, D / E, F, G, H, I, J";
        let first = cast_page(names, 1);
        assert_eq!((first.0, first.1, first.2.len()), (0, 1, 10));
        assert_eq!(
            cast_page(&format!("{names}; K | L"), usize::MAX),
            (1, 2, vec!["K", "L"])
        );
        assert_eq!(cast_page("Camille", 1), (0, 1, vec!["Camille"]));
    }
    #[test]
    fn extended_results_preserve_provider_and_accept_only_direct_clips() {
        let mut info = MovieInfo {
            director: "Provider".into(),
            ..Default::default()
        };
        let mut results = dock_core::online::ResultSet::default();
        results.info.director = "Other".into();
        results.info.description = "Synopsis".into();
        for address in [
            "https://example.invalid/video.mp4",
            "https://example.invalid/clip.mov",
        ] {
            results.extra.clips.push(discovery::Clip {
                route: Route::Stream(address.into()),
                source: "Apple",
                speech: Default::default(),
            });
        }
        fill_sheet(&mut info, results);
        assert_eq!(info.director, "Provider");
        assert_eq!(info.description, "Synopsis");
        assert_eq!(
            info.trailer.as_deref(),
            Some("https://example.invalid/video.mp4")
        );
    }
    #[test]
    fn banner_and_detail_fallback_to_imported_genre_without_losing_provider_fields() {
        let mut item = Item {
            genre: Some(" Drame, Historique ".into()),
            group: "FR".into(),
            year: Some(2011),
            rating_milli: Some(8500),
            ..Default::default()
        };
        let mut info = MovieInfo {
            genre: "0".into(),
            ..Default::default()
        };
        complete_from_catalogue(&mut info, &item);
        assert_eq!(facts(&info), "2011  ·  Drame, Historique");
        assert_eq!(rating(&info).as_deref(), Some("8,5"));
        assert_eq!(genre_or_group(&item), "Drame, Historique");
        info.genre = "Aventure".into();
        info.release_date = "8 mai 2012".into();
        info.rating = Some(7.);
        complete_from_catalogue(&mut info, &item);
        assert_eq!(facts(&info), "2012  ·  Aventure");
        assert_eq!(rating(&info).as_deref(), Some("7,0"));
        item.genre = None;
        assert_eq!(genre_or_group(&item), "FR");
        let mut old = MovieInfo::default();
        complete_from_catalogue(&mut old, &item);
        assert!(old.genre.is_empty());
    }
    #[test]
    fn original_banner_keeps_only_the_year_first_genres_and_unique_names() {
        let info = MovieInfo {
            release_date: "19 mars 2026".into(),
            duration: "01:48:00".into(),
            genre: "Aventure | Drame,Drame/ Mystère · Fantastique".into(),
            cast: "Rose | Rose / Tom ; Lou, Jan".into(),
            director: "Alex · Léa · Jo".into(),
            rating: Some(8.43),
            ..Default::default()
        };
        assert_eq!(facts(&info), "2026  ·  1 h 48  ·  Aventure, Drame, Mystère");
        assert_eq!(
            credits(&info),
            "Avec Rose, Tom, Lou   ·   Réalisation : Alex, Léa"
        );
        assert_eq!(rating(&info).as_deref(), Some("8,4"));
        assert_eq!(year(" été 2001 "), "2001");
        assert_eq!(year("  à venir "), "à venir");
        assert!(rating(&MovieInfo {
            rating: Some(0.),
            ..Default::default()
        })
        .is_none());
        assert_eq!(
            facts(&MovieInfo {
                release_date: "0".into(),
                duration: "0".into(),
                genre: "0".into(),
                ..Default::default()
            }),
            ""
        );
    }
    #[test]
    fn only_a_single_exact_safe_portrait_is_accepted() {
        let path = "https://static.tvmaze.com/uploads/face.jpg";
        let person =
            |address: &str| json!({"person":{"name":"Édith Morel","image":{"medium":address}}});
        assert_eq!(
            portrait("Edith Morel", &json!([person(path)])).as_deref(),
            Some(path)
        );
        assert!(portrait("Edith Morel", &json!([person(path), person(path)])).is_none());
        assert!(portrait(
            "Edith Morel",
            &json!([person("https://static.tvmaze.com.evil.invalid/a")])
        )
        .is_none());
        assert!(portrait("Le Edith Morel", &json!([person(path)])).is_none());
        assert!(portrait("Edith Martin", &json!([person(path)])).is_none());
        assert!(!public_name("user@example.invalid"));
        assert!(!public_name("https://example.invalid"));
    }
    #[test]
    fn misses_expire_before_hits_and_leave_no_cleartext_names() {
        let mut known = PhotoCache::default();
        known.keep(
            "Chloé Brun",
            Some("https://static.tvmaze.com/a.jpg".into()),
            100,
        );
        known.keep("Paul Martin", None, 100);
        assert!(known.get("Chloé Brun", 99).is_none());
        assert!(known.get("Chloe Brun", 100).is_none());
        assert_eq!(known.get("Paul Martin", 101), Some(None));
        assert!(known.get("Paul Martin", 100 + 86400 * 14).is_none());
        assert!(known
            .get("chloé   brun", 100 + 86400 * 59)
            .unwrap()
            .is_some());
        assert!(known.get("Chloé Brun", 100 + 86400 * 60).is_none());
        assert!(!serde_json::to_string(&known).unwrap().contains("Martin"));
    }
    #[test]
    fn no_external_watch_page_and_no_trailer_for_a_remake() {
        assert!(stream("https://www.youtube.com/watch?v=abcdefghijk").is_none());
        assert!(stream("https://example.invalid/movie.mp4").is_some());
        let mut m = MovieInfo {
            director: "Décor".into(),
            ..Default::default()
        };
        let f = film("Les couleurs (2024) HD", &m);
        let row = |year: u16, host: &str| json!({"kind":"feature-movie","trackName":"Les couleurs","trackTimeMillis":6480000,"releaseDate":format!("{year}-02-01"),"artistName":"Autre","primaryGenreName":"Drame","longDescription":"Résumé","previewUrl":format!("https://{host}/video.mp4")});
        for v in [
            json!([row(1981, "video.apple.com")]),
            json!([row(2024, "video.apple.com.invalid")]),
            json!([row(2024, "video.apple.com"), row(2024, "other.apple.com")]),
        ] {
            assert!(!complete(&f, &mut m, &json!({"results":v})));
        }
        assert!(complete(
            &f,
            &mut m,
            &json!({"results":[row(2024,"video.apple.com")]})
        ));
        assert_eq!(m.duration, "108");
        assert_eq!(
            (&*m.director, &*m.genre, &*m.description),
            ("Décor", "Drame", "Résumé")
        );
    }
}
