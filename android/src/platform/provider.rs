use super::*;
pub(super) const GUIDE_LOADING: &str = "Ouverture du guide TV et des replays…";
impl App {
    pub(super) fn restore(&mut self, env: &mut JNIEnv, slot: u8, refresh: bool) -> Result<()> {
        self.options = Default::default();
        let dir = self.dir.clone();
        let mut vm = env.get_java_vm()?;
        self.loading = if refresh {
            "Actualisation de la source…"
        } else {
            "Lecture du catalogue local…"
        };
        let member = self.house.current.clone();
        self.waiting = worker(move || {
            if refresh {
                let mut header = cache::header(&dir, slot, &mut vm)
                    .map_err(|_| "Source verrouillée. Ajoutez à nouveau son adresse.")?;
                header.saved = epoch();
                return Catalogue::fetch(header, slot, &dir, &mut vm, &member).map(Loaded::Catalog);
            }
            Catalogue::restore(&dir, slot, &mut vm, &member).map(Loaded::Catalog)
        });
        self.timer_mode();
        Ok(())
    }
    pub(super) fn add_source(&mut self, env: &mut JNIEnv, source: Source) -> Result<()> {
        if self.house.current.child {
            return Ok(());
        }
        let active = self.house.slot;
        let mut header = Header {
            source,
            guide: None,
            stale_guide: Some(false),
            mpeg: self.options.mpeg,
            volatile: self.options.volatile,
            saved: epoch(),
        };
        let dir = self.dir.clone();
        let mut vm = env.get_java_vm()?;
        let member = self.house.current.clone();
        self.loading = "Réception et indexation de la liste…";
        self.waiting = worker(move || {
            let slot = if header.volatile {
                0
            } else {
                cache::incoming(&dir, active, &mut header, &mut vm)?
            };
            Catalogue::fetch(header, slot, &dir, &mut vm, &member).map(Loaded::Catalog)
        });
        self.timer_mode();
        Ok(())
    }
    pub(super) fn submit(&mut self, env: &mut JNIEnv, raw: &str) -> Result<()> {
        if self.house.current.child {
            return Ok(());
        }
        let raw = raw.trim().trim_start_matches('\u{feff}');
        if raw.starts_with("#EXTM3U") && raw.len() <= 16 * 1024 * 1024 {
            return self.add_source(env, Source::Playlist(raw.into()));
        }
        match (raw.len() <= 32000)
            .then(|| Source::parse(raw).ok())
            .flatten()
        {
            Some(source) if !matches!(&source,Source::Playlist(s) if !remote(s)) => {
                self.add_source(env, source)
            }
            _ => {
                self.note =
                    "Entrez un lien HTTP(S), une liste M3U ou des identifiants Xtream.".into();
                Ok(())
            }
        }
    }
    pub(super) fn demo(&mut self) {
        if self.house.current.child {
            return;
        }
        self.options = Default::default();
        self.house.slot = None;
        self.source = None;
        self.clear_guide();
        self.guide_url = None;
        self.scope = "demo".into();
        self.selection = Default::default();
        self.browser = Browser::new(showroom(), false);
        self.parent = None;
        self.menu.clear();
        self.movie = None;
        self.refresh();
        self.save();
        self.home();
    }
    pub(super) fn remove(&mut self, slot: u8) {
        if self.house.current.child {
            return;
        }
        if std::fs::remove_file(cache::slot_file(&self.dir, slot)).is_err() {
            self.note = "Suppression impossible.".into();
            return;
        }
        cache::finish_restore(&self.dir, slot);
        self.house.names.remove(&slot);
        if self.house.slot == Some(slot) {
            self.house.slot = None;
            self.source = None;
            self.scope.clear();
            self.browser = Default::default();
            self.parent = None;
            self.movie = None;
            self.clear_guide();
            self.guide_url = None;
            self.selection = Default::default();
        }
        self.home();
        self.save();
        self.note = "Source et cache local retirés.".into();
    }
    pub(super) fn episodes(&mut self, item: Item) {
        if self.source.is_none() {
            self.accept(Browser::new(
                Catalog {
                    items: showroom_episodes(),
                    guide_url: None,
                },
                true,
            ));
            return;
        }
        let Some(source) = self.source.clone() else {
            return;
        };
        self.loading = "Recherche des saisons et des épisodes…";
        self.waiting = worker(move || {
            let items = network::episodes(&source, &item)
                .map_err(|_| "Les épisodes ne sont pas disponibles.")?;
            if items.is_empty() {
                return Err("Aucun épisode disponible.".into());
            }
            Ok(Loaded::Episodes(Browser::new(
                Catalog {
                    items,
                    guide_url: None,
                },
                true,
            )))
        });
        self.timer_mode();
    }
    pub(super) fn clear_guide(&mut self) {
        self.grid = None;
        self.guide = Default::default();
        self.guide_background = None;
        self.guide_pending_id.clear();
        self.guide_retry = Default::default();
    }
    fn guide_read(&self, channel: Item) -> Pending<Loaded> {
        let source = self.source.clone()?;
        let url = self
            .guide_url
            .as_ref()
            .or(self.root().catalog.guide_url.as_ref())
            .filter(|url| remote(url) && !self.guide.fresh_xml(epoch() as i64))
            .cloned();
        let english = crate::locale::english(self.house.current.settings.language);
        let manual = self.guide_url.is_some();
        let alternatives = crate::epg::alternatives(
            &source,
            &channel,
            &self.root().guide_stations,
            &self.house.current,
            &self.scope,
        );
        worker(move || {
            let client = if matches!(&*source, Source::Xtream { .. }) {
                network::Http::api(&source, 4 * 1024 * 1024).ok()
            } else {
                None
            };
            crate::epg::read(
                &source,
                &channel,
                &alternatives,
                crate::epg::Xml {
                    manual,
                    url: url.as_deref(),
                    english,
                },
                epoch() as i64,
                |url| client.as_ref().ok_or("Guide indisponible.")?.fetch(url),
                |url| {
                    network::Http::auxiliary(network::origin(&source), network::GUIDE)
                        .fetch(url)
                        .map(|(_, data)| data)
                },
            )
            .map(Loaded::Programme)
        })
    }
    pub(super) fn poll_programmes(&mut self) -> bool {
        let now = epoch() as i64;
        let mut redraw = false;
        if let Some(result) = take_finished(&mut self.guide_background) {
            match result {
                Ok(Loaded::Programme(data)) => {
                    if let Some(p) = self.play.as_mut().filter(|p| {
                        p.item.id == data.id && self.guide.rows(&p.item, now, false).is_none()
                    }) {
                        p.show_until = Instant::now() + Duration::from_secs(5);
                    }
                    self.guide_retry.succeeded(&data.id, Instant::now());
                    self.guide.remember(data, now);
                }
                Err(error) => {
                    let shared = crate::epg::throttled(&error)
                        || matches!(self.source.as_deref(), Some(Source::Playlist(_)));
                    self.guide_retry
                        .failed((!shared).then_some(&self.guide_pending_id), Instant::now());
                }
                _ => {}
            }
            redraw = self.grid.is_some();
            self.timer_mode();
        }
        let clock = Instant::now();
        if let Some(grid) = self.grid.as_mut() {
            if now.div_euclid(30) != self.guide_tick.div_euclid(30) {
                self.guide_tick = now;
                redraw = true;
                if now >= grid.days[1] {
                    grid.days = web::midnights(now);
                    grid.start = grid.start.max(grid.days[0]);
                    grid.failed.clear();
                }
            }
            if self.guide_background.is_none() {
                let complete = matches!(self.source.as_deref(), Some(Source::Playlist(_)))
                    && (self.guide.fresh_xml(now)
                        || self.guide_url.is_none() && self.browser.catalog.guide_url.is_none());
                for slot in grid.first()..grid.last() {
                    let unavailable = grid.item(&self.browser, slot).is_some_and(|it| {
                        self.guide_retry.blocked(&it.id, clock)
                            || complete && self.guide.rows(it, now, true).is_none()
                    });
                    redraw |= if unavailable {
                        grid.failed.insert(slot)
                    } else {
                        grid.failed.remove(&slot)
                    };
                }
            }
            // A cached single-channel sheet need not wait for another row.
            if let (Some(detail), Some(source)) = (grid.archive.as_mut(), self.source.as_deref()) {
                match detail.refresh(source, &self.guide, now, grid.failed.contains(&grid.slot)) {
                    Ok(changed) => redraw |= changed,
                    Err(message) => {
                        self.note = message.into();
                        grid.archive = None;
                        return true;
                    }
                }
            }
            if self.guide_background.is_none() {
                if let Some(slot) = grid.pending(&self.browser, &self.guide, now) {
                    if let Some(item) = grid.item(&self.browser, slot).cloned() {
                        self.guide_pending_id = item.id.clone();
                        self.guide_background = self.guide_read(item);
                    }
                }
            }
            return redraw;
        }
        let Some(p) = self
            .play
            .as_ref()
            .filter(|p| p.ready && !p.paused && p.item.kind == Kind::Live)
        else {
            return false;
        };
        if self.guide_background.is_some()
            || self.suspended
            || self.opening
            || self.guide_retry.blocked(&p.item.id, clock)
            || self.source.is_none()
            || self.guide_url.is_none()
                && self.root().catalog.guide_url.is_none()
                && !matches!(self.source.as_deref(), Some(Source::Xtream { .. }))
            || self.guide.rows(&p.item, now, true).is_some()
            || matches!(self.source.as_deref(), Some(Source::Playlist(_)))
                && self.guide.fresh_xml(now)
        {
            return false;
        }
        self.guide_pending_id = p.item.id.clone();
        self.guide_background = self.guide_read(p.item.clone());
        false
    }
    pub(super) fn show_guide(&mut self, channel: &Item, now: i64) -> bool {
        let Some(source) = self.source.as_deref() else {
            return false;
        };
        // While the provider is unavailable, the cached rows remain useful
        // for consultation. programmes() rechecks replay validity at "now".
        let fresh = !self.guide_retry.blocked(&channel.id, Instant::now());
        let Some(rows) = self.guide.rows(channel, now, fresh) else {
            return false;
        };
        let b = programmes(rows, source, channel, now);
        if b.matches.is_empty() {
            return false;
        }
        self.guide_tick = now;
        self.accept(b);
        self.timer_mode();
        true
    }
    pub(super) fn guide(&mut self) {
        let Some(channel) = self
            .browser
            .current()
            .filter(|c| c.kind == Kind::Live && !self.browser.episodes)
            .cloned()
        else {
            self.note = "Choisissez une chaîne du direct.".into();
            return;
        };
        if self.source.is_none() {
            self.note = "Cette liste ne fournit pas de guide.".into();
            return;
        }
        let now = epoch() as i64;
        if self.show_guide(&channel, now) {
            return;
        }
        if self.guide.rows(&channel, now, true).is_some()
            || matches!(self.source.as_deref(), Some(Source::Playlist(_)))
                && self.guide.fresh_xml(now)
        {
            self.note = "Aucun programme pour cette chaîne.".into();
            return;
        }
        if self.guide_retry.blocked(&channel.id, Instant::now()) {
            self.note = "Le fournisseur demande de patienter avant de rouvrir le guide.".into();
            return;
        }
        self.loading = GUIDE_LOADING;
        // Transfer an in-flight automatic fetch instead of issuing a second
        // full XMLTV download when Guide is pressed during playback.
        self.waiting = if (self.guide_pending_id == channel.id
            || matches!(self.source.as_deref(), Some(Source::Playlist(_))))
            && self.guide_background.is_some()
        {
            self.guide_background.take()
        } else {
            self.guide_read(channel)
        };
        self.timer_mode();
    }
    pub(super) fn details(&mut self, item: &Item) {
        let item = self
            .browser
            .preferred(&self.house.current, &self.scope)
            .unwrap_or(item);
        if item.kind != Kind::Movie
            || self.browser.episodes
            || !matches!(self.source.as_deref(), Some(Source::Xtream { .. }))
            || self.movie.as_ref().is_some_and(|(id, _)| id == &item.id)
        {
            if item.id == "demo-film-0" && self.source.is_none() {
                self.movie = Some((
                    item.id.clone(),
                    dock_core::MovieInfo {
                        director: "Alexandre Laurent".into(),
                        cast: "Camille Morel, Gabriel Martin, Louise Perrin".into(),
                        genre: "Aventure · Drame".into(),
                        release_date: "2011".into(),
                        ..Default::default()
                    },
                ));
            }
            self.push(Page::Item);
            return;
        }
        let Some(src) = self.source.clone() else {
            return;
        };
        let item = item.clone();
        self.loading = "Chargement de la fiche du film…";
        self.waiting = worker(move || {
            Ok(Loaded::Movie(
                item.id.clone(),
                network::Http::api(&src, 4 * 1024 * 1024)
                    .and_then(|http| dock_core::movie_info_with(&src, &item, |u| http.fetch(u)))
                    .unwrap_or_default(),
                None,
            ))
        });
        self.timer_mode();
    }
    pub(super) fn loaded(&mut self, _env: &mut JNIEnv, data: Loaded) -> Result<()> {
        match data {
            Loaded::Backup(v) => {
                if !self.house.current.child {
                    self.pending_backup = Some(v);
                    self.push(Page::Pair)
                }
            }
            Loaded::Written => self.note =
                "Sauvegarde écrite dans le fichier choisi. Vérifiez la synchronisation dans Drive."
                    .into(),
            Loaded::Folder(scan, preview) => {
                if !self.house.current.child {
                    if preview && matches!(self.menu.last().map(|m| m.page), Some(Page::Directory))
                    {
                        self.previous_scan = self.scan.take();
                    }
                    self.scan = Some(scan);
                    if matches!(self.menu.last().map(|m| m.page), Some(Page::Classify)) {
                        self.menu.pop();
                    }
                    self.push(if preview {
                        Page::Classify
                    } else {
                        Page::Directory
                    });
                }
            }
            Loaded::Catalog(Catalogue {
                header,
                browser,
                slot,
                draft,
                stored,
                scope: next,
                bar,
            }) => {
                let stored = stored && draft.is_none_or(|d| d.publish().is_ok());
                if !stored && !header.volatile && cache::slot_file(&self.dir, slot).exists() {
                    self.note = "Sauvegarde impossible. La liste précédente est conservée.".into();
                    return Ok(());
                }
                let same = next == self.scope;
                self.leave_details();
                let focus = if same {
                    self.browser.current().map(|x| x.id.clone())
                } else {
                    None
                };
                let filter = self.browser.filter;
                let query = std::mem::take(&mut self.browser.query);
                self.images.cancel();
                self.art.clear();
                self.art_order.clear();
                self.source = Some(std::sync::Arc::new(header.source));
                self.scope = next;
                self.clear_guide();
                self.guide_url = header.guide;
                let old_slot = self.house.slot;
                self.house.slot = stored.then_some(slot);
                self.layout = None;
                if stored {
                    let marker = self
                        .restoring
                        .take()
                        .unwrap_or_else(|| cache::RestoreMarker::manual(&self.dir, slot));
                    self.layout = Some((marker, FirstLayout::default()));
                }
                self.movie = None;
                self.menu.clear();
                self.browser = browser;
                if same {
                    self.browser.filter = filter;
                    self.browser.query = query;
                } else {
                    self.selection = Default::default();
                }
                if same {
                    self.refresh();
                }
                if let Some(id) = focus {
                    self.browser.selected = self
                        .browser
                        .matches
                        .iter()
                        .position(|&i| self.browser.catalog.items[i].id == id)
                        .unwrap_or_default();
                }
                let label = std::mem::take(&mut self.options).name;
                let rename = stored && !label.is_empty();
                if rename {
                    self.house.names.insert(slot, label);
                }
                if self.house.slot != old_slot || rename {
                    self.save();
                }
                if !same {
                    self.staged_bar = Some(bar);
                    self.home();
                }
                if !stored && !header.volatile {
                    self.note =
                        "Liste en mémoire seulement. Le cache chiffré n’a pas pu être écrit."
                            .into();
                }
            }
            Loaded::GuideSetting(slot, url, draft, stale) => {
                if self.house.slot != Some(slot) || draft.publish().is_err() {
                    self.note = "Le guide précédent est conservé.".into();
                } else {
                    self.clear_guide();
                    self.guide_url = url;
                    if stale {
                        let root = self.parent.as_mut().unwrap_or(&mut self.browser);
                        root.catalog.guide_url = None;
                    }
                    self.note = if self.guide_url.is_some() {
                        "Guide XMLTV enregistré pour cette source."
                    } else if stale {
                        "Lien retiré. Actualisez la source pour retrouver le guide du fournisseur."
                    } else {
                        "Guide du fournisseur rétabli."
                    }
                    .into();
                }
            }
            Loaded::Episodes(b) => self.accept(b),
            Loaded::Programme(data) => {
                if let Some(channel) = self
                    .browser
                    .current()
                    .filter(|i| {
                        i.id == data.id
                            || matches!(self.source.as_deref(), Some(Source::Playlist(_)))
                    })
                    .cloned()
                {
                    let now = epoch() as i64;
                    self.guide_retry.succeeded(&data.id, Instant::now());
                    self.guide.remember(data, now);
                    if !self.show_guide(&channel, now) {
                        self.note = "Aucun programme pour cette chaîne.".into();
                    }
                }
            }
            Loaded::Movie(id, m, extra) => {
                if self
                    .browser
                    .effective(&self.house.current, &self.scope)
                    .is_some_and(|item| item.id == id)
                {
                    let trailer = m.trailer.is_some();
                    self.browser.details.remember(&id, &m);
                    self.browser.extra = extra.map(|v| (id.clone(), v));
                    self.movie = Some((id, m));
                    if self
                        .menu
                        .last()
                        .is_some_and(|m| matches!(m.page, Page::Item))
                    {
                        self.menu.pop();
                        self.note = if trailer {
                            "Fiche complétée. Choisissez Bande-annonce."
                        } else {
                            "Fiche complétée."
                        }
                        .into();
                    }
                    self.push(Page::Item);
                }
            }
        }
        Ok(())
    }
    fn accept(&mut self, mut b: Browser) {
        if let Some(series) = self.browser.current().filter(|i| i.kind == Kind::Series) {
            if let Some(extra) = self.browser.extra_for(series, &self.house.current) {
                for ep in &mut b.catalog.items {
                    crate::film::enrich_episode(ep, series, extra);
                }
            }
            if let Some(f) = self.house.current.follows.get_mut(&series.id) {
                f.observe(&b.catalog.items);
                self.save();
            }
            let m = &self.house.current;
            b.selected = b
                .catalog
                .items
                .iter()
                .enumerate()
                .filter(|(_, i)| m.resume(&i.id) > 0)
                .max_by_key(|(_, i)| m.library.history.get(&i.id).map(|book| book.seen))
                .map(|(i, _)| i)
                .or_else(|| b.catalog.items.iter().position(|i| !m.completed(&i.id)))
                .unwrap_or_default();
        }
        self.menu.clear();
        self.parent = Some(std::mem::replace(&mut self.browser, b));
    }
    pub(super) fn search_film(&mut self, env: &mut JNIEnv) {
        let profile = &self.house.current;
        let Some(item) = self
            .browser
            .effective(profile, &self.scope)
            .filter(|i| matches!(i.kind, Kind::Movie | Kind::Series))
        else {
            return;
        };
        let id = item.id.clone();
        let trailers = profile.settings.trailers;
        let facts = profile.settings.film_facts;
        if self.source.is_none()
            || profile.child
            || profile.settings.private
            || !(trailers || facts)
        {
            return;
        }
        let mut info = self
            .movie
            .as_ref()
            .filter(|(id, _)| id == &item.id)
            .map(|(_, m)| m.clone())
            .unwrap_or_default();
        if info.description.is_empty() {
            info.description = item.description.clone();
        }
        let mut film = crate::film::identity(profile.title(item), &info);
        film.series = item.kind == Kind::Series;
        film.year = film.year.or(item.year);
        let english = crate::locale::english(profile.settings.language);
        let query = dock_core::online::Query {
            film,
            actors: if facts {
                dock_core::enrichment::people(&info.cast)
                    .take(6)
                    .map(str::to_owned)
                    .collect()
            } else {
                vec![]
            },
            lang: if english { "en" } else { "fr" },
            metadata: facts,
            clips: trailers,
            tmdb: false,
        };
        let dir = self.dir.clone();
        let vm = env.get_java_vm().ok();
        self.loading = if english {
            "Searching online…"
        } else {
            "Recherche en ligne…"
        };
        let owner = std::sync::Arc::new(());
        let alive = std::sync::Arc::downgrade(&owner);
        self.lookup = Some(owner);
        self.waiting = worker(move || {
            let http = network::Http::store()?;
            let key = vm
                .as_ref()
                .and_then(|vm| crate::keystore::read_tmdb(vm, &dir).ok())
                .unwrap_or_default();
            let start = Instant::now();
            crate::film::lookup(query, info, &key, |url| {
                if alive.strong_count() == 0 || start.elapsed() >= Duration::from_secs(25) {
                    return Err("Recherche interrompue.".into());
                }
                http.metadata(url)
            })
            .map(|(m, extra)| Loaded::Movie(id, m, Some(extra)))
        });
        self.timer_mode();
    }
    pub(super) fn trailer(&mut self, env: &mut JNIEnv) -> Result<()> {
        let Some(url) = self
            .movie
            .as_ref()
            .filter(|(id, _)| {
                self.browser
                    .effective(&self.house.current, &self.scope)
                    .is_some_and(|it| &it.id == id)
            })
            .and_then(|(_, m)| m.trailer.as_deref())
        else {
            return Ok(());
        };
        if url.starts_with("https://www.youtube.com/")
            || url.starts_with("https://youtu.be/")
            || url.starts_with("https://www.youtube-nocookie.com/")
        {
            let value = env.new_string(url)?;
            let uri = env
                .call_static_method(
                    "android/net/Uri",
                    "parse",
                    "(Ljava/lang/String;)Landroid/net/Uri;",
                    &[(&value).into()],
                )?
                .l()?;
            let action = env.new_string("android.intent.action.VIEW")?;
            let intent = env.new_object(
                "android/content/Intent",
                "(Ljava/lang/String;Landroid/net/Uri;)V",
                &[(&action).into(), (&uri).into()],
            )?;
            env.call_method(
                &self.view.activity,
                "startActivity",
                "(Landroid/content/Intent;)V",
                &[(&intent).into()],
            )?;
        } else if remote(url) {
            self.start(
                env,
                Item {
                    title: "Bande-annonce".into(),
                    url: url.into(),
                    kind: Kind::Movie,
                    ..Default::default()
                },
                false,
            )?;
        }
        Ok(())
    }
}
pub(super) fn remote(s: &str) -> bool {
    network::http(s).is_some()
}
