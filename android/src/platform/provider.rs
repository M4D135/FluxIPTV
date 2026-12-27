use super::*;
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
        let active = self.house.slot;
        let mut header = Header {
            source,
            guide: custom_guide,
            mpeg: if replace {
                self.mpeg
            } else {
                self.options.mpeg
            },
            volatile: !replace && self.options.volatile,
            saved: epoch(),
        };
        let dir = self.dir.clone();
        let mut vm = env.get_java_vm()?;
        let member = self.house.current.clone();
        self.loading = "Réception et indexation de la liste…";
        self.waiting = worker(move || {
            let slot = if header.volatile {
                0
            } else if replace {
                active.ok_or("Source indisponible.")?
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
        self.options = Default::default();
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
            if matches!(&*source, Source::Xtream { .. }) {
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
            ))
        });
        self.timer_mode();
    }
    pub(super) fn loaded(&mut self, _env: &mut JNIEnv, data: Loaded) -> Result<()> {
        match data {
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
                self.mpeg = header.mpeg;
                self.source = Some(std::sync::Arc::new(header.source));
                self.scope = next;
                self.guide = None;
                self.guide_url = header.guide;
                let old_slot = self.house.slot;
                self.house.slot = stored.then_some(slot);
                if let Some((previous, _)) = self.layout.take() {
                    cache::finish_restore(&self.dir, previous);
                }
                if stored {
                    let _ = cache::start_restore(&self.dir, slot);
                    self.layout = Some((slot, FirstLayout::default()));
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
            Loaded::Episodes(b) => self.accept(b),
            Loaded::Programme(b, g) => {
                if g.is_some() {
                    self.guide = g;
                }
                self.accept(b);
            }
            Loaded::Movie(id, m) => {
                if self
                    .browser
                    .effective(&self.house.current, &self.scope)
                    .is_some_and(|item| item.id == id)
                {
                    let trailer = m.trailer.is_some();
                    self.browser.details.remember(&id, &m);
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
        let profile = &self.house.current;
        let Some(item) = self
            .browser
            .effective(profile, &self.scope)
            .filter(|i| i.kind == Kind::Movie)
        else {
            return;
        };
        let id = item.id.clone();
        let trailers = profile.settings.trailers;
        let facts = profile.settings.film_facts;
        if profile.child || profile.settings.private || !(trailers || facts) {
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
        let english = crate::locale::english(profile.settings.language);
        self.loading = "Recherche Apple demandée…";
        self.waiting = worker(move || {
            let http = network::Http::store()?;
            crate::film::search_options(film, info, english, trailers, facts, |url| {
                http.fetch(url).map(|(_, b)| b)
            })
            .map(|m| Loaded::Movie(id, m))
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
