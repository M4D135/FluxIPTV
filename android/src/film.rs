//! Optional store lookup. The transport is invoked only by an adult's explicit
//! action from the film sheet. Provider credentials and URLs are never sent.
use dock_core::{
    discovery::{self, Film, Route},
    MovieInfo,
};
use serde_json::Value;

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
fn apply(film: &Film, data: &Value, info: &mut MovieInfo) -> bool {
    let Some(Route::Stream(url)) = film.match_store(data) else {
        return false;
    };
    let Some(item) = discovery::list(&data["results"]).iter().find(|r| {
        r["previewUrl"] == url
            && r["kind"] == "feature-movie"
            && film.matches(&discovery::text(&r["trackName"]))
    }) else {
        return false;
    };
    info.trailer.get_or_insert(url);
    fill(&mut info.description, &item["longDescription"], 3000);
    fill(&mut info.description, &item["shortDescription"], 3000);
    fill(&mut info.director, &item["artistName"], 180);
    fill(&mut info.genre, &item["primaryGenreName"], 100);
    fill(&mut info.release_date, &item["releaseDate"], 10);
    true
}
pub fn search(
    film: Film,
    mut info: MovieInfo,
    english: bool,
    mut get: impl FnMut(&str) -> Result<Vec<u8>, String>,
) -> Result<MovieInfo, String> {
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
            if apply(&film, &data, &mut info) {
                return Ok(info);
            }
        }
    }
    Err(if answered {
        "Aucune bande-annonce certaine pour ce film."
    } else {
        "La recherche de bande-annonce a échoué."
    }
    .into())
}
pub fn tags(info: &MovieInfo) -> String {
    let score = info
        .rating
        .filter(|s| s.is_finite() && *s >= 0. && *s <= 10.)
        .map(|s| format!("★  {s:.1} / 10"))
        .unwrap_or_default();
    [&info.release_date, &info.genre, &score]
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
}
