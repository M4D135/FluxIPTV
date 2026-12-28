//! A lookup belongs to one open sheet. Dismissing it prevents further
//! requests and discards late answers without touching a different title.
use super::*;
use dock_core::{
    discovery::{Film, Route},
    enrichment as facts,
};
use std::io::Read;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
#[cfg(any(windows, test))]
mod browser;
#[cfg(target_os = "macos")]
mod embed;
mod online;

#[derive(Default)]
pub struct Trailer {
    lookup: Pending<online::ResultSet>,
    #[cfg(target_os = "macos")]
    surface: Option<embed::Surface>,
    #[cfg(target_os = "macos")]
    opened: Option<Instant>,
    #[cfg(target_os = "macos")]
    requested: Option<String>,
    #[cfg(windows)]
    fallback: Option<browser::Link>,
    cancel: Arc<AtomicBool>,
    pub message: String,
    pub stream: Option<String>,
    pub session: Option<Session>,
    pub extra: facts::Extra,
}
impl Drop for Trailer {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release);
    }
}
impl Trailer {
    fn cancel_search(&mut self) {
        self.cancel.store(true, Ordering::Release);
        self.lookup = None;
    }
    fn start_search(
        &mut self,
        ctx: &Context,
        item: &Item,
        metadata: Option<&MovieInfo>,
        home: &personal::Home,
        clips: bool,
    ) {
        self.cancel_search();
        #[cfg(windows)]
        {
            self.fallback = None;
        }
        let query = lookup_query(item, metadata, home.english, clips, home.tmdb);
        self.cancel = Arc::default();
        let stop = self.cancel.clone();
        self.message.clear();
        self.lookup = Some(task(ctx, move || online::run(query, stop)));
    }
    pub fn route(&self, info: Option<&MovieInfo>) -> Option<Route> {
        self.stream
            .clone()
            .map(Route::Stream)
            .or_else(|| {
                info.and_then(|m| m.trailer.as_deref())
                    .and_then(dock_core::discovery::route)
                    .filter(supported)
            })
            .or_else(|| {
                self.extra
                    .clips
                    .iter()
                    .map(|c| &c.route)
                    .find(|r| supported(r))
                    .cloned()
            })
    }
    fn youtube(&mut self, id: String, child: bool, _english: bool) {
        if youtube_allowed(child) && dock_core::discovery::video_id(&id) {
            self.message.clear();
            #[cfg(target_os = "macos")]
            {
                self.requested = Some(id);
            }
            #[cfg(windows)]
            if let Some(link) = browser::Link::youtube(&id) {
                self.open_browser(link, _english);
            }
        }
    }

    #[cfg(windows)]
    fn open_browser(&mut self, link: browser::Link, english: bool) {
        if link.open() {
            self.session = None;
            self.fallback = None;
            self.message.clear();
        } else {
            self.fallback = Some(link);
            self.message = if english {
                "Could not open the default browser."
            } else {
                "Impossible d’ouvrir le navigateur par défaut."
            }
            .into();
        }
    }

