//! Browser transport for dock-core. All URLs are produced by the shared core.
use crate::{status, window};
use dock_core::{
    channel_guide_with, episodes_with, load_with, movie_info_with, parse_xmltv_language, Catalog,
    Guide, Item, Kind, MovieInfo, Programme, Source,
};
use js_sys::{Reflect, Uint8Array};
use std::collections::BTreeMap;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    AbortController, ReadableStreamDefaultReader, RequestCache, RequestCredentials, RequestInit,
    RequestRedirect, Response,
};

pub const MAX_LIST: usize = 48 * 1024 * 1024;
const MAX_DETAIL: usize = 4 * 1024 * 1024;
const LIMIT: &str = "La réponse dépasse la limite de taille.";
const INVALID: &str = "Adresse HTTP(S) invalide.";
const OFFLINE: &str =
    "Source inaccessible. Vérifiez le réseau, CORS ou l’adresse finale après redirection.";
type Reply = Result<(String, Vec<u8>), String>;

pub fn remote(s: &str) -> bool {
    if s.len() > 32768 || s.chars().any(char::is_control) {
        return false;
    }
    url::Url::parse(s).is_ok_and(|u| {
        matches!(u.scheme(), "http" | "https")
            && u.has_host()
            && u.username().is_empty()
            && u.password().is_none()
    })
}
pub fn source(raw: &str, user: &str, password: &str, xtream: bool) -> Result<Source, String> {
    let parsed = Source::parse(raw)?;
    if !xtream {
        let url = if let Source::Playlist(url) = parsed {
            url
        } else {
            raw.trim().to_owned()
        };
        if !remote(&url) {
            return Err(INVALID.into());
        }
        return Ok(Source::Playlist(url));
    }
    if matches!(parsed, Source::Xtream { .. }) && user.is_empty() && password.is_empty() {
        return Ok(parsed);
    }
    let Source::Playlist(server) = parsed else {
        return Err("Utilisez un lien complet seul ou un serveur avec ses identifiants.".into());
    };
    if !remote(&server) || user.trim().is_empty() || password.is_empty() {
        return Err("Indiquez le serveur, l’identifiant et le mot de passe.".into());
    }
    Ok(Source::Xtream {
        server: server.trim_end_matches('/').to_owned(),
        username: user.trim().to_owned(),
        password: password.to_owned(),
    })
}
struct Deadline {
    id: i32,
    outer: web_sys::AbortSignal,
    handler: Closure<dyn Fn()>,
}
impl Deadline {
    fn new(
        timeout: i32,
        outer: &AbortController,
        task: impl Fn() + 'static,
    ) -> Result<Self, String> {
        let handler = Closure::<dyn Fn()>::new(task);
        let id = window()
            .set_timeout_with_callback_and_timeout_and_arguments_0(
                handler.as_ref().unchecked_ref(),
                timeout,
            )
            .map_err(|_| OFFLINE)?;
        let timer = Self {
            id,
            outer: outer.signal(),
            handler,
        };
        timer
            .outer
            .add_event_listener_with_callback("abort", timer.handler.as_ref().unchecked_ref())
            .map_err(|_| OFFLINE)?;
        Ok(timer)
    }
}
impl Drop for Deadline {
    fn drop(&mut self) {
        let _ = self
            .outer
            .remove_event_listener_with_callback("abort", self.handler.as_ref().unchecked_ref());
        window().clear_timeout_with_handle(self.id)
    }
}

