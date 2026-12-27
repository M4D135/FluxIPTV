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
    film.tmdb = m.tmdb_id;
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
/// Only invoked by the search action on a film/series sheet. The application
/// separately checks the active profile before creating the worker.
pub fn lookup(
    mut query: dock_core::online::Query,
    mut info: MovieInfo,
    key: &str,
    mut fetch: impl FnMut(&str) -> Result<Vec<u8>, String>,
) -> Result<(MovieInfo, Box<dock_core::enrichment::Extra>), String> {
    use dock_core::{enrichment, online};
    query.clips &= info.trailer.is_none();
    if !query.metadata && !query.clips {
        return Err("Recherche en ligne désactivée.".into());
    }
    query.tmdb = online::valid_tmdb(key);
    let facts = query.metadata;
    let film = query.film.clone();
    let english = query.lang == "en";
    let mut store_tried = false;
    let mut store_found = false;
    let result = online::query(query, key, |url| {
        let apple = url.starts_with("https://itunes.apple.com/");
        store_tried |= apple;
        let payload = fetch(url)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or(Value::Null);
        if facts && apple && !store_found {
            store_found = apply_options(&film, &payload, &mut info, false, true);
        }
        payload
    })?;
    let extra = Box::new(result.extra);
    let mut success = store_found
        || !extra.source.is_empty()
        || !extra.credits.is_empty()
        || !extra.episodes.is_empty();
    enrichment::merge(&mut info, result.info);
    if facts && !store_tried && !film.series && info.description.is_empty() {
        if let Ok(found) = search_options(film, info.clone(), english, false, true, &mut fetch) {
            info = found;
            success = true;
        }
    }
    if let Some(clip) = extra.clips.first() {
        info.trailer.get_or_insert_with(|| match &clip.route {
            Route::Stream(url) => url.clone(),
            Route::Youtube(id) => format!("https://www.youtube.com/watch?v={id}"),
        });
        success = true;
    }
    if !success {
        return Err("Aucun résultat certain pour ce titre.".into());
    }
    Ok((info, extra))
}

