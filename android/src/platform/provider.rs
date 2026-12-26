use super::*;
const OFFLINE: &str = "Source indisponible ou liste vide. Le catalogue précédent reste accessible.";
pub(super) fn fetch(
    header: Header,
    slot: u8,
    dir: PathBuf,
    mut vm: jni::JavaVM,
) -> std::result::Result<Loaded, String> {
    let mut catalog = match &header.source {
        Source::Playlist(raw) if raw.trim_start().starts_with("#EXTM3U") => {
            dock_core::parse_m3u(raw, "")
        }
        src => network::Http::api(src, network::LIST)
            .and_then(|http| dock_core::load_with(src, |u| http.fetch(u))),
    }
    .map_err(|_| OFFLINE.to_string())?;
    if catalog.items.is_empty() {
        return Err(OFFLINE.into());
    }
    if let Some(url) = &header.guide {
        catalog.guide_url = Some(url.clone());
    }
    let draft = cache::prepare(&dir, slot, &header, &catalog, &mut vm).ok();
    let save_failed = draft.is_none();
    Ok(Loaded::Catalog {
        header,
        browser: Browser::new(catalog, false),
        slot: Some(slot),
        draft,
        save_failed,
    })
}
impl App {
    pub(super) fn restore(&mut self, env: &mut JNIEnv, slot: u8, refresh: bool) -> Result<()> {
        let dir = self.dir.clone();
        let mut vm = env.get_java_vm()?;
        self.loading = if refresh {
            "Actualisation de la source…"
        } else {
            "Lecture du catalogue local…"
        };
        self.waiting = worker(move || {
            if refresh {
                let mut header = cache::header(&dir, slot, &mut vm)
                    .map_err(|_| "Source verrouillée. Ajoutez à nouveau son adresse.")?;
                header.saved = epoch();
                return fetch(header, slot, dir, vm);
            }
            let (header, catalog) = cache::restore(&dir, slot, &mut vm)
                .map_err(|_| "Cache illisible. Actualisez cette source dans Sources.")?;
            if catalog.items.is_empty() {
                return Err(OFFLINE.into());
            }
            Ok(Loaded::Catalog {
                header,
                browser: Browser::new(catalog, false),
                slot: Some(slot),
                draft: None,
                save_failed: false,
            })
        });
        self.timer_mode();
        Ok(())
    }
    pub(super) fn add_source(
        &mut self,
        env: &mut JNIEnv,
        source: Source,
        custom_guide: Option<String>,
        replace: bool,
    ) -> Result<()> {
        if self.house.current.child {
            return Ok(());
        }
        let slot = if replace {
            self.house.slot
        } else {
            (0..8u8).find(|s| !cache::slot_file(&self.dir, *s).exists())
        };
        let Some(slot) = slot else {
            self.note = "Aucun emplacement libre. Retirez d’abord une ancienne source.".into();
            return Ok(());
        };
        let header = Header {
            source,
            guide: custom_guide,
            saved: epoch(),
        };
        let dir = self.dir.clone();
        let vm = env.get_java_vm()?;
        self.loading = "Réception et indexation de la liste…";
        self.waiting = worker(move || fetch(header, slot, dir, vm));
        self.timer_mode();
        Ok(())
    }
    pub(super) fn submit(&mut self, env: &mut JNIEnv, raw: &str) -> Result<()> {
        if self.house.current.child {
            return Ok(());
        }
        let raw = raw.trim().trim_start_matches('\u{feff}');
        if raw.starts_with("#EXTM3U") && raw.len() <= 16 * 1024 * 1024 {
            return self.add_source(env, Source::Playlist(raw.into()), None, false);
        }
        match (raw.len() <= 32000)
            .then(|| Source::parse(raw).ok())
            .flatten()
        {
            Some(source) if !matches!(&source,Source::Playlist(s) if !remote(s)) => {
                self.add_source(env, source, None, false)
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
        self.house.slot = None;
        self.source = None;
        self.guide = None;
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
            self.guide = None;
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
        let Some(source) = self.source.clone() else {
            self.note = "Cette liste ne fournit pas de guide.".into();
            return;
        };
        let now = epoch() as i64;
        if let Some(g) = self.guide.as_ref() {
            let b = programmes(g.schedule(&channel), &source, &channel, now);
            if !b.matches.is_empty() {
                self.accept(b);
                return;
            }
        }
        let url = self.browser.catalog.guide_url.clone();
        self.loading = "Ouverture du guide TV et des replays…";
        self.waiting = worker(move || {
            if matches!(source, Source::Xtream { .. }) {
                if let Ok(schedule) =
                    network::Http::api(&source, 4 * 1024 * 1024).and_then(|http| {
                        dock_core::channel_programmes_with(&source, &channel, |u| http.fetch(u))
                    })
                {
                    let b = programmes(&schedule, &source, &channel, now);
                    if !b.matches.is_empty() {
                        return Ok(Loaded::Programme(b, None));
                    }
                }
            }
            let url = url
                .filter(|u| remote(u))
                .ok_or("Aucun guide. Configurez XMLTV dans Sources.")?;
            let g = network::Http::auxiliary(network::origin(&source), network::GUIDE)
                .fetch(&url)
                .and_then(|(_, bytes)| dock_core::parse_xmltv(&bytes))
                .map_err(|_| "Guide indisponible.")?;
            let b = programmes(g.schedule(&channel), &source, &channel, now);
            if b.matches.is_empty() {
                return Err("Aucun programme pour cette chaîne.".into());
            }
            Ok(Loaded::Programme(b, Some(g)))
        });
        self.timer_mode();
    }
    pub(super) fn details(&mut self, item: &Item) {
        if item.kind != Kind::Movie
            || self.browser.episodes
            || !matches!(self.source, Some(Source::Xtream { .. }))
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
                network::Http::api(&src, 4 * 1024 * 1024)
                    .and_then(|http| dock_core::movie_info_with(&src, &item, |u| http.fetch(u)))
                    .unwrap_or_default(),
            ))
        });
        self.timer_mode();
    }
    pub(super) fn loaded(&mut self, _env: &mut JNIEnv, data: Loaded) -> Result<()> {
        match data {
            Loaded::Catalog {
                header,
                browser,
                slot,
                draft,
                save_failed,
            } => {
                let stored = !save_failed && draft.is_none_or(|d| d.publish().is_ok());
                let next = dock_core::portable::alias(&header.source);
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
                self.source = Some(header.source);
                self.scope = next;
                self.guide = None;
                self.guide_url = header.guide;
                self.house.slot = if stored { slot } else { None };
                self.movie = None;
                self.menu.clear();
                self.browser = browser;
                if same {
                    self.browser.filter = filter;
                    self.browser.query = query;
                } else {
                    self.selection = Default::default();
                }
                if same
                    || self.house.current.child
                    || !self.house.current.hidden.is_empty()
                    || !self.house.current.groups.is_empty()
                    || self.house.current.settings.minutes > 0
                {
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
                self.save();
                if !same {
                    self.home();
                }
                if !stored {
                    self.note =
                        "Liste en mémoire seulement. Le cache chiffré n’a pas pu être écrit."
                            .into();
                }
            }
            Loaded::Episodes(b) => self.accept(b),
            Loaded::Programme(b, g) => {
                if g.is_some() {
                    self.guide = g;
                }
                self.accept(b);
            }
            Loaded::Movie(m) => {
                if let Some(item) = self.browser.current() {
                    self.movie = Some((item.id.clone(), m));
                    if self
                        .menu
                        .last()
                        .is_some_and(|m| matches!(m.page, Page::Item))
                    {
                        self.menu.pop();
                        self.note = "Fiche complétée. Choisissez Bande-annonce.".into();
                    }
                    self.push(Page::Item);
                }
            }
        }
        Ok(())
    }
    fn accept(&mut self, mut b: Browser) {
        if let Some(series) = self.browser.current().filter(|i| i.kind == Kind::Series) {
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
    pub(super) fn search_film(&mut self) {
        let Some(item) = self.browser.current().filter(|i| i.kind == Kind::Movie) else {
            return;
        };
        let profile = &self.house.current;
        if profile.child || profile.settings.private {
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
        let film = crate::film::identity(profile.title(item), &info);
        let english = profile.settings.audio == "en";
        self.loading = "Recherche Apple demandée…";
        self.waiting = worker(move || {
            let http = network::Http::store()?;
            crate::film::search(film, info, english, |url| http.fetch(url).map(|(_, b)| b))
                .map(Loaded::Movie)
        });
        self.timer_mode();
    }
    pub(super) fn trailer(&mut self, env: &mut JNIEnv) -> Result<()> {
        let Some(url) = self.movie.as_ref().and_then(|(_, m)| m.trailer.as_deref()) else {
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