async fn fetch(url: &str, max: usize, outer: &AbortController) -> Reply {
    if !remote(url) {
        return Err(INVALID.into());
    }
    if outer.signal().aborted() {
        return Err("Chargement annulé.".into());
    }
    let options = RequestInit::new();
    options.set_cache(RequestCache::NoStore);
    options.set_referrer("");
    options.set_credentials(RequestCredentials::Omit);
    options.set_redirect(RequestRedirect::Error);
    // A provider timeout affects one request only. User cancellation still
    // aborts every pending channel on the page, including any fallback calls.
    let ctrl = AbortController::new().map_err(|_| OFFLINE)?;
    let signal = ctrl.signal();
    options.set_signal(Some(&signal));
    let _deadline = Deadline::new(
        if max <= MAX_DETAIL { 18000 } else { 90000 },
        outer,
        move || ctrl.abort(),
    )?;
    let response = JsFuture::from(window().fetch_with_str_and_init(url, &options))
        .await
        .map_err(|_| {
            if signal.aborted() {
                "Délai dépassé ou requête annulée."
            } else {
                OFFLINE
            }
        })?
        .dyn_into::<Response>()
        .map_err(|_| OFFLINE)?;
    if !response.ok() || response.status() == 206 {
        return Err(format!(
            "{} {}.",
            crate::tr("Le serveur a répondu HTTP"),
            response.status()
        ));
    }
    if response
        .headers()
        .get("content-length")
        .ok()
        .flatten()
        .and_then(|s| s.parse::<usize>().ok())
        .is_some_and(|len| len > max)
    {
        return Err(LIMIT.into());
    }
    let reader = response
        .body()
        .ok_or(OFFLINE)?
        .get_reader()
        .dyn_into::<ReadableStreamDefaultReader>()
        .map_err(|_| OFFLINE)?;
    let mut bytes = Vec::new();
    loop {
        let r = JsFuture::from(reader.read()).await.map_err(|_| OFFLINE)?;
        if Reflect::get(&r, &"done".into())
            .ok()
            .and_then(|v| v.as_bool())
            .unwrap_or_default()
        {
            break;
        }
        let data = Reflect::get(&r, &"value".into())
            .map_err(|_| OFFLINE)?
            .dyn_into::<Uint8Array>()
            .map_err(|_| OFFLINE)?;
        let start = bytes.len();
        if data.length() as usize > max - start {
            let _ = reader.cancel();
            return Err(LIMIT.into());
        }
        bytes.resize(start + data.length() as usize, 0);
        data.copy_to(&mut bytes[start..]);
    }
    Ok((response.url(), bytes))
}
pub async fn file(file: web_sys::File, limit: usize) -> Result<Vec<u8>, String> {
    if file.size() > limit as f64 {
        return Err(LIMIT.into());
    }
    let b = JsFuture::from(file.array_buffer())
        .await
        .map_err(|_| "Fichier illisible.")?;
    Ok(Uint8Array::new(&b).to_vec())
}

/// Core parsers have a synchronous transport argument. First collect their request
/// addresses, then supply the bounded responses exactly once, without network I/O in the parser.
fn addresses<T>(
    run: impl FnOnce(&mut dyn FnMut(&str) -> Reply) -> Result<T, String>,
) -> Result<Vec<String>, String> {
    let mut urls = Vec::new();
    let result = run(&mut |url| {
        urls.push(url.to_owned());
        Err("Requête à préparer.".into())
    });
    if urls.is_empty() {
        return Err(result
            .err()
            .unwrap_or_else(|| "Aucune requête disponible.".into()));
    }
    Ok(urls)
}
pub fn parts(source: &Source, account: &[u8]) -> Result<Vec<String>, String> {
    let mut parts = Vec::new();
    let mut first = true;
    let result = load_with(source, |url| {
        if first {
            first = false;
            return Ok((url.into(), account.to_vec()));
        }
        parts.push(url.to_owned());
        Err("Section différée.".into())
    });
    if parts.is_empty() {
        return Err(result.err().unwrap_or_else(|| "Catalogue vide.".into()));
    }
    Ok(parts)
}

const SECTIONS: [Kind; 3] = [Kind::Live, Kind::Movie, Kind::Series];

#[derive(Default)]
pub struct Sections {
    failed: [bool; 3],
    large: [bool; 3],
}
impl Sections {
    fn record(&mut self, i: usize, reply: &Reply) {
        let n = i / 2;
        match reply {
            // Validate small responses, which include [] and error envelopes.
            // Avoid parsing large catalogues twice. If a large stream array
            // produces no usable items it must not replace a cached section.
            Ok((_, body)) if i % 2 == 1 && body.len() > 65536 => self.large[n] = true,
            Ok((_, body)) => self.failed[n] |= !dock_core::valid_xtream_rows(body),
            Err(_) => self.failed[n] = true,
        }
    }
    fn finish(&mut self, catalog: &Catalog) {
        for (n, kind) in SECTIONS.into_iter().enumerate() {
            if self.large[n] && !catalog.items.iter().any(|it| it.kind == kind) {
                self.failed[n] = true;
            }
        }
    }
    pub fn partial(&self) -> bool {
        self.failed.contains(&true)
    }
    pub fn retain_missing(&self, fresh: &mut Catalog, before: &Catalog) {
        if !self.partial() {
            return;
        }
        let mut rows = std::mem::take(&mut fresh.items).into_iter().peekable();
        for (n, kind) in SECTIONS.into_iter().enumerate() {
            let previous = before.items.iter().filter(|it| it.kind == kind);
            let reuse = self.failed[n] && previous.clone().next().is_some();
            if reuse {
                fresh.items.extend(previous.cloned());
            }
            while let Some(row) = rows.next_if(|it| it.kind == kind) {
                if !reuse {
                    fresh.items.push(row);
                }
            }
        }
        fresh.items.extend(rows);
    }
}
fn retry_categories(reply: &Reply) -> bool {
    match reply {
        Ok((_, body)) => !dock_core::valid_xtream_rows(body),
        Err(error) => !["HTTP 521", "HTTP 429"]
            .iter()
            .any(|code| error.contains(code)),
    }
}

