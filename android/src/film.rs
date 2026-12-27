//! Optional store lookup. The transport is invoked only by an adult's explicit
//! action from the film sheet. Provider credentials and URLs are never sent.
use dock_core::{
    discovery::{self, Film, Route},
    MovieInfo,
};
use serde_json::Value;

/// Keep the catalogue item as a last resort and never borrow a URL from a
/// different version. The network policy still checks each route on opening.
pub fn playback(item: &mut dock_core::Item, movie: Option<&(String, MovieInfo)>) -> Vec<String> {
    let Some((_, info)) =
        movie.filter(|(id, _)| item.kind == dock_core::Kind::Movie && id == &item.id)
    else {
        return vec![];
    };
    let mut urls = Vec::new();
    for url in info.playback_urls.iter().chain([&item.url]) {
        if crate::network::http(url).is_some() && !urls.contains(url) {
            urls.push(url.clone());
        }
    }
    if !urls.is_empty() {
        item.url = urls.remove(0);
    }
    urls
}
pub fn identity(title: &str, m: &MovieInfo) -> Film {
    let mut film = Film::default();
    for name in [title, &m.original_title] {
        if name.len() <= 256
            && !name
                .chars()
                .any(|c| c.is_control() || matches!(c, '@' | '?' | '=' | '&' | '/' | '\\' | '#'))
        {
            film.add(name);
        }
    }
    film.year = film.year.or_else(|| m.release_date.get(..4)?.parse().ok());
    film
}
fn fill(target: &mut String, value: &Value, max: usize) {
    let s = discovery::text(value);
    if target.trim().is_empty() && !s.contains("://") && !s.contains('<') {
        *target = s.chars().take(max).collect();
    }
}
#[cfg(test)]
fn apply(film: &Film, data: &Value, info: &mut MovieInfo) -> bool {
    apply_options(film, data, info, true, true)
}
fn apply_options(
    film: &Film,
    data: &Value,
    info: &mut MovieInfo,
    trailers: bool,
    facts: bool,
) -> bool {
    // A trailer must be a validated, unambiguous HTTPS preview. A facts-only
    // request can also use an exact movie match without a preview.
    let preview = if trailers {
        let Some(Route::Stream(url)) = film.match_store(data) else {
            return false;
        };
        Some(url)
    } else {
        None
    };
    let Some(item) = film.one(discovery::list(&data["results"]).iter().filter(|r| {
        r["kind"] == "feature-movie"
            && film.matches(&discovery::text(&r["trackName"]))
            && film.dated(
                r["releaseDate"]
                    .as_str()
                    .and_then(|d| d.get(..4)?.parse().ok()),
            )
            && preview
                .as_ref()
                .is_none_or(|url| r["previewUrl"].as_str() == Some(url.as_str()))
    })) else {
        return false;
    };
    if let Some(url) = preview {
        info.trailer.get_or_insert(url);
    }
    if facts {
        fill(&mut info.description, &item["longDescription"], 3000);
        fill(&mut info.description, &item["shortDescription"], 3000);
        fill(&mut info.director, &item["artistName"], 180);
        fill(&mut info.genre, &item["primaryGenreName"], 100);
        fill(&mut info.release_date, &item["releaseDate"], 10);
        if info.duration.is_empty() {
            if let Some(ms) = item["trackTimeMillis"]
                .as_u64()
                .filter(|ms| (1..=86400000).contains(ms))
            {
                info.duration = format!("{} min", ms.div_ceil(60000));
            }
        }
    }
    true
}
#[cfg(test)]
fn search(
    film: Film,
    info: MovieInfo,
    english: bool,
    get: impl FnMut(&str) -> Result<Vec<u8>, String>,
) -> Result<MovieInfo, String> {
    search_options(film, info, english, true, true, get)
}
pub fn search_options(
    film: Film,
    mut info: MovieInfo,
    english: bool,
    trailers: bool,
    facts: bool,
    mut get: impl FnMut(&str) -> Result<Vec<u8>, String>,
) -> Result<MovieInfo, String> {
    if !trailers && !facts {
        return Err("Recherche en ligne désactivée.".into());
    }
    let mut fallback = None;
    let terms = film.store_terms();
    if terms.is_empty() {
        return Err("Titre non reconnu.".into());
    }
    let mut answered = false;
    for country in if english {
        ["US", "GB", "FR"]
    } else {
        ["FR", "CA", "US"]
    } {
        for term in terms.iter().take(2) {
            let address = discovery::url(
                "https://itunes.apple.com/search",
                &[
                    ("term", term),
                    ("country", country),
                    ("media", "movie"),
                    ("entity", "movie"),
                    ("limit", "12"),
                ],
            );
            let Ok(bytes) = get(&address) else { continue };
            let Ok(data) = serde_json::from_slice::<Value>(&bytes) else {
                continue;
            };
            answered = true;
            if apply_options(&film, &data, &mut info, trailers, facts) {
                return Ok(info);
            }
            if facts && trailers && fallback.is_none() {
                let mut copy = info.clone();
                if apply_options(&film, &data, &mut copy, false, true) {
                    fallback = Some(copy);
                }
            }
        }
    }
    if let Some(result) = fallback {
        return Ok(result);
    }
    Err(if !answered {
        "La recherche sur Apple a échoué."
    } else if facts {
        "Aucune fiche certaine pour ce film."
    } else {
        "Aucune bande-annonce certaine pour ce film."
    }
    .into())
}
/// Xtream returns runtime as minutes, H:MM:SS, M:SS or a human label.
/// Round partial minutes up, like the player's measured length.
pub fn minutes(detail: &str) -> Option<u64> {
    if detail.len() > 48 {
        return None;
    }
    let text = detail
        .to_ascii_lowercase()
        .replace([' ', '\u{a0}', '\u{202f}'], "");
    let digits = |s: &str| s.parse::<u64>().ok().filter(|n| *n <= 1440);
    let minutes = if text.contains(':') {
        let mut parts = text.split(':');
        let a = digits(parts.next()?)?;
        let b = digits(parts.next()?).filter(|n| *n < 60)?;
        if let Some(c) = parts.next() {
            if parts.next().is_some() || a > 24 {
                return None;
            }
            a * 60 + b + u64::from(digits(c).filter(|n| *n < 60)? > 0)
        } else {
            a + u64::from(b > 0)
        }
    } else {
        let bare = ["minutes", "minute", "mins", "min", "m"]
            .iter()
            .find_map(|s| text.strip_suffix(s))
            .unwrap_or(&text);
        if let Some((hours, mins)) = bare.split_once('h') {
            digits(hours)? * 60
                + if mins.is_empty() {
                    0
                } else {
                    digits(mins).filter(|n| *n < 60)?
                }
        } else {
            digits(bare)?
        }
    };
    (1..=1440).contains(&minutes).then_some(minutes)
}
pub fn tags(info: &MovieInfo) -> String {
    let duration = minutes(&info.duration)
        .map(|m| {
            if m < 60 {
                format!("{m} min")
            } else {
                format!("{} h {:02}", m / 60, m % 60)
            }
        })
        .unwrap_or_default();
    let score = info
        .rating
        .filter(|s| s.is_finite() && *s >= 0. && *s <= 10.)
        .map(|s| format!("★  {s:.1} / 10"))
        .unwrap_or_default();
    [
        &info.release_date,
        &duration,
        &info.genre,
        &info.country,
        &score,
    ]
    .iter()
    .map(|s| s.trim())
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join(" · ")
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn row(url: &str, year: u16) -> Value {
        json!({"kind":"feature-movie","trackName":"La traversée","releaseDate":format!("{year}-09-10T00:00:00Z"),"previewUrl":url,"artistName":"A. Morel","longDescription":"Une traversée.","primaryGenreName":"Drame"})
    }
    #[test]
    fn no_confusion_with_remakes_untrusted_hosts_or_ambiguous_titles() {
        let mut info = MovieInfo::default();
        let film = identity("La traversée (2020)", &info);
        let good = row("https://video.apple.com/demo.m4v", 2020);
        assert!(!apply(
            &film,
            &json!({"results":[row("https://video.apple.com/demo.m4v",1993)]}),
            &mut info
        ));
        assert!(!apply(
            &film,
            &json!({"results":[row("https://video.apple.com.invalid/demo.m4v",2020)]}),
            &mut info
        ));
        assert!(!apply(
            &identity("La traversée", &info),
            &json!({"results":[good,good]}),
            &mut info
        ));
        assert!(info.trailer.is_none());
    }
    #[test]
    fn explicit_search_keeps_source_metadata_and_never_uses_its_stream_url() {
        let info = MovieInfo {
            director: "Fournisseur".into(),
            playback_urls: vec!["https://media.invalid/movie.mp4".into()],
            rating: Some(8.5),
            ..Default::default()
        };
        let film = identity("La traversée (2020)", &info);
        let mut n = 0;
        let m = search(film, info, false, |url| {
            n += 1;
            assert!(
                url.starts_with("https://itunes.apple.com/search?")
                    && url.contains("country=FR")
                    && !url.contains("media.invalid")
            );
            Ok(
                json!({"results":[row("https://video.apple.com/demo.m4v",2020)]})
                    .to_string()
                    .into_bytes(),
            )
        })
        .unwrap();
        assert_eq!(n, 1);
        assert_eq!(m.director, "Fournisseur");
        assert_eq!(m.description, "Une traversée.");
        assert_eq!(tags(&m), "2020-09-10 · Drame · ★  8.5 / 10");
        assert_eq!(
            m.trailer.as_deref(),
            Some("https://video.apple.com/demo.m4v")
        );
        let bad = identity("https://media.invalid/movie.mp4", &m);
        assert!(search(bad, m, false, |_| panic!("unexpected request")).is_err());
    }
    #[test]
    fn runtime_and_country_follow_the_provider_and_invalid_times_are_not_guessed() {
        for value in [
            "97",
            "97 minutes",
            "1h37",
            "1 h 37 min",
            "01:37:00",
            "96:17",
        ] {
            assert_eq!(minutes(value), Some(97), "{value}");
        }
        for value in [
            "",
            "00:00:00",
            "0",
            "12:60:09",
            "25:00:00",
            "-3",
            "2020",
            "1h91",
            "1:00:00:00",
        ] {
            assert_eq!(minutes(value), None, "{value}");
        }
        let m = MovieInfo {
            duration: "01:37:00".into(),
            country: "France".into(),
            genre: "Drame".into(),
            ..Default::default()
        };
        assert_eq!(tags(&m), "1 h 37 · Drame · France");
    }
    #[test]
    fn online_facts_and_trailer_choices_are_independent() {
        let mut good = row("https://video.apple.com/demo.m4v", 2020);
        good["trackTimeMillis"] = json!(5_820_000);
        let info = MovieInfo::default();
        let film = identity("La traversée (2020)", &info);
        assert!(
            search_options(film.clone(), info.clone(), false, false, false, |_| panic!(
                "disabled"
            ))
            .is_err()
        );
        let only_preview = search_options(film.clone(), info.clone(), false, true, false, |_| {
            Ok(json!({"results":[good]}).to_string().into_bytes())
        })
        .unwrap();
        assert!(only_preview.trailer.is_some() && only_preview.director.is_empty());
        good["previewUrl"] = Value::Null;
        let only_facts = search_options(film.clone(), info.clone(), false, false, true, |_| {
            Ok(json!({"results":[good]}).to_string().into_bytes())
        })
        .unwrap();
        assert!(only_facts.trailer.is_none());
        assert_eq!(only_facts.director, "A. Morel");
        assert_eq!(only_facts.duration, "97 min");
        let wrong = row("https://video.apple.com/demo.m4v", 1990);
        assert!(search_options(film, info, false, false, true, |_| Ok(
            json!({"results":[wrong]}).to_string().into_bytes()
        ))
        .is_err());
    }
}
