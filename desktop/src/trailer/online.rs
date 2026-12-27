//! Only a validated title, date, credited names and public movie identifiers
//! enter the external search. No catalogue URL, source or profile is needed.
use super::*;
use dock_core::{discovery as find, enrichment as facts};
use find::{Clip, Speech};
use serde_json::Value;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

#[derive(Default)]
pub(super) struct ResultSet {
    pub info: MovieInfo,
    pub extra: facts::Extra,
}
pub(super) struct Query {
    pub film: Film,
    pub actors: Vec<String>,
    pub lang: &'static str,
    pub metadata: bool,
    pub clips: bool,
    pub tmdb: bool,
}

fn entity(f: &Film, lang: &str, get: &mut impl FnMut(&str) -> Value) -> Value {
    let wiki = |params: &[(&str, &str)]| {
        let mut args = params.to_vec();
        args.push(("format", "json"));
        find::url("https://www.wikidata.org/w/api.php", &args)
    };
    let mut searches = Vec::new();
    if let Some(id) = f.tmdb {
        let property = if f.series { "P4983" } else { "P4947" };
        searches.push((
            wiki(&[
                ("action", "query"),
                ("list", "search"),
                ("srsearch", &format!("haswbstatement:{property}={id}")),
                ("srlimit", "2"),
            ]),
            true,
        ));
    }
    searches.push((
        wiki(&[
            ("action", "wbsearchentities"),
            ("type", "item"),
            ("search", &f.names[0]),
            ("language", lang),
            ("uselang", lang),
            ("limit", "15"),
        ]),
        false,
    ));
    for (url, trusted) in searches {
        let ids = find::wiki_ids(&get(&url));
        if ids.is_empty() {
            continue;
        }
        let detail = get(&wiki(&[
            ("action", "wbgetentities"),
            ("ids", &ids.join("|")),
            ("props", "labels|aliases|claims|sitelinks"),
            (
                "languages",
                if lang == "en" { "en|mul" } else { "fr|en|mul" },
            ),
        ]));
        if let Some(hit) = find::wiki_choice(f, &detail, &ids, trusted) {
            return hit.clone();
        }
    }
    Value::Null
}

