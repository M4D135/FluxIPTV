//! Optional, title-scoped online services. The provider login, playback URLs,
//! local item references and profile name are never parameters of a lookup.
use super::*;
use discovery::{Clip, Film, Route, Speech};
use facts::Extra;
use serde_json::Value;
use std::future::{poll_fn, Future};
use std::task::Poll;

const WIKI: &str = "https://www.wikidata.org/w/api.php";
fn endpoint(base: &str, params: &[(&str, &str)]) -> String {
    discovery::url(base, params)
}
fn wiki(params: &[(&str, &str)]) -> String {
    let mut params = params.to_vec();
    params.extend([("format", "json"), ("origin", "*")]);
    endpoint(WIKI, &params)
}
async fn load(address: &str, c: &AbortController) -> Value {
    if c.signal().aborted() {
        return Value::Null;
    }
    provider::public_json(address, c).await.unwrap_or_default()
}
async fn pair<A, B>(left: impl Future<Output = A>, right: impl Future<Output = B>) -> (A, B) {
    let mut left = std::pin::pin!(left);
    let mut right = std::pin::pin!(right);
    let mut a = None;
    let mut b = None;
    poll_fn(|cx| {
        if a.is_none() {
            if let Poll::Ready(v) = left.as_mut().poll(cx) {
                a = Some(v)
            }
        }
        if b.is_none() {
            if let Poll::Ready(v) = right.as_mut().poll(cx) {
                b = Some(v)
            }
        }
        if a.is_some() && b.is_some() {
            Poll::Ready((a.take().unwrap(), b.take().unwrap()))
        } else {
            Poll::Pending
        }
    })
    .await
}
async fn identity(f: &Film, lang: &str, c: &AbortController) -> Value {
    let name = &f.names[0];
    let mut searches = Vec::new();
    if let Some(id) = f.tmdb {
        let p = if f.series { "P4983" } else { "P4947" };
        searches.push((
            wiki(&[
                ("action", "query"),
                ("list", "search"),
                ("srsearch", &format!("haswbstatement:{p}={id}")),
                ("srlimit", "2"),
            ]),
            true,
        ))
    }
    searches.push((
        wiki(&[
            ("action", "wbsearchentities"),
            ("type", "item"),
            ("search", name),
            ("language", lang),
            ("uselang", lang),
            ("limit", "15"),
        ]),
        false,
    ));
    let prop = if f.series { "P4983" } else { "P57" };
    searches.push((
        wiki(&[
            ("action", "query"),
            ("list", "search"),
            ("srsearch", &format!("{name} haswbstatement:{prop}")),
            ("srlimit", "15"),
        ]),
        false,
    ));
    for (address, trusted) in searches {
        let answer = load(&address, c).await;
        if answer.is_null() {
            break;
        }
        let ids = discovery::wiki_ids(&answer);
        if ids.is_empty() {
            continue;
        }
        let langs = if lang == "en" { "en|mul" } else { "fr|en|mul" };
        let request = wiki(&[
            ("action", "wbgetentities"),
            ("ids", &ids.join("|")),
            ("props", "labels|aliases|claims|sitelinks"),
            ("languages", langs),
        ]);
        let rows = load(&request, c).await;
        if let Some(v) = discovery::wiki_choice(f, &rows, &ids, trusted) {
            return v.clone();
        }
    }
    Value::Null
}
async fn article(page: Option<String>, lang: &str, c: &AbortController) -> Option<String> {
    let mut url = url::Url::parse(&format!(
        "https://{lang}.wikipedia.org/api/rest_v1/page/summary"
    ))
    .ok()?;
    url.path_segments_mut().ok()?.push(&page?.replace(' ', "_"));
    facts::public_summary(&load(url.as_str(), c).await)
}
async fn maze(f: &Film, c: &AbortController) -> Value {
    if !f.series {
        return Value::Null;
    }
    let mut id = None;
    if !f.imdb.is_empty() {
        let answer = load(
            &endpoint("https://api.tvmaze.com/lookup/shows", &[("imdb", &f.imdb)]),
            c,
        )
        .await;
        if answer["externals"]["imdb"] == f.imdb {
            id = discovery::movie_id(&answer["id"])
        }
    }
    for name in f.names.iter().take(2) {
        if id.is_some() {
            break;
        }
        let reply = load(
            &endpoint("https://api.tvmaze.com/search/shows", &[("q", name)]),
            c,
        )
        .await;
        id = f.match_tvmaze(&reply)
    }
    match id {
        Some(n) => load(&format!("https://api.tvmaze.com/shows/{n}/episodes"), c).await,
        None => Value::Null,
    }
}
async fn tmdb_lookup(f: &Film, key: &str, lang: &str, c: &AbortController) -> Value {
    if key.len() != 32 || !key.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Value::Null;
    }
    let family = if f.series { "tv" } else { "movie" };
    let id = if let Some(id) = f.tmdb {
        id
    } else {
        let mut args = vec![
            ("query", f.names[0].as_str()),
            ("language", lang),
            ("include_adult", "false"),
            ("api_key", key),
        ];
        let stamp = f.year.map(|y| y.to_string());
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
        let address = endpoint(
            &format!("https://api.themoviedb.org/3/search/{family}"),
            &args,
        );
        let Some(id) = f.match_tmdb(&load(&address, c).await) else {
            return Value::Null;
        };
        id
    };
    let langs = if lang == "fr" {
        "fr,en,null"
    } else {
        "en,null"
    };
    let address = endpoint(
        &format!("https://api.themoviedb.org/3/{family}/{id}"),
        &[
            ("language", lang),
            ("api_key", key),
            ("append_to_response", "credits,videos"),
            ("include_video_language", langs),
        ],
    );
    let v = load(&address, c).await;
    if discovery::movie_id(&v["id"]) == Some(id) {
        v
    } else {
        Value::Null
    }
}
async fn kinocheck(f: &Film, language: &str, c: &AbortController) -> Vec<Clip> {
    let Some((key, value, lang)) = discovery::kino(f, language) else {
        return vec![];
    };
    let api = if f.series {
        "https://api.kinocheck.com/shows"
    } else {
        "https://api.kinocheck.com/movies"
    };
    let v = load(&endpoint(api, &[(key, &value), ("language", &lang)]), c).await;
    discovery::kino_clips(&v, f, language)
}
async fn store(f: &Film, lang: &str, c: &AbortController) -> Option<Clip> {
    if f.series {
        return None;
    }
    let locales: &[(&str, &str)] = if lang == "fr" {
        &[("FR", "fr"), ("US", "en")]
    } else {
        &[("US", "en")]
    };
    for &(country, language) in locales {
        for name in f.store_terms() {
            let api = endpoint(
                "https://itunes.apple.com/search",
                &[("country", country), ("term", &name), ("limit", "10")],
            );
            let result = load(&api, c).await;
            if let Some(route) = f.match_store(&result) {
                return Some(Clip {
                    route,
                    speech: Speech::said(language),
                    source: "iTunes Store",
                });
            }
            if result.is_null() {
                break;
            }
        }
    }
    None
}
async fn archive(f: &Film, lang: &str, c: &AbortController) -> Option<Clip> {
    if f.series {
        return None;
    }
    for all in [false, true] {
        if all && f.year.is_none() {
            continue;
        }
        let result = load(&discovery::archive_query(f, all)?, c).await;
        if result.is_null() {
            return None;
        }
        for (id, speech) in discovery::archive_candidates(f, &result, lang, all)
            .into_iter()
            .take(3)
        {
            let files = load(&format!("https://archive.org/metadata/{id}/files"), c).await;
            if let Some(route) = discovery::archive_stream(&id, &files) {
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

struct Inquiry {
    film: Film,
    language: String,
    facts: bool,
    trailers: bool,
    key: String,
    need_plot: bool,
    actors: Vec<String>,
}
async fn lookup(request: Inquiry, c: &AbortController, mut extra: Extra) -> (MovieInfo, Extra) {
    let Inquiry {
        mut film,
        language,
        facts: fill,
        trailers,
        key,
        need_plot,
        actors,
    } = request;
    let lang = &language;
    let entity = identity(&film, lang, c).await;
    let (page, mut clips) = discovery::wiki_read(&mut film, &entity, lang);
    let mut info = MovieInfo::default();
    let (tmdb, (summary, episodes)) = pair(
        tmdb_lookup(&film, &key, lang, c),
        pair(
            article(page.filter(|_| fill && need_plot), lang, c),
            async {
                if fill {
                    maze(&film, c).await
                } else {
                    Value::Null
                }
            },
        ),
    )
    .await;
    if !tmdb.is_null() {
        film.tmdb = discovery::movie_id(&tmdb["id"]);
        if film.original.is_empty() {
            film.original = discovery::text(&tmdb["original_language"])
        }
        clips.extend(discovery::tmdb_clips(&tmdb, lang));
        if fill {
            info = facts::tmdb(&tmdb, &mut extra);
            extra.source = "TMDB".into()
        }
    }
    if let Some(text) = summary {
        info.description = text;
        extra.source = "Wikipédia".into()
    }
    if fill {
        extra.episodes = facts::tvmaze(&episodes, lang);
        info.tmdb_id = film.tmdb;
    }
    if trailers {
        let kino = kinocheck(&film, lang, c).await;
        clips.extend(kino);
        if !clips
            .iter()
            .any(|clip| clip.speech.rank(lang, &film.original) <= 1)
        {
            let (a, b) = pair(store(&film, lang, c), archive(&film, lang, c)).await;
            clips.extend(a);
            clips.extend(b);
        }
        extra.clips = discovery::ranked(clips, None, lang, &film.original);
        extra.original_language = film.original;
    }
    if fill {
        for actor in actors.into_iter().take(6) {
            if extra.credits.contains_key(&actor) {
                continue;
            }
            let address = endpoint("https://api.tvmaze.com/search/people", &[("q", &actor)]);
            let result = load(&address, c).await;
            if result.is_null() {
                break;
            }
            if let Some(image) = facts::portrait(&result, &actor) {
                extra.credits.insert(actor, image);
            }
        }
    }
    extra.searched = true;
    (info, extra)
}
impl App {
    pub fn reset_public(&mut self) {
        cancel(&mut self.lookup_task);
        for (i, _) in self.details.drain() {
            let Some(item) = self.list.items.get(i) else {
                continue;
            };
            {
                self.terms[i] = fold(&format!(
                    "{} {} {}",
                    item.title, item.group, item.description
                ));
            }
        }
        self.extras.clear();
    }
    pub fn discover(&mut self, i: usize) {
        if self.demo()
            || !self.admin()
            || self.selected != Some(i)
            || self.extras.get(&i).is_some_and(|x| x.searched)
        {
            return;
        }
        let p = self.pref();
        let row = self.details.get(&i);
        let has_stream = row
            .and_then(|m| m.trailer.as_deref())
            .and_then(discovery::route)
            .is_some_and(|r| matches!(r, Route::Stream(_)));
        if !p.online_facts && (!p.online_clips || has_stream) {
            return;
        }
        let mut film = Film {
            series: self.list.items[i].kind == Kind::Series,
            tmdb: self
                .correction(i)
                .and_then(|row| row.tmdb.as_ref()?.parse::<u64>().ok())
                .or_else(|| row?.tmdb_id),
            year: row.and_then(|r| year(&r.release_date)),
            ..Default::default()
        };
        film.add(self.title(i));
        if film.names.is_empty() {
            return;
        }
        if let Some(r) = row {
            film.add(&r.original_title)
        }
        // Release date and explicit title years override the catalogue year.
        film.year = film.year.or(self.list.items[i].year);
        let actors = if p.logos {
            row.map(|r| facts::people(&r.cast).map(String::from).take(6).collect())
                .unwrap_or_default()
        } else {
            vec![]
        };
        let inquiry = Inquiry {
            film,
            language: self.language().to_owned(),
            facts: p.online_facts,
            trailers: p.online_clips,
            key: self.tmdb_session.clone(),
            need_plot: self.list.items[i].description.is_empty()
                && row.is_none_or(|r| r.description.is_empty()),
            actors,
        };
        let extra = self.extras.get(&i).cloned().unwrap_or_default();
        cancel(&mut self.lookup_task);
        let token = ctrl();
        self.lookup_task = Some(token.clone());
        spawn_local(async move {
            let (data, extra) = lookup(inquiry, &token, extra).await;
            update(|a| {
                if a.lookup_task.as_ref() != Some(&token) || a.selected != Some(i) {
                    return;
                }
                a.lookup_task = None;
                let mut merged = a.details.remove(&i).unwrap_or_default();
                if merged.description.is_empty() {
                    merged.description.clone_from(&a.list.items[i].description)
                }
                facts::merge(&mut merged, data);
                a.set_details(i, merged);
                facts::enrich_episodes(&mut a.episodes, &extra);
                a.extras.insert(i, extra);
                if shown("detail-dialog") && !shown("modal") && !shown("clip-dialog") {
                    let focus = doc().active_element().map(|el| el.id());
                    a.draw_detail();
                    if let Some(el) = focus.and_then(|id| doc().get_element_by_id(&id)) {
                        let _ = el.unchecked_into::<HtmlElement>().focus();
                    }
                }
            });
        });
    }
}