    pub fn control(
        &mut self,
        ui: &mut Ui,
        desk: &mut desk::Desk,
        item: &Item,
        metadata: Option<&MovieInfo>,
        lib: &Library,
        loading: bool,
    ) {
        let en = desk.home.english;
        let t = |fr: &'static str, eng: &'static str| if en { eng } else { fr };
        let playing = self.session.is_some();
        let route = self.route(metadata).filter(|route| {
            matches!(route, Route::Stream(_)) || youtube_allowed(desk.person.child)
        });
        let busy = self.lookup.is_some();
        let search =
            !desk.home.no_trailer_search && !desk.person.child && !item.id.starts_with("demo-");
        let enabled = playing || route.is_some() || search && !loading;
        let label = if playing {
            t("Revoir la jaquette", "Back to cover")
        } else if busy {
            t("Annuler", "Cancel")
        } else if cfg!(windows) && matches!(&route, Some(Route::Youtube(_))) {
            t(
                "Voir la bande-annonce sur YouTube",
                "Watch trailer on YouTube",
            )
        } else if route.is_some() {
            t("Bande-annonce", "Trailer")
        } else if enabled {
            t("Chercher une bande-annonce", "Find a trailer")
        } else {
            t("Pas de bande-annonce", "No trailer")
        };
        if chrome::detail_key(ui, &mut desk.art, 26, label, Color::WHITE, enabled) {
            if playing {
                self.session = None;
                if desk.sleeve.back() {
                    desk.sleeve.flip()
                }
            } else if busy {
                self.cancel_search()
            } else if let Some(r) = route {
                match r {
                    Route::Stream(url) => {
                        desk.sleeve.show_back();
                        self.start(ui.ctx(), item, url, lib, desk.home.cache)
                    }
                    Route::Youtube(id) => self.youtube(id, desk.person.child, en),
                }
            } else {
                self.start_search(ui.ctx(), item, metadata, &desk.home, true)
            }
        }
        #[cfg(windows)]
        if !desk.person.child
            && self.fallback.is_some()
            && ui
                .button(t("Ouvrir dans le navigateur", "Open in browser"))
                .clicked()
        {
            if let Some(link) = self.fallback.take() {
                self.open_browser(link, en);
            }
        }
        if busy {
            ui.spinner();
        } else if !enabled && !loading {
            ui.label(
                RichText::new(label)
                    .font(chrome::bold(
                        21. * chrome::unit(ui.ctx().screen_rect().size()),
                    ))
                    .color(Color::WHITE.gamma_multiply(0.43)),
            );
        }
    }
    pub fn choices(
        &mut self,
        ui: &mut Ui,
        item: &Item,
        metadata: Option<&MovieInfo>,
        home: &personal::Home,
        child: bool,
    ) {
        if child || item.id.starts_with("demo-") {
            return;
        }
        let t = |fr: &'static str, en: &'static str| if home.english { en } else { fr };
        if self.lookup.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                if ui.button(t("Annuler", "Cancel")).clicked() {
                    self.cancel_search();
                }
            });
        } else {
            ui.horizontal_wrapped(|ui|{
                if ui.button(t("Compléter la fiche","Find details")).on_hover_text(t("Rechercher le titre et les interprètes sur Wikidata, Wikipédia, TVmaze et TMDB si configuré.","Look up this title and cast on Wikidata, Wikipedia, TVmaze and TMDB if configured.")).clicked(){
                    self.start_search(ui.ctx(),item,metadata,home,false);
                }
                if !home.no_trailer_search && self.extra.clips.is_empty() && ui.button(t("Chercher une bande-annonce","Find a trailer")).on_hover_text(t("Recherche par titre et année sur Wikidata, KinoCheck, iTunes, Internet Archive et TMDB si configuré.","Search by title and year on Wikidata, KinoCheck, iTunes, Internet Archive and TMDB if configured.")).clicked(){
                    self.start_search(ui.ctx(),item,metadata,home,true);
                }
            });
        }
        let mut youtube = None;
        if let Some(Route::Youtube(id)) = metadata
            .and_then(|m| m.trailer.as_deref())
            .and_then(dock_core::discovery::route)
        {
            if youtube_allowed(child)
                && ui
                    .button(t("Bande-annonce du fournisseur", "Provider trailer"))
                    .clicked()
            {
                youtube = Some(id);
            }
        }
        for clip in &self.extra.clips {
            let name = format!(
                "{} · {}",
                clip.source,
                if clip.speech.spoken.is_empty() {
                    "VO"
                } else {
                    &clip.speech.spoken
                }
            );
            match &clip.route {
                Route::Youtube(id) => {
                    if youtube_allowed(child) && ui.button(name).clicked() {
                        youtube = Some(id.clone());
                    }
                }
                Route::Stream(url) => {
                    if ui
                        .selectable_label(self.stream.as_ref() == Some(url), name)
                        .clicked()
                        && self.stream.as_ref() != Some(url)
                    {
                        self.session = None;
                        #[cfg(windows)]
                        {
                            self.fallback = None;
                        }
                        self.stream = Some(url.clone());
                    }
                }
            }
        }
        if let Some(id) = youtube {
            self.youtube(id, child, home.english);
        }
        if !self.message.is_empty() {
            ui.label(&self.message);
        }
    }
    pub fn poll(
        &mut self,
        ctx: &Context,
        library: &Library,
        info: &mut Option<MovieInfo>,
        episodes: &mut [Item],
        english: bool,
        provider_description: &str,
    ) {
        if let Some(result) = finished(&mut self.lookup) {
            match result {
                Ok(found) => {
                    let t = |fr: &str, en: &str| {
                        if english {
                            en.to_string()
                        } else {
                            fr.to_string()
                        }
                    };
                    let mut extra = found.extra;
                    extra.clips.retain(|c| supported(&c.route));
                    if !extra.clips.is_empty() {
                        self.stream = extra.clips.iter().find_map(|c| {
                            if let Route::Stream(s) = &c.route {
                                Some(s.clone())
                            } else {
                                None
                            }
                        });
                        self.extra.clips = extra.clips;
                        self.message.clear();
                    } else if !extra.source.is_empty()
                        || !extra.credits.is_empty()
                        || !extra.episodes.is_empty()
                    {
                        let current = info.get_or_insert_with(Default::default);
                        if current.description.is_empty() {
                            current.description = provider_description.to_owned();
                        }
                        facts::merge(current, found.info);
                        self.message = if extra.source.is_empty() {
                            t("Fiche complétée", "Details found")
                        } else {
                            format!("{} · {}", t("Fiche", "Details"), extra.source)
                        };
                        fill_episodes(episodes, &extra);
                        extra.clips = std::mem::take(&mut self.extra.clips);
                        self.extra = extra;
                    } else {
                        self.message = t(
                            "Aucun résultat certain pour ce titre.",
                            "No reliable match for this title.",
                        );
                    }
                }
                Err(e) => self.message = e,
            }
        }
        if let Some(s) = self.session.as_mut() {
            let ended = s.update(ctx, library);
            if s.error {
                #[cfg(windows)]
                {
                    self.fallback = browser::Link::after_error(&s.item.url, &self.extra);
                }
                self.message = if english {
                    "Could not play the trailer."
                } else {
                    "Impossible de lire la bande-annonce."
                }
                .into();
            }
            if ended || s.error {
                self.session = None;
            }
        }
    }
    pub fn start(&mut self, ctx: &Context, item: &Item, url: String, lib: &Library, cache: u32) {
        self.message.clear();
        #[cfg(windows)]
        {
            self.fallback = None;
        }
        #[cfg(windows)]
        let fallback = browser::Link::after_error(&url, &self.extra);
        let clip = Item {
            id: format!("trailer-{}", item.id),
            title: format!("Bande-annonce · {}", item.title),
            url,
            kind: Kind::Movie,
            ..Default::default()
        };
        match Session::new(ctx, clip, lib, 0, cache) {
            Ok(session) => self.session = Some(session),
            Err(e) => {
                self.message = e;
                #[cfg(windows)]
                {
                    self.fallback = fallback;
                }
            }
        }
    }
}