/// The Xtream parser only adds E<n> when the provider supplied a number.
/// Never infer an episode number from list position, even for specials.
pub fn enrich_episode(
    ep: &mut dock_core::Item,
    series: &dock_core::Item,
    extra: &dock_core::enrichment::Extra,
) {
    let season = ep
        .group
        .rsplit_once(" · Saison ")
        .and_then(|(_, n)| n.parse().ok());
    let name = ep
        .title
        .split_once(" · ")
        .map_or(ep.title.as_str(), |(n, _)| n);
    let number = name
        .strip_prefix("Épisode ")
        .or_else(|| name.strip_prefix('E'))
        .and_then(|v| v.parse().ok());
    let Some(row) = season.zip(number).and_then(|key| extra.episodes.get(&key)) else {
        return;
    };
    if ep.description.is_empty() {
        ep.description.clone_from(&row.summary);
    }
    if (ep.logo.is_empty() || ep.logo == series.logo) && !row.image.is_empty() {
        ep.logo.clone_from(&row.image);
    }
    if !ep.title.contains(" · ") && ep.title.starts_with("Épisode ") && !row.name.is_empty() {
        ep.title.push_str(" · ");
        ep.title.push_str(&row.name);
    }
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
/// A short movie reply may contain a duration but omit the genre or date.
/// Keep those fields from the selected version, never from a sibling.
pub fn detail_tags(item: &dock_core::Item, info: Option<&MovieInfo>) -> String {
    let mut fields = MovieInfo::default();
    if let Some(details) = info {
        fields.genre.clone_from(&details.genre);
        fields.release_date.clone_from(&details.release_date);
        fields.duration.clone_from(&details.duration);
        fields.country.clone_from(&details.country);
        fields.rating = details.rating;
    }
    if fields.release_date.trim().is_empty() {
        fields.release_date = item.year.map(|year| year.to_string()).unwrap_or_default();
    }
    if fields.genre.trim().is_empty() {
        fields.genre = item.genre.as_deref().unwrap_or_default().into();
    }
    fields.genre = fields
        .genre
        .split([',', '·'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    fields.rating = fields
        .rating
        .or_else(|| item.rating_milli.map(|n| n as f32 / 1000.));
    let text = tags(&fields);
    if text.is_empty() {
        item.group.clone()
    } else {
        text
    }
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
    #[test]
    fn short_movie_details_keep_genres_and_year_from_this_catalogue_entry() {
        let mut item = dock_core::Item {
            group: "Films".into(),
            ..Default::default()
        };
        assert_eq!(detail_tags(&item, None), "Films");
        item.year = Some(1994);
        item.genre = Some("  Action, Drame · , Aventure".into());
        let mut info = MovieInfo {
            duration: "01:12:00".into(),
            ..Default::default()
        };
        assert_eq!(
            detail_tags(&item, Some(&info)),
            "1994 · 1 h 12 · Action · Drame · Aventure"
        );
        info.genre = "Comédie".into();
        assert_eq!(detail_tags(&item, Some(&info)), "1994 · 1 h 12 · Comédie");
    }
    #[test]
    fn public_sources_fill_only_missing_fields_and_consent_is_respected() {
        let mut info = MovieInfo {
            director: "Fournisseur".into(),
            cast: "Luc Morel".into(),
            playback_urls: vec!["https://media.invalid/film.mov".into()],
            ..Default::default()
        };
        let mut request = dock_core::online::Query {
            film: identity("La traversée (2020)", &info),
            actors: vec!["Luc Morel".into()],
            lang: "fr",
            metadata: false,
            clips: false,
            tmdb: false,
        };
        assert!(lookup(request, info.clone(), "", |_| panic!("disabled")).is_err());
        request = dock_core::online::Query {
            film: identity("La traversée (2020)", &info),
            actors: vec!["Luc Morel".into()],
            lang: "fr",
            metadata: true,
            clips: true,
            tmdb: false,
        };
        let portrait = "https://static.tvmaze.com/uploads/person.jpg";
        let (found, extra) = lookup(request, info.clone(), "", |url| {
            assert!(!url.contains("media.invalid") && !url.contains("api_key"));
            let data = if url.contains("api.tvmaze.com/search/people") {
                json!([{"person":{"name":"Luc Morel","image":{"medium":portrait}}}])
            } else if url.contains("itunes.apple.com") {
                json!({"results":[row("https://video.apple.com/preview.m4v",2020)]})
            } else {
                Value::Null
            };
            Ok(data.to_string().into_bytes())
        })
        .unwrap();
        assert_eq!(found.director, info.director);
        assert_eq!(found.playback_urls, info.playback_urls);
        assert_eq!(found.description, "Une traversée.");
        assert_eq!(
            found.trailer.as_deref(),
            Some("https://video.apple.com/preview.m4v")
        );
        assert_eq!(extra.credits["Luc Morel"], portrait);
        info.trailer = Some("https://example.invalid/preview.mp4".into());
        let request = dock_core::online::Query {
            film: identity("La traversée (2020)", &info),
            actors: vec![],
            lang: "fr",
            metadata: false,
            clips: true,
            tmdb: false,
        };
        assert!(lookup(request, info, "", |_| panic!("provider wins")).is_err());
    }
    #[test]
    fn episode_facts_require_an_explicit_season_and_number() {
        use dock_core::{enrichment, Item};
        let series = Item {
            logo: "cover".into(),
            ..Default::default()
        };
        let mut ep = Item {
            group: "Le port · Saison 2".into(),
            title: "Épisode 12".into(),
            logo: series.logo.clone(),
            ..Default::default()
        };
        let mut extra = enrichment::Extra::default();
        extra.episodes.insert(
            (2, 12),
            enrichment::Episode {
                name: "Le bateau".into(),
                image: "still".into(),
                summary: "Au large".into(),
            },
        );
        let mut other = Item {
            group: ep.group.clone(),
            title: "Le port".into(),
            ..Default::default()
        };
        enrich_episode(&mut other, &series, &extra);
        assert!(other.description.is_empty());
        enrich_episode(&mut ep, &series, &extra);
        assert_eq!(ep.title, "Épisode 12 · Le bateau");
        assert_eq!(ep.description, "Au large");
        assert_eq!(ep.logo, "still");
        ep.description = "Synopsis du fournisseur".into();
        enrich_episode(&mut ep, &series, &extra);
        assert_eq!(ep.description, "Synopsis du fournisseur");
    }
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
