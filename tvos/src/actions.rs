use super::*;
use std::collections::BTreeSet;

impl Tv {
    pub fn text(&self, n: usize) -> String {
        rust_string(o!(self.fields[n], "text"))
    }
    fn connect_source(&mut self) {
        self.remember_draft();
        let mut raw = self.text(0);
        if !raw.contains("://") && !raw.trim().is_empty() {
            raw = format!("https://{}", raw.trim())
        }
        let (username, password) = if self.desk.playlist {
            (String::new(), String::new())
        } else {
            (self.text(1), self.text(2))
        };
        let guide = if self.desk.custom_guide {
            self.text(4).trim().to_string()
        } else {
            String::new()
        };
        let http = |s: &str| {
            url::Url::parse(s).is_ok_and(|v| {
                matches!(v.scheme(), "http" | "https")
                    && v.has_host()
                    && v.username().is_empty()
                    && v.password().is_none()
            })
        };
        let source = if let Some(folder) = self.desk.webdav {
            match folder.source(raw.trim(), true) {
                Ok(source) => source,
                Err(message) => return self.notice(&message),
            }
        } else {
            match Source::parse(raw.trim()) {
                Ok(s) if username.is_empty() && password.is_empty() => s,
                Ok(Source::Playlist(server))
                    if !username.is_empty() && !password.is_empty() && http(&server) =>
                {
                    Source::Xtream {
                        server: server.trim_end_matches('/').into(),
                        username,
                        password,
                    }
                }
                _ => return self.notice("Vérifiez l’adresse et les deux champs Xtream."),
            }
        };
        if !guide.is_empty() && !http(&guide) {
            return self.notice("Adresse de guide invalide.");
        }
        let name = valid_name(&self.text(3))
            .unwrap_or_else(|| format!("Ma liste {}", self.sources.entries.len() + 1));
        self.load(vault::Saved::new(
            name,
            source,
            (!guide.is_empty()).then_some(guide),
        ))
    }
    pub fn open_list(&mut self, idx: usize) {
        self.remember_place();
        let d = &mut self.desk;
        d.nav.visit(14);
        d.current = 14;
        d.tab = 4;
        d.search.clear();
        d.group = None;
        d.facet = None;
        d.list = Some(idx);
        self.open_results(true, 100);
    }
    fn shortcut(&mut self, n: usize) {
        if let Some(&id) = self.desk.quick.get(n) {
            self.open_shortcut(id);
        }
    }
    pub fn open_shortcut(&mut self, id: usize) {
        self.open_title(id, true);
        if self.desk.screen == Panel::Detail
            && self.selection == id
            && self.catalog.items[id].kind == Kind::Series
            && self.catalog.items[id].url.is_empty()
        {
            self.desk.shortcut = self.library.episode_pins.get(&self.catalog_key()).cloned();
            self.open_episodes();
        }
    }
    fn toggle_assignment_pin(&mut self) {
        let key = self.catalog_key();
        self.library.toggle_pin(key.clone());
        if self.library.pinned.contains(&key) && self.episode.is_some() {
            let id = item_key(&self.source_id, self.item());
            if let Some(row) = self.episode.and_then(|n| self.episodes.get(n)) {
                self.library.remember_episode(self.source.as_ref(), row);
            }
            self.library.episode_pins.insert(key.clone(), id);
        } else {
            self.library.episode_pins.remove(&key);
        }
        self.persist();
        self.draw(371)
    }
    fn update_parent(&mut self, parent: Option<usize>) {
        if !self.library.move_list(self.desk.editing, parent) {
            return self.notice("Déplacement impossible. Quatre niveaux au maximum, sans boucle.");
        }
        if let Some(n) = parent {
            let mut p = n;
            while let Some(up) = self.library.lists[p].parent {
                p = up
            }
            self.library.lists[p].pinned = true;
        }
        self.persist();
        self.back()
    }
    fn switch_profile(&mut self, name: &str, child: bool) {
        if !self.library.switch(name, child) {
            return self.notice("Nom de profil invalide ou limite de douze profils atteinte.");
        }
        self.persist();
        self.reset_profile()
    }
    fn reset_profile(&mut self) {
        self.fetch_info = None;
        self.metadata = None;
        self.sleeve = Default::default();
        self.desk = Desk::default();
        self.desk.theme_space = 6;
        self.desk.cursor = Point { x: 960., y: 540. };
        self.desk.counts = self.index.kind_count;
        self.matches = (0..self.catalog.items.len())
            .filter(|&i| {
                self.library
                    .permits(&self.source_id, &self.catalog.items[i])
            })
            .collect();
        if self.library.child || !self.library.hidden.is_empty() {
            self.desk.counts = [self.matches.len(), 0, 0, 0];
            for &i in &self.matches {
                self.desk.counts[match self.catalog.items[i].kind {
                    Kind::Live => 1,
                    Kind::Movie => 2,
                    _ => 3,
                }] += 1;
            }
        }
        self.home();
    }
    fn code(&mut self) {
        let pin = self.text(0);
        v!(self.fields[0],"setText:",Obj=>string(""));
        if self.desk.locked_until > now() {
            return self.notice("Trop d’essais. Réessayez dans quelques instants.");
        }
        if self.desk.screen == Panel::Pin && !self.library.child {
            if testing() {
                return self.notice("Modification du code désactivée pendant les tests.");
            }
            if !vault::set_pin(&pin) {
                return self.notice("Code invalide. Saisissez quatre à huit chiffres.");
            }
            self.back();
            return self.notice("Code parental enregistré.");
        }
        if !vault::pin_matches(&pin) {
            self.desk.attempts += 1;
            if self.desk.attempts >= 3 {
                self.desk.attempts = 0;
                self.desk.locked_until = now() + 30;
                return self.notice("Trois essais incorrects. Réessayez dans 30 secondes.");
            }
            return self.notice("Code incorrect.");
        }
        self.desk.attempts = 0;
        if self.desk.new_pin && !self.library.child {
            self.desk.screen = Panel::Pin;
            self.draw(291)
        } else if let Some(name) = self.desk.pin_target.take() {
            self.switch_profile(&name, false);
        }
    }
    pub fn confirm(&mut self, kind: isize) {
        self.desk.confirm = kind;
        self.go(
            if kind == 274 {
                Panel::ConfirmRestore
            } else {
                Panel::Delete
            },
            40,
        )
    }
    fn portable(&mut self) {
        if testing() {
            return self.notice("Les essais sont isolés du stockage.");
        }
        let value = backup::export(
            &self.library,
            self.source.as_ref(),
            &self.catalog,
            &self.source_id,
            &self.index,
            now() as u64,
        );
        match value {
            Ok(data) if vault::store("portable.v1", &data) => {
                self.notice("Copie portable v1 validée et conservée sur cette Apple TV.")
            }
            Ok(_) => self.notice("Copie trop volumineuse. Les profils restent inchangés."),
            Err(e) => self.notice(&e),
        }
    }
    fn restore_portable(&mut self) {
        let data = vault::raw("portable.v1");
        match backup::restore(
            data.as_bytes(),
            self.source.as_ref(),
            &self.catalog,
            &self.source_id,
            &self.index,
        ) {
            Ok((_lib, n)) if n > 0 => {
                self.notice("Source différente ou titres manquants. Profils inchangés.")
            }
            Ok((lib, _)) if lib.others.values().any(|p| p.child) && !vault::pin_set() => {
                self.notice("Créez un code parental avant de restaurer un profil enfant.")
            }
            Ok((lib, _)) if !testing() && lib.save() => {
                self.library = lib;
                self.reset_profile();
                self.notice("Profils restaurés depuis la copie v1.")
            }
            Ok(_) => self.notice("Espace insuffisant. Les profils restent inchangés."),
            Err(_) => self.notice("Aucune copie portable v1 valide sur cette Apple TV."),
        }
    }
    fn cloud_preview(&mut self) -> Result<(), String> {
        let (bytes, style) = dock_core::apple_cloud::read()?;
        let (mut imported, missing) = backup::restore(
            &bytes,
            self.source.as_ref(),
            &self.catalog,
            &self.source_id,
            &self.index,
        )?;
        if missing > 0 {
            return Err("Ouvrez la source d’origine pour retrouver tous les titres.".into());
        }
        if imported.others.values().any(|p| p.child) && !vault::pin_set() {
            return Err("Créez un code parental avant de restaurer un profil enfant.".into());
        }
        imported.settings.edge = style.edge;
        imported.settings.show_recent = style.recent;
        imported.settings.autoplay = style.autoplay;
        self.desk.cloud_copy = Some(backup::append_profiles(&self.library, imported)?);
        self.confirm(285);
        Ok(())
    }
    fn cloud_export(&self) -> Result<(), String> {
        let bytes = backup::export(
            &self.library,
            self.source.as_ref(),
            &self.catalog,
            &self.source_id,
            &self.index,
            now() as u64,
        )?;
        let s = &self.library.settings;
        dock_core::apple_cloud::save(
            bytes.as_bytes(),
            dock_core::apple_cloud::Appearance {
                edge: s.edge % 5,
                recent: s.show_recent,
                autoplay: s.autoplay,
            },
        )
    }
    fn confirmed(&mut self) {
        match self.desk.confirm {
            205 => self.library.clear_history(),
            284 if !self.library.child && !testing() => {
                let message = self.cloud_export().map_or_else(
                    |e| e,
                    |_| "Copie transmise à iCloud pour synchronisation.".into(),
                );
                self.back();
                return self.notice(&message);
            }
            285 if !self.library.child && !testing() => {
                let Some(next) = self.desk.cloud_copy.take() else {
                    return self.back();
                };
                if !next.save() {
                    return self.notice("Espace insuffisant. Profils inchangés.");
                }
                self.library = next;
                self.back();
                return self.notice("Profils ajoutés depuis iCloud.");
            }
            283 if !self.library.child => return self.restore_portable(),
            274 if !self.library.child => {
                if let Some(lib) = vault::defaults("snapshot.v1") {
                    if lib
                        .others
                        .values()
                        .chain(std::iter::once(&lib.current))
                        .any(|p| p.child)
                        && !vault::pin_set()
                    {
                        return self
                            .notice("Créez un code parental avant de restaurer un profil enfant.");
                    }
                    if testing() || !lib.save() {
                        return self.notice("Espace insuffisant. Les profils restent inchangés.");
                    }
                    self.library = lib;
                    return self.reset_profile();
                }
                return self.notice("Aucune sauvegarde valide sur cette Apple TV.");
            }
            61 if !self.library.child => {
                let Some(idx) = self.desk.source_edit.take() else {
                    return;
                };
                let active =
                    self.sources.entries.get(idx).is_some_and(|e| {
                        Some(e.source.id()) == self.source.as_ref().map(Source::id)
                    });
                let removed = self.sources.entries.get(idx).map(|row| row.source.id());
                if !self.sources.forget(idx) {
                    return self.notice("Impossible de modifier le trousseau.");
                }
                if let Some(id) = removed {
                    self.storage.cancel(&id);
                }
                if active {
                    self.source = None;
                    self.source_id.clear();
                    self.source_name.clear();
                    self.guide_override = None;
                    self.install(Default::default(), Default::default());
                    self.desk = Desk::default();
                    self.desk.screen = Panel::AddSource;
                    return self.draw(3200);
                }
                self.desk.editing = 0;
            }
            384 => {
                self.library.remove_list(self.desk.editing);
                self.desk.nav.positions.clear();
                self.desk.list = None;
                self.desk.editing = 0;
                self.desk.stack.pop();
            }
            _ => return,
        }
        self.persist();
        self.back();
    }
    fn choose(&mut self, n: usize, tag: isize) {
        if n >= self.rows() {
            return;
        }
        match self.desk.screen {
            Panel::Browse => self.open_title(self.matches[n], self.desk.tab == 1),
            Panel::Groups => {
                self.desk.group = Some(self.desk.groups[self.desk.group_keys[n]].0.clone());
                self.open_results(true, 100);
            }
            Panel::Facets => {
                let code = self.desk.facets[self.desk.facet_rows[n]].0;
                if !self.desk.selected_facets.remove(code) {
                    self.desk.selected_facets.insert(code.into());
                }
                self.draw(tag)
            }
            Panel::Versions => {
                let Some(&id) = self.desk.versions.get(n) else {
                    return;
                };
                self.index.choose_edition(
                    &self.catalog,
                    &self.source_id,
                    &mut self.library,
                    self.selection,
                    Some(id),
                );
                self.persist();
                self.draw(tag)
            }
            Panel::Guide => {
                self.program = n;
                self.go(Panel::Programme, 355);
            }
            Panel::Assign => {
                let key = self.catalog_key();
                self.library.lists[n].toggle(key);
                self.persist();
                self.draw(tag)
            }
            Panel::Profiles => {
                let name = self.library.others.keys().nth(n).unwrap().clone();
                if self.library.child {
                    self.desk.pin_target = Some(name);
                    self.desk.new_pin = false;
                    self.go(Panel::Authorize, 291)
                } else {
                    self.switch_profile(&name, false)
                }
            }
            Panel::ChildPermissions if !self.library.child => {
                let key = self.catalog_key();
                let p = self.library.others.values_mut().nth(n).unwrap();
                if p.child {
                    if !p.allowed.remove(&key) {
                        p.hidden_items.remove(&key);
                        p.allowed.insert(key);
                    }
                    self.persist();
                    self.draw(tag)
                }
            }
            Panel::Hidden => {
                let key = digest(&format!(
                    "{}/{}",
                    self.source_id, self.desk.hidden_groups[n]
                ));
                if !self.library.hidden.remove(&key) {
                    self.library.hidden.insert(key);
                }
                self.persist();
                self.draw(tag)
            }
            Panel::Sources if !self.library.child => {
                self.save_source = true;
                match self.desk.editing {
                    1 => {
                        self.desk.source_edit = Some(n);
                        self.desk.webdav = None;
                        self.desk.draft = None;
                        self.go(Panel::Connect, 291);
                    }
                    2 => {
                        self.desk.source_edit = Some(n);
                        self.confirm(61);
                    }
                    _ => {
                        self.desk.source_edit = None;
                        self.load(self.sources.entries[n].clone());
                    }
                }
            }
            Panel::Lists => {
                if self.desk.editing == 1 {
                    self.desk.editing = n;
                    self.go(Panel::ListSettings, 29);
                } else {
                    self.open_list(n)
                }
            }
            Panel::ChangeParent => self.update_parent(Some(n)),
            Panel::Folders => {
                let folder = self.children()[n];
                self.desk.folder = Some(folder);
                self.desk.extra_page = 0;
                if self.children().is_empty() {
                    self.open_list(folder)
                } else {
                    self.draw(377)
                }
            }
            Panel::Shortcuts => self.shortcut(n),
            _ => {}
        }
    }
    pub fn select(&mut self, tag: isize) {
        if self.player.is_some() || self.cinema.waiting {
            return;
        }
        if self.desk.dock_move.is_some() {
            self.finish_dock_move(tag != 8 && tag != 40);
            return;
        }
        if self.pending.is_some() {
            if tag == 40 {
                self.back()
            }
            return;
        }
        if self.layout.fan.is_some() {
            return self.select_fan(tag);
        }
        self.note.clear();
        if self.library.child
            && matches!(tag,1..=4|17|60|61|468|245..=249|270..=274|280|282..=285|3200..=3207|290|296|297|362|379)
        {
            self.notice("Passez à un profil adulte pour cette action.");
            return;
        }
        if self.desk.screen == Panel::Detail {
            self.sleeve.cancel_countdown();
            if tag != 27 {
                self.sleeve.show = false;
                self.layout.inline = None;
            }
        }
        match tag {
            1 => self.connect_source(),
            2 => {
                self.save_source = !self.save_source;
                v!(self.control(2),"setTitle:forState:",Obj=>ui(self.memory_text()),usize=>0);
                v!(self.control(2),"setAccessibilityLabel:",Obj=>ui(self.memory_text()));
            }
            4 | 17 => {
                self.desk.editing = 0;
                self.switch(17)
            }
            8 | 40 => self.back(),
            2000..=2225 if self.desk.screen == Panel::Studio => self.studio_action(tag),
            14 if self.desk.screen == Panel::Browse && self.desk.list.is_some() => {
                self.desk.list = None;
                self.desk.first = 0;
                self.desk.browse_item = None;
                self.switch(14)
            }
            9..=16 | 66..=68 => self.switch(tag),
            19 => self.setup_guide(),
            21 => {
                self.desk.editing = 0;
                self.go(Panel::Lists, 29)
            }
            23 => {
                self.desk.assign_create = None;
                self.desk.versions = if self.item().kind == Kind::Movie && self.replay.is_none() {
                    self.index.editions_for(
                        &self.catalog,
                        &self.source_id,
                        &self.library,
                        self.selection,
                    )
                } else {
                    Vec::new()
                };
                self.go(Panel::Assign, 370)
            }
            24 => self.go(
                Panel::Profiles,
                if !self.library.others.is_empty() {
                    100
                } else if self.library.child {
                    8
                } else {
                    29
                },
            ),
            26 => self.go(Panel::Description, 40),
            27 if self.desk.screen == Panel::Detail => self.trailer(),
            28 if self.desk.screen == Panel::Detail => self.complete_sheet(),
            30 => self.search_field(),
            31 => {
                self.go(Panel::Groups, 32);
            }
            32 => {
                self.desk.group = None;
                self.open_results(true, 100)
            }
            33 => {
                self.desk.selected_facets = self
                    .desk
                    .facet
                    .as_deref()
                    .into_iter()
                    .flat_map(|v| v.split(','))
                    .map(String::from)
                    .collect();
                self.filter_facets(String::new());
                self.go(Panel::Facets, 100);
            }
            360 if self.desk.screen == Panel::Facets => {
                self.filter_facets(self.text(0));
                self.draw(if self.desk.facet_rows.is_empty() {
                    29
                } else {
                    100
                });
            }
            364 => {
                self.desk.facet = (!self.desk.selected_facets.is_empty()).then(|| {
                    self.desk
                        .selected_facets
                        .iter()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(",")
                });
                self.desk.group = None;
                self.open_results(true, 100);
                self.persist();
            }
            373 if self.desk.screen == Panel::Assign && self.desk.versions.len() > 1 => {
                self.go(Panel::Versions, 374)
            }
            374 if self.desk.screen == Panel::Versions => {
                self.index.choose_edition(
                    &self.catalog,
                    &self.source_id,
                    &mut self.library,
                    self.selection,
                    None,
                );
                self.persist();
                self.draw(374);
            }
            34 => {
                let order = self.library.settings.ordering();
                let focus = if order.available(&self.catalog, &self.matches) {
                    340 + order as isize
                } else {
                    340
                };
                self.go(Panel::Sort, focus);
            }
            340..=344 if self.desk.screen == Panel::Sort => {
                let order = CatalogOrder::ALL[(tag - 340) as usize];
                self.library.settings.alpha = false;
                self.library.settings.catalog_order = order;
                self.persist();
                self.open_results(true, 100)
            }
            35 => {
                self.library.settings.hide_sidebar = !self.library.settings.hide_sidebar;
                self.persist();
                self.sync_browse_window(false);
                self.draw(35)
            }
            36 => {
                self.desk.search.clear();
                self.desk.group = None;
                self.desk.list = None;
                self.desk.facet = None;
                self.open_results(true, 100);
                self.persist()
            }
            41 | 42 if self.desk.screen != Panel::Browse => self.page(tag == 42, 100),
            50 | 52 => {
                if self.item().kind == Kind::Series && self.item().url.is_empty() {
                    self.open_episodes()
                } else {
                    self.start_video(tag == 52)
                }
            }
            51 => {
                let key = self.catalog_key();
                self.library.data.favorite(&key);
                self.persist();
                self.draw(51);
            }
            53 => {
                self.library.engine = (self.library.engine + 1) % 3;
                self.persist();
                self.draw(53);
            }
            54 => self.guide_request(),
            950..=959 => self.box_action(tag),
            970 | 971 if self.desk.screen == Panel::Detail && !self.control(tag).is_null() => {
                if tag == 970 {
                    self.sleeve.cast_page = self.sleeve.cast_page.saturating_sub(1);
                } else {
                    self.sleeve.cast_page += 1;
                }
                self.draw(tag);
            }

            900..=944 if self.desk.screen == Panel::Episodes => self.clip_action(tag),
            55 | 56 => {
                let idx = self.desk.clip;
                if let Some(n) = episode_start(&self.episodes, idx, tag == 56) {
                    self.select_clip(n);
                    self.draw(50)
                } else {
                    self.notice("Aucune autre saison dans cette direction.")
                }
            }
            57 => {
                self.library.settings.autoplay = !self.library.settings.autoplay;
                self.persist();
                self.draw(57)
            }
            59 => {
                let id = if self.episode.is_some() {
                    item_key(&self.source_id, self.item())
                } else {
                    self.catalog_key()
                };
                if !self.library.watched.remove(&id) {
                    self.library.watched.insert(id);
                }
                self.persist();
                self.draw(59)
            }
            60 | 468 => {
                self.desk.source_edit = None;
                if let Some(source) = self.source.clone() {
                    let entry = self
                        .sources
                        .active()
                        .filter(|v| {
                            self.save_source
                                && prior_namespace(&v.source) == prior_namespace(&source)
                        })
                        .cloned()
                        .unwrap_or_else(|| {
                            vault::Saved::new(
                                self.source_name.clone(),
                                source,
                                self.guide_override.clone(),
                            )
                        });
                    self.refresh(entry)
                } else if testing() {
                    self.demo()
                } else {
                    self.select(290)
                }
            }
            62..=65 => {
                let data = &mut self.library.data;
                match tag {
                    62 => data.enhance = !data.enhance,
                    63 => data.delay_ms = data.delay_ms.saturating_sub(50).max(-3000),
                    64 => data.delay_ms = data.delay_ms.saturating_add(50).min(3000),
                    _ => {
                        data.delay_ms = 0;
                        data.enhance = false;
                    }
                }
                self.persist();
                self.draw(tag)
            }
            69 => self.open_fan(tag, None),
            100..=199 if self.desk.screen == Panel::Assign => {
                self.choose((tag - 100) as usize, tag)
            }
            100..=189 if self.desk.screen == Panel::Browse => {
                self.choose(self.desk.first + (tag - 100) as usize, tag)
            }
            100..=139 => {
                let slots = self.slots();
                self.choose(self.desk.extra_page * slots + (tag - 100) as usize, tag)
            }
            200..=268 => self.setting(tag),
            270 | 271 => {
                if tag == 271 && !vault::pin_set() {
                    return self.notice("Créez d’abord un code parental.");
                }
                let name = self.text(0);
                if self
                    .library
                    .others
                    .keys()
                    .chain(std::iter::once(&self.library.name))
                    .any(|n| n.to_lowercase() == name.trim().to_lowercase())
                {
                    return self.notice("Ce profil existe déjà.");
                }
                self.switch_profile(&name, tag == 271)
            }
            272 => {
                self.desk.pin_target = None;
                self.desk.new_pin = true;
                self.go(
                    if vault::pin_set() {
                        Panel::Authorize
                    } else {
                        Panel::Pin
                    },
                    291,
                )
            }
            273 => {
                if !testing() && vault::persist("snapshot.v1", &self.library) {
                    self.notice("Profils sauvegardés localement.")
                } else {
                    self.notice("Sauvegarde impossible.")
                }
            }
            284 | 285 => {
                if testing() || !dock_core::apple_cloud::enabled() {
                    return self.notice(dock_core::apple_cloud::UNAVAILABLE);
                }
                if self.source.is_none() {
                    return self
                        .notice("Ouvrez votre source avant la sauvegarde ou la restauration.");
                }
                if tag == 284 {
                    self.confirm(tag)
                } else if let Err(message) = self.cloud_preview() {
                    self.notice(&message)
                }
            }
            282 => self.portable(),
            274 | 283 | 384 => self.confirm(tag),
            280 => self.go(Panel::ChildPermissions, 100),
            281 => self.code(),
            290 => {
                #[cfg(target_abi = "sim")]
                if arg("--test-library-sources")
                    && (arg("--test-source-manager") || arg("--test-profile-manager"))
                    && self.desk.screen == Panel::Home
                {
                    return self.check_library_manager();
                }
                self.desk.editing = 0;
                self.save_source = true;
                self.desk.source_edit = None;
                self.desk.draft = None;
                self.desk.custom_guide = false;
                self.desk.webdav = None;
                self.go(Panel::AddSource, 3200);
            }
            3200..=3203 if self.desk.screen == Panel::AddSource => {
                self.desk.source_edit = None;
                self.desk.draft = None;
                self.desk.custom_guide = false;
                self.desk.playlist = tag != 3203;
                self.desk.webdav = (tag == 3200).then(Default::default);
                self.go(Panel::Connect, 291)
            }
            3204..=3207 if self.desk.screen == Panel::Connect && self.desk.webdav.is_some() => {
                use dock_core::folder::Category;
                self.remember_draft();
                if let Some(f) = self.desk.webdav.as_mut() {
                    match tag {
                        3204 => f.category = Category::Film,
                        3205 => f.category = Category::Series,
                        3206 => f.category = Category::Personal,
                        _ => f.recursive = !f.recursive,
                    }
                }
                self.draw(tag)
            }
            296 | 297 if self.desk.screen == Panel::Sources && !self.sources.entries.is_empty() => {
                let mode = if tag == 297 { 2 } else { 1 };
                self.desk.editing = if self.desk.editing == mode { 0 } else { mode };
                self.draw(if self.desk.editing == 0 { tag } else { 100 })
            }
            367 => {
                self.desk.editing = usize::from(self.desk.editing != 1);
                self.draw(tag)
            }
            316 if self.desk.screen == Panel::Connect
                && !self.library.child
                && !self.fields[2].is_null() =>
            {
                self.reveal_password(send!(self.fields[2],"isSecureTextEntry";bool));
                self.focus_tag(293);
            }
            311..=315 if !self.library.child => {
                self.remember_draft();
                match tag {
                    311 | 312 => self.desk.playlist = tag == 312,
                    313 | 314 => {
                        self.library.settings.live_format = if tag == 313 { 1 } else { 2 };
                        self.persist()
                    }
                    _ => self.desk.custom_guide = !self.desk.custom_guide,
                }
                self.draw(tag)
            }
            350 | 351 => {
                if tag == 350 {
                    self.desk.extra_page = self.desk.extra_page.saturating_sub(1)
                } else {
                    self.desk.extra_page += 1
                }
                self.draw(tag)
            }
            1000.. if self.desk.screen == Panel::Guide => self.guide_action(tag),
            355 => self.start_video(false),
            356 => {
                if let Some(replay) = self.replay_item(self.program) {
                    self.replay = Some(replay);
                    self.go(Panel::Detail, 50)
                } else {
                    self.notice("Cette émission n’est plus disponible en replay.")
                }
            }
            357 | 358 => {
                if let Some(id) = next_live(
                    &self.catalog,
                    &self.matches,
                    self.selection,
                    if tag == 357 { -1 } else { 1 },
                ) {
                    self.selection = id;
                    self.guide_request();
                }
            }
            361 => {
                self.desk.group_query = self.text(0);
                self.refresh_groups();
                self.desk.extra_page = 0;
                self.draw(361)
            }
            362 => {
                self.desk.hidden_groups = self
                    .catalog
                    .items
                    .iter()
                    .filter(|v| !v.group.is_empty())
                    .map(|v| v.group.as_str())
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .map(String::from)
                    .collect();
                self.go(Panel::Hidden, 100)
            }
            363 => {
                self.desk.facet = None;
                self.desk.group = None;
                self.open_results(true, 100);
                self.persist();
            }
            365 | 366 => {
                let name = self.text(0);
                let Some(idx) = self.library.add_list(&name, None) else {
                    return self.notice("Nom de liste invalide, déjà utilisé ou limite atteinte.");
                };
                self.library.lists[idx].pinned = tag == 366;
                if self.desk.screen == Panel::Assign {
                    let key = self.catalog_key();
                    self.library.lists[idx].toggle(key);
                    self.desk.assign_create = None;
                    self.persist();
                    return self.draw(100 + idx as isize);
                }
                self.persist();
                self.desk.extra_page = idx / PAGE;
                self.draw(100 + (idx % PAGE) as isize)
            }
            368 | 369 if self.desk.screen == Panel::Assign => {
                let action = if tag == 368 { 365 } else { 366 };
                self.desk.assign_create =
                    (self.desk.assign_create != Some(action)).then_some(action);
                self.draw(if self.desk.assign_create.is_some() {
                    29
                } else {
                    tag
                })
            }
            370 => {
                let key = self.catalog_key();
                self.library.data.favorite(&key);
                self.persist();
                self.draw(370)
            }
            371 => self.toggle_assignment_pin(),
            375 => self.update_parent(None),
            376 => {
                if let Some(n) = self.desk.folder {
                    self.desk.folder = self.library.lists[n].parent;
                    self.desk.extra_page = 0;
                    self.draw(100)
                } else {
                    self.back()
                }
            }
            377 => {
                if let Some(i) = self.desk.folder {
                    self.open_list(i)
                }
            }
            378 => {
                self.desk.folder = None;
                self.go(Panel::Folders, 100)
            }
            379 => {
                self.library.hidden.clear();
                self.library.hidden_items.clear();
                self.persist();
                self.draw(379)
            }
            380 => {
                let Some(name) = valid_name(&self.text(0)) else {
                    return self.notice("Nom de liste invalide.");
                };
                if self.library.lists.iter().enumerate().any(|(i, l)| {
                    i != self.desk.editing && name.to_lowercase() == l.name.to_lowercase()
                }) {
                    return self.notice("Ce nom est déjà utilisé.");
                }
                self.library.lists[self.desk.editing].name = name;
                self.persist();
                self.draw(380)
            }
            381 | 383 => {
                let l = &mut self.library.lists[self.desk.editing];
                if tag == 381 {
                    l.pinned = !l.pinned
                } else {
                    l.icon = (l.icon + 1) % presentation::FOLDER_ICONS.len()
                }
                self.persist();
                self.draw(tag)
            }
            382 => self.go(Panel::ChangeParent, 375),
            385 => self.open_list(self.desk.editing),
            399 => self.confirmed(),
            400..=459 | 476..=479 => self.sidebar_action(tag),
            460..=475 | 600..=610 => self.catalogue_action(tag),
            700..=711 => {
                if let Some(&id) = self.layout.list.get((tag - 700) as usize) {
                    self.open_title(id, true)
                }
            }
            840..=869 if self.desk.screen == Panel::Settings && self.desk.section == 1 => {
                self.appearance_action(tag)
            }
            1800..=1811 if self.desk.screen == Panel::Settings && self.desk.section == 4 => {
                self.setting(tag)
            }
            870..=882 if self.desk.screen == Panel::Settings && self.desk.section == 3 => {
                self.setting(tag)
            }
            890..=899 if self.desk.screen == Panel::Settings && self.desk.section == 2 => {
                self.setting(tag)
            }
            800..=809 => self.settings_section((tag - 800) as usize),
            830..=832 => {
                language_choice(Some((tag - 830) as usize));
                self.draw(tag);
            }
            820..=827 => {
                self.library.settings.color = (tag - 820) as usize;
                self.persist();
                self.draw(tag)
            }
            500..=509 => self.shortcut((tag - 500) as usize),
            510..=514 => {
                if let Some(&idx) = self.layout.folder_links.get((tag - 510) as usize) {
                    self.open_fan(tag, Some(idx))
                }
            }
            _ => {}
        }
    }
}