fn database(f: &Film, lang: &str, key: &str, get: &mut impl FnMut(&str) -> Value) -> Option<Value> {
    if !storage::valid_tmdb(key) {
        return None;
    }
    let group = if f.series { "tv" } else { "movie" };
    let id = if let Some(id) = f.tmdb {
        id
    } else {
        let stamp = f.year.map(|y| y.to_string());
        let mut args = vec![
            ("query", f.names.first()?.as_str()),
            ("language", lang),
            ("include_adult", "false"),
            ("api_key", key),
        ];
        if let Some(year) = &stamp {
            args.push((
                if f.series {
                    "first_air_date_year"
                } else {
                    "year"
                },
                year,
            ))
        }
        let reply = get(&find::url(
            &format!("https://api.themoviedb.org/3/search/{group}"),
            &args,
        ));
        f.match_tmdb(&reply)?
    };
    let v = get(&find::url(
        &format!("https://api.themoviedb.org/3/{group}/{id}"),
        &[
            ("language", lang),
            ("api_key", key),
            ("append_to_response", "credits,videos"),
            (
                "include_video_language",
                if lang == "fr" {
                    "fr,en,null"
                } else {
                    "en,null"
                },
            ),
        ],
    ));
    (find::movie_id(&v["id"]) == Some(id)).then_some(v)
}
fn direct(f: &Film, lang: &str, get: &mut impl FnMut(&str) -> Value) -> Option<Clip> {
    for country in if lang == "en" {
        ["US", "GB", "FR"]
    } else {
        ["FR", "CA", "US"]
    } {
        for term in f.store_terms().iter().take(2) {
            let response = get(&find::url(
                "https://itunes.apple.com/search",
                &[
                    ("term", term),
                    ("country", country),
                    ("media", "movie"),
                    ("entity", "movie"),
                    ("limit", "12"),
                ],
            ));
            if response.is_null() {
                break;
            }
            if let Some(route) = f.match_store(&response) {
                return Some(Clip {
                    route,
                    speech: Speech::said(if country == "US" || country == "GB" {
                        "en"
                    } else {
                        "fr"
                    }),
                    source: "iTunes Store",
                });
            }
        }
    }
    for all in [false, true] {
        if all && f.year.is_none() {
            continue;
        }
        let response = get(&find::archive_query(f, all)?);
        if response.is_null() {
            break;
        }
        for (id, speech) in find::archive_candidates(f, &response, lang, all)
            .into_iter()
            .take(3)
        {
            let files = get(&format!("https://archive.org/metadata/{id}/files"));
            if let Some(route) = find::archive_stream(&id, &files) {
                return Some(Clip {
                    route,
                    speech,
                    source: "Internet Archive",
                });
            }
        }
    }
    None
}
fn query(q: Query, key: &str, mut get: impl FnMut(&str) -> Value) -> Result<ResultSet, String> {
    let Query {
        mut film,
        lang,
        actors,
        metadata,
        clips,
        tmdb,
    } = q;
    if film.names.is_empty() {
        return Err("Titre non reconnu.".into());
    }
    let mut result = ResultSet::default();
    let extra = &mut result.extra;
    let v = entity(&film, lang, &mut get);
    let (page, mut found) = find::wiki_read(&mut film, &v, lang);
    if let Some(v) = tmdb.then(|| database(&film, lang, key, &mut get)).flatten() {
        film.tmdb = find::movie_id(&v["id"]);
        if film.original.is_empty() {
            film.original = find::text(&v["original_language"])
        }
        if clips {
            found.extend(find::tmdb_clips(&v, lang));
        }
        if metadata {
            result.info = facts::tmdb(&v, extra);
            extra.source = "TMDB".into();
        }
    }
    if clips {
        if let Some((name, id, l)) = find::kino(&film, lang) {
            let base = if film.series {
                "https://api.kinocheck.com/shows"
            } else {
                "https://api.kinocheck.com/movies"
            };
            found.extend(find::kino_clips(
                &get(&find::url(base, &[(name, &id), ("language", &l)])),
                &film,
                lang,
            ));
        }
        if !film.series
            && !found
                .iter()
                .any(|clip| matches!(clip.route, Route::Stream(_)))
        {
            found.extend(direct(&film, lang, &mut get));
        }
        extra.clips = find::ranked(found, None, lang, &film.original);
    }
    if metadata {
        if let Some(page) = page.filter(|_| result.info.description.is_empty()) {
            if let Ok(mut url) = url::Url::parse(&format!(
                "https://{lang}.wikipedia.org/api/rest_v1/page/summary"
            )) {
                if let Ok(mut path) = url.path_segments_mut() {
                    path.push(&page.replace(' ', "_"));
                }
                if let Some(desc) = facts::public_summary(&get(url.as_str())) {
                    result.info.description = desc;
                    extra.source = "Wikipédia".into();
                }
            }
        }
        if film.series {
            let reply = get(&find::url(
                "https://api.tvmaze.com/search/shows",
                &[("q", &film.names[0])],
            ));
            if let Some(id) = film.match_tvmaze(&reply) {
                extra.episodes = facts::tvmaze(
                    &get(&format!("https://api.tvmaze.com/shows/{id}/episodes")),
                    lang,
                );
            }
        }
        for name in actors.into_iter().take(6) {
            if extra.credits.contains_key(&name) {
                continue;
            }
            let v = get(&find::url(
                "https://api.tvmaze.com/search/people",
                &[("q", &name)],
            ));
            if v.is_null() {
                break;
            }
            if let Some(portrait) = facts::portrait(&v, &name) {
                extra.credits.insert(name, portrait);
            }
        }
    }
    extra.original_language = film.original;
    extra.searched = true;
    Ok(result)
}
pub(super) fn run(q: Query, cancelled: Arc<AtomicBool>) -> Result<ResultSet, String> {
    let client = reqwest::blocking::Client::builder()
        .https_only(true)
        .user_agent(concat!("DockIPTV/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(3))
        .timeout(Duration::from_secs(5))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "Recherche indisponible")?;
    let key = if q.tmdb {
        storage::read_tmdb().unwrap_or_default()
    } else {
        String::new()
    };
    let start = Instant::now();
    let mut answered = false;
    let result = query(q, &key, |url| {
        if cancelled.load(Ordering::Acquire) || start.elapsed() >= Duration::from_secs(18) {
            return Value::Null;
        }
        let Ok(res) = client.get(url).send() else {
            return Value::Null;
        };
        if !res.status().is_success() {
            return Value::Null;
        }
        let Ok(doc) = serde_json::from_reader(res.take(4 * 1024 * 1024)) else {
            return Value::Null;
        };
        answered = true;
        doc
    })?;
    if !answered {
        return Err("Services de recherche indisponibles.".into());
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn request() -> Query {
        let mut film = Film::default();
        film.add("Soleil (2021)");
        Query {
            film,
            lang: "fr",
            actors: vec![],
            metadata: true,
            clips: true,
            tmdb: false,
        }
    }
    #[test]
    fn public_lookup_filters_titles_and_uses_the_selected_language() {
        let mut invalid = request();
        invalid.film = Film::default();
        invalid.film.add("https://example.invalid/a.m3u");
        assert!(query(invalid, "", |_| panic!("invalid source")).is_err());
        let mut seen = false;
        let result=query(request(),"",|url|{
            assert!(!url.contains("api_key"));
            if url.contains("itunes.apple.com"){
                assert!(url.contains("country=FR"));
                seen=true;
                serde_json::json!({"results":[{"kind":"feature-movie","trackName":"Soleil","releaseDate":"2021-01-01","previewUrl":"https://video.apple.com/a.mp4"}]})
            }else{Value::Null}
        }).unwrap();
        assert!(seen);
        assert!(matches!(result.extra.clips[0].route, Route::Stream(_)));
    }
    #[test]
    fn metadata_only_never_searches_for_trailers() {
        let mut q = request();
        q.clips = false;
        let result = query(q, "", |address| {
            assert!(address.starts_with("https://www.wikidata.org/"));
            Value::Null
        })
        .unwrap();
        assert!(result.extra.clips.is_empty());
    }
}