pub async fn catalogue(
    source: &Source,
    ctrl: &AbortController,
) -> Result<(Catalog, Sections), String> {
    if let Some(catalog) = dock_core::media::network_video(source) {
        return Ok((catalog, Sections::default()));
    }
    let root = addresses(|get| load_with(source, get))?.remove(0);
    let limit = if matches!(source, Source::Xtream { .. }) {
        MAX_DETAIL
    } else {
        MAX_LIST
    };
    let answer = fetch(&root, limit, ctrl).await?;
    let mut replies = BTreeMap::new();
    let mut sections = Sections::default();
    if matches!(source, Source::Xtream { .. }) {
        let urls = parts(source, &answer.1)?;
        let mut total = answer.1.len();
        for (i, url) in urls.into_iter().enumerate() {
            if ctrl.signal().aborted() {
                return Err("Chargement annulé.".into());
            }
            status(
                [
                    "Télévision · Catégories…",
                    "Télévision · Chaînes…",
                    "Films · Catégories…",
                    "Films · Catalogue…",
                    "Séries · Catégories…",
                    "Séries · Catalogue…",
                ]
                .get(i)
                .unwrap_or(&"Chargement…"),
            );
            let mut reply = fetch(&url, MAX_LIST, ctrl).await;
            // Keep the original single 500 ms retry for failed country and
            // category lists. Do not retry if the provider asks us to wait.
            let retry = i % 2 == 0 && !ctrl.signal().aborted() && retry_categories(&reply);
            if retry {
                let (done, wait) = futures_channel::oneshot::channel();
                crate::events::defer(
                    move || {
                        let _ = done.send(());
                    },
                    500,
                );
                let _ = wait.await;
                reply = fetch(&url, MAX_LIST, ctrl).await;
            }
            if let Ok((_, body)) = &reply {
                total += body.len();
                if total > 2 * MAX_LIST {
                    return Err(LIMIT.into());
                }
            }
            if retry || i % 2 == 1 || reply.is_err() {
                sections.record(i, &reply);
            }
            replies.insert(url, reply);
        }
    }
    replies.insert(root, Ok(answer));
    load_with(source, |url| {
        replies.remove(url).ok_or("Réponse manquante.")?
    })
    .map(|catalog| {
        sections.finish(&catalog);
        (catalog, sections)
    })
}
pub async fn public_json(address: &str, c: &AbortController) -> Option<serde_json::Value> {
    let u = url::Url::parse(address).ok()?;
    if u.scheme() != "https"
        || !matches!(
            u.host_str()?,
            "www.wikidata.org"
                | "fr.wikipedia.org"
                | "en.wikipedia.org"
                | "api.tvmaze.com"
                | "archive.org"
                | "itunes.apple.com"
                | "api.kinocheck.com"
                | "api.themoviedb.org"
                | "flux.estrasse.fr"
        )
    {
        return None;
    }
    serde_json::from_slice(&fetch(address, MAX_DETAIL, c).await.ok()?.1).ok()
}
pub async fn series(
    source: &Source,
    it: &Item,
    ctrl: &AbortController,
) -> Result<(Vec<Item>, MovieInfo, crate::facts::Extra), String> {
    if !it.url.is_empty() {
        return episodes_with(source, it, |_| Err(INVALID.into()))
            .map(|items| (items, MovieInfo::default(), Default::default()));
    }
    let url = addresses(|get| episodes_with(source, it, get))?.remove(0);
    let mut data = Some(fetch(&url, MAX_LIST, ctrl).await?);
    let (info, extra) = crate::facts::provider_sheet(&data.as_ref().unwrap().1);
    episodes_with(source, it, |_| data.take().ok_or(INVALID.into()))
        .map(|items| (items, info, extra))
}
pub async fn movie(
    source: &Source,
    it: &Item,
    ctrl: &AbortController,
) -> Result<(MovieInfo, crate::facts::Extra), String> {
    let url = addresses(|get| movie_info_with(source, it, get))?.remove(0);
    let mut data = Some(fetch(&url, MAX_DETAIL, ctrl).await?);
    let (supplement, extra) = crate::facts::provider_sheet(&data.as_ref().unwrap().1);
    let mut m = movie_info_with(source, it, |_| data.take().ok_or(INVALID.into()))?;
    if supplement.trailer.is_some() {
        m.trailer.clone_from(&supplement.trailer)
    }
    crate::facts::merge(&mut m, supplement);
    Ok((m, extra))
}
pub async fn epg(
    source: &Source,
    it: &Item,
    ctrl: &AbortController,
) -> Result<Vec<Programme>, String> {
    if it.kind != Kind::Live {
        return Ok(vec![]);
    }
    let urls = addresses(|get| channel_guide_with(source, it, get))?;
    let mut replies = BTreeMap::new();
    for url in urls {
        if ctrl.signal().aborted() {
            break;
        }
        let reply = fetch(&url, MAX_DETAIL, ctrl).await;
        replies.insert(url, reply);
        // Replay the full response only if the core actually asks for the
        // short guide. Keep the distinction between an empty guide, a 404
        // on the optional endpoint and a provider asking us to slow down.
        let mut missing = false;
        let guide = channel_guide_with(source, it, |address| {
            replies.get(address).cloned().unwrap_or_else(|| {
                missing = true;
                Err(INVALID.into())
            })
        });
        if !missing {
            return guide;
        }
    }
    Err("Guide de cette chaîne indisponible.".into())
}
pub async fn guide(url: &str, ctrl: &AbortController, english: bool) -> Result<Guide, String> {
    parse_xmltv_language(&fetch(url, MAX_LIST, ctrl).await?.1, english)
}

