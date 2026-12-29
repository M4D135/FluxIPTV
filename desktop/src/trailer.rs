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
        self.fallback = None;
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
            #[cfg(not(target_os = "macos"))]
            if let Some(link) = browser::Link::youtube(&id) {
                self.open_browser(link, _english);
            }
        }
    }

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

    fn search_link(
        item: &Item,
        metadata: Option<&MovieInfo>,
        desk: &desk::Desk,
    ) -> Option<browser::Link> {
        if desk.home.no_trailer_search
            || desk.person.child
            || !desk.person.permits(item)
            || item.id.starts_with("demo-")
        {
            return None;
        }
        browser::Link::search(item, metadata, desk.home.english)
    }

    /// The series rail owns its keyboard focus. A focused entry relays Enter
    /// here instead of starting the selected episode.
    pub(super) fn control(
        &mut self,
        ui: &mut Ui,
        desk: &mut desk::Desk,
        item: &Item,
        metadata: Option<&MovieInfo>,
        lib: &Library,
        series_focus: Option<bool>,
    ) -> Option<Item> {
        if !desk.person.permits(item) {
            return None;
        }
        let en = desk.home.english;
        let t = |fr: &'static str, eng: &'static str| if en { eng } else { fr };
        let playing = self.session.is_some();
        let route = self.route(metadata).filter(|route| {
            matches!(route, Route::Stream(_)) || youtube_allowed(desk.person.child)
        });
        let busy = self.lookup.is_some();
        let mut search = Self::search_link(item, metadata, desk);
        let enabled = playing || busy || route.is_some() || search.is_some();
        let label = if playing {
            t("Revoir la jaquette", "Back to cover")
        } else if busy {
            t("Annuler", "Cancel")
        } else if !cfg!(target_os = "macos") && matches!(&route, Some(Route::Youtube(_))) {
            t(
                "Voir la bande-annonce sur YouTube",
                "Watch trailer on YouTube",
            )
        } else if route.is_some() {
            t("Bande-annonce", "Trailer")
        } else if search.is_some() {
            t(
                "Chercher la bande-annonce sur YouTube",
                "Find trailer on YouTube",
            )
        } else {
            t("Pas de bande-annonce", "No trailer")
        };
        let size = ui.ctx().screen_rect().size();
        let scale = if item.kind == Kind::Series {
            (size.x / 1440.).min(size.y / 900.) * 0.75
        } else {
            chrome::unit(size)
        };
        // The film sheet names an unavailable trailer beside its disabled
        // icon. The series rail and narrow columns keep their fixed targets.
        let caption_width = if en {
            108.
        } else if cfg!(target_os = "macos") {
            220.
        } else {
            246.
        };
        let show_label = !enabled
            && item.kind == Kind::Movie
            && ui.available_width() >= (60. + caption_width + 60.) * scale;
        let icon = |ui: &mut Ui, art: &mut art::Art, symbol, hint: &str, active: bool, selected| {
            let sense = if active {
                egui::Sense::click()
            } else {
                egui::Sense::hover()
            };
            let caption = show_label && !active && symbol == 26;
            let width = if caption { 60. + caption_width } else { 48. };
            let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 65.) * scale, sense);
            let hot = active && (selected || response.hovered() || response.has_focus());
            let button = egui::Rect::from_min_size(rect.min, egui::vec2(48., 65.) * scale);
            chrome::detail_control(ui.painter(), art, symbol, button, Color::WHITE, hot, active);
            if caption {
                crate::type_line::Line {
                    size: 20. * scale,
                    weight: 0.3,
                    tracking: 0.,
                }
                .paint(
                    ui.painter(),
                    button.right_center() + egui::vec2(12. * scale, 0.),
                    egui::Align2::LEFT_CENTER,
                    hint,
                    Color::from_white_alpha(99),
                    caption_width * scale,
                );
            }
            response.on_hover_text(hint).clicked() && active
        };
        let has_direct = route.is_some();
        let activated = icon(
            ui,
            &mut desk.art,
            26,
            label,
            enabled,
            series_focus.is_some(),
        ) || enabled && series_focus == Some(true);
        if activated {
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
                        self.start(ui.ctx(), item, url, lib, desk.home.cache);
                        if item.kind == Kind::Series {
                            return self.session.as_ref().map(|s| s.item.clone());
                        }
                        if self.session.is_some() {
                            desk.sleeve.show_back();
                        }
                    }
                    Route::Youtube(id) => self.youtube(id, desk.person.child, en),
                }
            } else if let Some(link) = search.take() {
                self.open_browser(link, en);
            }
        }
        // A provider link can be syntactically valid but unavailable, including
        // a YouTube video whose owner disabled embedding. Always allow a retry
        // by title without passing the failed address to another application.
        if has_direct && !playing && !busy {
            if let Some(link) = search {
                if icon(
                    ui,
                    &mut desk.art,
                    4,
                    t(
                        "Chercher une autre bande-annonce sur YouTube",
                        "Find another trailer on YouTube",
                    ),
                    true,
                    false,
                ) {
                    self.open_browser(link, en);
                }
            }
        }
        if !desk.person.child
            && self.fallback.is_some()
            && icon(
                ui,
                &mut desk.art,
                16,
                t("Ouvrir dans le navigateur", "Open in browser"),
                true,
                false,
            )
        {
            if let Some(link) = self.fallback.take() {
                self.open_browser(link, en);
            }
        }
        if busy {
            ui.spinner();
        }
        None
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
                        self.fallback = None;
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
                self.fallback = browser::Link::after_error(&s.item.url, &self.extra);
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
        self.fallback = None;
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
                self.fallback = fallback;
            }
        }
    }
}