fn youtube_allowed(child: bool) -> bool {
    cfg!(target_os = "macos") || cfg!(windows) && !child
}

fn supported(route: &Route) -> bool {
    match route {
        Route::Stream(_) => true,
        Route::Youtube(id) => youtube_allowed(false) && dock_core::discovery::video_id(id),
    }
}
pub(super) fn fill_episodes(items: &mut [Item], extra: &facts::Extra) {
    for item in items {
        let season = item
            .group
            .rsplit_once(" · Saison ")
            .and_then(|(_, s)| s.parse::<u32>().ok())
            .unwrap_or(1);
        let episode = item
            .title
            .strip_prefix("Épisode ")
            .or_else(|| item.title.strip_prefix('E'))
            .and_then(|s| s.split_whitespace().next()?.parse().ok());
        if let Some(row) = episode.and_then(|n| extra.episodes.get(&(season, n))) {
            if !row.name.is_empty() && item.title.starts_with("Épisode ") {
                item.title = format!("E{} · {}", episode.unwrap_or_default(), row.name);
            }
            if item.description.is_empty() {
                item.description.clone_from(&row.summary);
            }
            if item.logo.is_empty() {
                item.logo.clone_from(&row.image);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn direct_video_keeps_priority_over_an_external_trailer() {
        let mut trailer = Trailer::default();
        trailer.stream = Some("https://media.invalid/trailer.mp4".into());
        let info = MovieInfo {
            trailer: Some("https://youtu.be/abc123DEF_0".into()),
            ..Default::default()
        };
        assert_eq!(
            trailer.route(Some(&info)),
            Some(Route::Stream("https://media.invalid/trailer.mp4".into()))
        );
        assert!(trailer.session.is_none());
    }

    #[cfg(any(windows, target_os = "macos"))]
    #[test]
    fn provider_and_search_youtube_results_survive_until_the_user_clicks() {
        let mut trailer = Trailer::default();
        let clip = Route::Youtube("abc123DEF_0".into());
        let provider = MovieInfo {
            trailer: Some("https://youtu.be/abc123DEF_0?t=4".into()),
            ..Default::default()
        };
        assert_eq!(trailer.route(Some(&provider)), Some(clip.clone()));
        let mut found = online::ResultSet::default();
        for route in [Route::Youtube("malformed".into()), clip.clone()] {
            found.extra.clips.push(dock_core::discovery::Clip {
                source: "TMDB",
                speech: Default::default(),
                route,
            });
        }
        let (send, receive) = channel();
        assert!(send.send(Ok(found)).is_ok());
        trailer.lookup = Some(receive);
        trailer.poll(
            &Context::default(),
            &Library::default(),
            &mut None,
            &mut [],
            false,
            "",
        );
        assert_eq!(trailer.route(None), Some(clip));
        assert_eq!(trailer.extra.clips.len(), 1);
        assert!(
            trailer.message.is_empty() && trailer.session.is_none() && trailer.stream.is_none()
        );
        #[cfg(windows)]
        assert!(!youtube_allowed(true));
    }

    #[test]
    fn delayed_answer_cannot_attach_to_next_movie() {
        let mut app = Dock::default();
        let (tx, rx) = channel();
        app.trailer.lookup = Some(rx);
        app.dismiss_details();
        assert!(tx.send(Ok(online::ResultSet::default())).is_err());
    }
    #[test]
    fn episode_facts_follow_season_and_number_without_overwriting_local_fields() {
        let mut items = [
            Item {
                group: "S · Saison 2".into(),
                title: "Épisode 3".into(),
                description: "Résumé local".into(),
                ..Default::default()
            },
            Item {
                group: "S · Saison 1".into(),
                title: "E3 · Autre".into(),
                ..Default::default()
            },
        ];
        let mut extra = facts::Extra::default();
        extra.episodes.insert(
            (2, 3),
            facts::Episode {
                name: "Voyage".into(),
                image: "Poster".into(),
                summary: "Résumé".into(),
            },
        );
        fill_episodes(&mut items, &extra);
        assert_eq!(items[0].title, "E3 · Voyage");
        assert_eq!(items[0].description, "Résumé local");
        assert_eq!(items[0].logo, "Poster");
        assert!(items[1].logo.is_empty());
    }
    #[test]
    fn trailer_must_match_movie_year_and_origin() {
        let mut f = Film::default();
        f.add("Soleil (2021)");
        let result = |year: u32, host: &str| serde_json::json!({"results":[{"kind":"feature-movie","trackName":"Soleil","releaseDate":format!("{year}-01-01"),"previewUrl":format!("https://{host}/a.mp4")}]});
        assert!(f.match_store(&result(2021, "video.apple.com")).is_some());
        assert!(f.match_store(&result(1980, "video.apple.com")).is_none());
        assert!(f
            .match_store(&result(2021, "video.apple.com.invalid"))
            .is_none());
    }
}

fn lookup_query(
    item: &Item,
    metadata: Option<&MovieInfo>,
    english: bool,
    clips: bool,
    tmdb: bool,
) -> online::Query {
    let mut film = Film {
        series: item.kind == Kind::Series,
        ..Default::default()
    };
    film.add(&item.title);
    let mut actors = vec![];
    if let Some(m) = metadata {
        film.add(&m.original_title);
        film.year = film.year.or_else(|| m.release_date.get(..4)?.parse().ok());
        film.tmdb = m.tmdb_id;
        actors = facts::people(&m.cast).take(6).map(String::from).collect();
    }
    film.year = film.year.or(item.year);
    online::Query {
        film,
        actors,
        lang: if english { "en" } else { "fr" },
        metadata: !clips,
        clips,
        tmdb,
    }
}

/// Explicit integration check with public titles, never the active catalogue,
/// user-provided keys, video URLs or the viewer's credentials.
pub(super) fn verify_public_metadata() -> Result<(), String> {
    let mut matched = Vec::new();
    for year in [2001, 2005] {
        let it = Item {
            title: "The Office".into(),
            year: Some(year),
            kind: Kind::Series,
            ..Default::default()
        };
        let mut q = lookup_query(&it, None, year == 2005, false, false);
        q.actors.push(
            if year == 2005 {
                "Steve Carell"
            } else {
                "Ricky Gervais"
            }
            .into(),
        );
        let reply = online::run(q, Arc::default())?;
        let episodes = &reply.extra.episodes;
        let has_summary = episodes.values().any(|e| !e.summary.is_empty());
        eprintln!(
            "Série {year} · {} épisodes illustrés · {} portraits · résumé d’épisode {} · fiche {}",
            episodes.len(),
            reply.extra.credits.len(),
            has_summary,
            !reply.info.description.is_empty()
        );
        if episodes.is_empty() || (year == 2001 && has_summary) {
            return Err("Vérification des épisodes incomplète.".into());
        }
        matched.push(
            episodes
                .values()
                .map(|e| e.image.clone())
                .collect::<std::collections::BTreeSet<_>>(),
        );
    }
    if !matched[0].is_disjoint(&matched[1]) {
        return Err("Épisodes confondus entre deux homonymes.".into());
    }
    eprintln!("PASS · deux séries homonymes distinctes");
    Ok(())
}

#[cfg(test)]
mod lookup_tests {
    use super::*;
    #[test]
    fn public_identity_disambiguates_year_without_exporting_a_source() {
        let mut it = Item {
            title: "The Office".into(),
            kind: Kind::Series,
            year: Some(2005),
            url: "https://private.invalid/path".into(),
            ..Default::default()
        };
        let query = lookup_query(&it, None, false, false, false);
        assert!(query.film.series && !query.tmdb && !query.clips);
        assert_eq!(query.film.names, ["The Office"]);
        let options = serde_json::json!([{"show":{"id":1,"name":"The Office","premiered":"2001-01-01"}},{"show":{"id":2,"name":"The Office","premiered":"2005-01-01"}}]);
        assert_eq!(query.film.match_tvmaze(&options), Some(2));
        it.year = None;
        assert_eq!(
            lookup_query(&it, None, true, false, false)
                .film
                .match_tvmaze(&options),
            None
        );
    }
}