pub async fn tmdb(
    id: u64,
    series: bool,
    key: &str,
    lang: &str,
    ctrl: &AbortController,
) -> Result<MovieInfo, String> {
    if id == 0 || key.len() != 32 || !key.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("Saisissez une clé TMDB v3 et un identifiant valides.".into());
    }
    let family = if series { "tv" } else { "movie" };
    let url=format!("https://api.themoviedb.org/3/{family}/{id}?api_key={key}&language={lang}&append_to_response=videos,credits&include_video_language={lang},en,null");
    let data: serde_json::Value = serde_json::from_slice(&fetch(&url, MAX_DETAIL, ctrl).await?.1)
        .map_err(|_| "Fiche TMDB illisible.")?;
    let field = |key: &str| data[key].as_str().unwrap_or_default().to_owned();
    let cast = data["credits"]["cast"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v["name"].as_str())
        .take(10)
        .collect::<Vec<_>>()
        .join(", ");
    let director = data["credits"]["crew"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|r| r["job"] == "Director")
        .and_then(|r| r["name"].as_str())
        .unwrap_or_default()
        .to_owned();
    let genre = data["genres"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v["name"].as_str())
        .collect::<Vec<_>>()
        .join(" · ");
    let trailer = data["videos"]["results"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|v| {
            v["site"] == "YouTube"
                && (v["type"] == "Trailer" || v["type"] == "Teaser")
                && (v["iso_639_1"] == lang || v["iso_639_1"] == "en")
        })
        .filter_map(|v| v["key"].as_str())
        .find(|id| {
            id.len() == 11
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        })
        .map(|id| format!("https://www.youtube.com/watch?v={id}"));
    Ok(MovieInfo {
        director,
        cast,
        genre,
        tmdb_id: Some(id),
        trailer,
        description: field("overview"),
        original_title: field(if series {
            "original_name"
        } else {
            "original_title"
        }),
        release_date: field(if series {
            "first_air_date"
        } else {
            "release_date"
        }),
        rating: data["vote_average"].as_f64().map(|n| n as f32),
        ..Default::default()
    })
}

#[test]
fn refresh_keeps_unavailable_sections_but_accepts_valid_empty_ones() {
    let item = |kind, title: &str| Item {
        kind,
        title: title.into(),
        ..Default::default()
    };
    let previous = Catalog {
        items: vec![
            item(Kind::Live, "live"),
            item(Kind::Movie, "film"),
            item(Kind::Series, "old"),
        ],
        ..Default::default()
    };
    let mut fresh = Catalog {
        items: vec![item(Kind::Series, "series")],
        ..Default::default()
    };
    let mut sections = Sections::default();
    sections.record(1, &Ok((String::new(), b"[{".to_vec())));
    sections.record(3, &Ok((String::new(), b"[]".to_vec())));
    sections.record(5, &Ok((String::new(), br#"[{"name":"series"}]"#.to_vec())));
    assert!(sections.partial());
    sections.retain_missing(&mut fresh, &previous);
    assert_eq!(
        fresh
            .items
            .iter()
            .map(|it| it.title.as_str())
            .collect::<Vec<_>>(),
        ["live", "series"]
    );
    sections.record(4, &Err("HTTP 521".into()));
    sections.retain_missing(&mut fresh, &previous);
    assert_eq!(fresh.items[1].title, "old");
    assert!(!retry_categories(&Err("HTTP 521".into())));
    assert!(!retry_categories(&Err("HTTP 429".into())));
    assert!(retry_categories(&Err("HTTP 502".into())));
}