fn youtube_allowed(child: bool) -> bool {
    cfg!(target_os = "macos") || !child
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
    fn browser_search_respects_profiles_settings_and_demo_mode() {
        let mut d = Dock::default();
        let mut item = Item {
            id: "series-1".into(),
            title: "Lumière (2020)".into(),
            kind: Kind::Series,
            ..Default::default()
        };
        assert!(Trailer::search_link(&item, None, &d.desk).is_some());
        d.desk.home.no_trailer_search = true;
        assert!(Trailer::search_link(&item, None, &d.desk).is_none());
        d.desk.home.no_trailer_search = false;
        d.desk.person.child = true;
        d.desk.person.allowed.insert(item.id.clone());
        assert!(Trailer::search_link(&item, None, &d.desk).is_none());
        d.desk.person.child = false;
        d.desk.person.hidden.insert(item.id.clone());
        assert!(Trailer::search_link(&item, None, &d.desk).is_none());
        item.id = "demo-series".into();
        assert!(Trailer::search_link(&item, None, &d.desk).is_none());
    }

    #[test]
    fn movie_and_loaded_series_open_a_search_only_after_a_click() {
        for kind in [Kind::Movie, Kind::Series] {
            let ctx = Context::default();
            let mut d = Dock::default();
            d.desk.home.hide_artwork = true;
            d.catalog.items.push(Item {
                id: "title-1".into(),
                title: "Lumière (2020)".into(),
                kind,
                ..Default::default()
            });
            d.selected = Some(0);
            if kind == Kind::Series {
                d.episodes.push(Item {
                    id: "episode-1".into(),
                    title: "Premier épisode".into(),
                    kind: Kind::Episode,
                    group: "Lumière · Saison 1".into(),
                    ..Default::default()
                });
            }
            let texture = d.desk.art.symbol(&ctx, 26).unwrap().0;
            let mut frame = |events| {
                ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1440., 900.),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            if kind == Kind::Series {
                                d.series_page(ui, 0);
                            } else {
                                let clip = d.trailer.control(
                                    ui,
                                    &mut d.desk,
                                    &d.catalog.items[0],
                                    None,
                                    &d.lib,
                                    None,
                                );
                                assert!(clip.is_none());
                            }
                        });
                    },
                )
            };
            frame(vec![]);
            let pos = frame(vec![])
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Mesh(mesh) if mesh.texture_id == texture => {
                        Some(mesh.calc_bounds().center())
                    }
                    _ => None,
                })
                .expect("visible trailer action");
            assert!(browser::take_opened().is_empty());
            let click = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            frame(vec![egui::Event::PointerMoved(pos), click(true)]);
            frame(vec![click(false)]);
            let opened = browser::take_opened();
            assert_eq!(opened.len(), 1);
            let url = url::Url::parse(&opened[0]).unwrap();
            let query = url.query_pairs().next().unwrap().1;
            assert!(query.contains(if kind == Kind::Series {
                "Lumière 2020 série"
            } else {
                "Lumière 2020 film"
            }));
            assert!(!query.contains("épisode"));
            assert!(d.session.is_none() && d.trailer.lookup.is_none());
        }
    }

    #[test]
    fn provider_video_and_fallback_stay_separate_on_small_screens() {
        for (width, height) in [(320., 568.), (640., 360.), (1024., 576.)] {
            for kind in [Kind::Movie, Kind::Series] {
                for english in [false, true] {
                    let ctx = Context::default();
                    let mut d = Dock::default();
                    d.desk.home.hide_artwork = true;
                    d.desk.home.english = english;
                    d.catalog.items.push(Item {
                        id: "title-1".into(),
                        title: "Lumière (2020)".into(),
                        kind,
                        ..Default::default()
                    });
                    d.selected = Some(0);
                    d.metadata = Some(MovieInfo {
                        trailer: Some("https://youtu.be/abc123DEF_0?t=4".into()),
                        ..Default::default()
                    });
                    if kind == Kind::Series {
                        d.episodes.push(Item {
                            id: "episode-1".into(),
                            kind: Kind::Episode,
                            group: "Lumière · Saison 1".into(),
                            ..Default::default()
                        });
                    }
                    let screen =
                        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
                    let icons = [26, 4].map(|n| d.desk.art.symbol(&ctx, n).unwrap().0);
                    let mut frame = |events| {
                        ctx.run(
                            egui::RawInput {
                                screen_rect: Some(screen),
                                events,
                                ..Default::default()
                            },
                            |ctx| {
                                egui::CentralPanel::default().show(ctx, |ui| {
                                    if kind == Kind::Series {
                                        d.series_page(ui, 0);
                                    } else {
                                        ui.set_width(width * 0.355);
                                        ui.horizontal_wrapped(|ui| {
                                            assert!(d
                                                .trailer
                                                .control(
                                                    ui,
                                                    &mut d.desk,
                                                    &d.catalog.items[0],
                                                    d.metadata.as_ref(),
                                                    &d.lib,
                                                    None,
                                                )
                                                .is_none());
                                        });
                                    }
                                });
                            },
                        )
                    };
                    frame(vec![]);
                    let output = frame(vec![]);
                    let [primary, alternate] = icons.map(|id| {
                        output
                            .shapes
                            .iter()
                            .find_map(|s| match &s.shape {
                                egui::Shape::Mesh(mesh) if mesh.texture_id == id => {
                                    let bounds = mesh.calc_bounds();
                                    assert!(
                                        screen.contains_rect(bounds)
                                            && s.clip_rect.contains_rect(bounds)
                                    );
                                    Some(bounds)
                                }
                                _ => None,
                            })
                            .expect("trailer action visible")
                    });
                    assert!(!primary.intersects(alternate));
                    assert!(browser::take_opened().is_empty());
                    for target in [alternate, primary] {
                        let pos = target.center();
                        let click = |pressed| egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: Default::default(),
                        };
                        frame(vec![egui::Event::PointerMoved(pos), click(true)]);
                        frame(vec![click(false)]);
                        let opened = browser::take_opened();
                        if target == alternate {
                            assert_eq!(opened.len(), 1);
                            assert!(opened[0]
                                .starts_with("https://www.youtube.com/results?search_query="));
                        } else if cfg!(target_os = "macos") {
                            assert!(opened.is_empty());
                        } else {
                            assert_eq!(opened, ["https://www.youtube.com/watch?v=abc123DEF_0"]);
                        }
                    }
                    #[cfg(target_os = "macos")]
                    assert_eq!(d.trailer.requested.as_deref(), Some("abc123DEF_0"));
                    assert!(d.session.is_none());
                }
            }
        }
    }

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
        #[cfg(not(target_os = "macos"))]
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
