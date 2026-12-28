use super::*;
pub const SECTIONS: [(&str, &str); 7] = [
    ("continue", "À reprendre"),
    ("followed", "Séries suivies"),
    ("favorites", "Favoris"),
    ("recent", "Historique"),
    ("live", "Direct"),
    ("collections", "Collections"),
    ("smart", "Dossiers automatiques"),
];
fn options(id: &str, title: &str) {
    element(id).set_text_content(None);
    add_option(id, "", &tr(title))
}
pub fn test_mode(mode: &str, item: &Item) -> bool {
    match mode {
        "live" => item.kind == Kind::Live,
        "films" => item.kind == Kind::Movie,
        "series" => matches!(item.kind, Kind::Episode | Kind::Series),
        _ => true,
    }
}
pub fn code_name(s: &str) -> &str {
    if s == "unclassified" {
        "Non classé"
    } else if s.as_bytes().first().is_some_and(u8::is_ascii_uppercase) {
        if ENGLISH.get() {
            dock_core::locale::country_name_en(s)
        } else {
            dock_core::country_name(s)
        }
    } else if ENGLISH.get() {
        dock_core::locale::language_name_en(s)
    } else {
        dock_core::language_name(s)
    }
}
impl App {
    pub fn capture_labels(&mut self) {
        fn capture(a: &mut App, node: &web_sys::Node) {
            if matches!(
                node.node_name().as_str(),
                "STYLE" | "SCRIPT" | "NOSCRIPT" | "SVG" | "PRE"
            ) {
                return;
            }
            if node.node_type() == web_sys::Node::TEXT_NODE {
                if let Some(s) = node.node_value().filter(|s| !s.trim().is_empty()) {
                    a.original_text.push((node.clone(), s))
                }
                return;
            }
            if let Some(el) = node.dyn_ref::<Element>() {
                for name in ["placeholder", "title", "aria-label"] {
                    if let Some(s) = el.get_attribute(name) {
                        a.original_labels.push((el.clone(), name, s))
                    }
                }
            }
            let nodes = node.child_nodes();
            for i in 0..nodes.length() {
                if let Some(child) = nodes.item(i) {
                    capture(a, &child)
                }
            }
        }
        capture(self, &doc().body().unwrap())
    }
    pub fn apply_style(&self) {
        let pref = self.pref();
        let user = &self.me().preferences;
        let body = doc().body().unwrap();
        let lang = self.language();
        ENGLISH.set(lang == "en");
        if let Some(root) = doc().document_element() {
            attr(&root, "lang", lang)
        }
        for (n, s) in &self.original_text {
            if n.is_connected() {
                n.set_node_value(Some(&tr(s.trim())))
            }
        }
        for (n, name, s) in &self.original_labels {
            attr(n, name, &tr(s))
        }
        for (k, v) in [
            ("skin", &pref.theme),
            ("position", &pref.position),
            ("look", &pref.look),
            ("fit", &pref.resolution),
            ("effect", &pref.effect),
        ] {
            attr(&body, &format!("data-{k}"), v)
        }
        toggle_class(&body, "contrast", user.high_contrast);
        toggle_class(&body, "calm", user.reduce_motion);
        toggle_class(&body, "remote", pref.remote);
        let style = body.style();
        let _ = style.set_property("--profile-text", &user.text_scale.to_string());
        if pref.selection.len() == 7
            && pref.selection.starts_with('#')
            && pref.selection[1..].bytes().all(|b| b.is_ascii_hexdigit())
        {
            let _ = style.set_property("--selection", &pref.selection);
        }
        for (k, v) in [
            ("quality", device::name(&pref)),
            (
                "motion",
                if user.reduce_motion || device::name(&pref) == "fluid" {
                    "off"
                } else {
                    "on"
                },
            ),
            (
                "glass",
                if pref.glass && device::name(&pref) != "fluid" {
                    "on"
                } else {
                    "off"
                },
            ),
            ("dock", if pref.dock_visible { "on" } else { "off" }),
            (
                "dock-position",
                match pref.position.as_str() {
                    "left" => "leading",
                    "right" => "trailing",
                    s => s,
                },
            ),
            ("magnify", &pref.zoom),
            ("focus-look", &pref.look),
            ("selection", studio::selection(&pref.selection)),
            ("theme", &pref.theme),
        ] {
            attr(&body, &format!("data-{k}"), v)
        }
        toggle_class(
            &body,
            "drawn-pack",
            matches!(
                pref.theme.as_str(),
                "neon90" | "nightGlass" | "artDeco" | "amber" | "ceramic"
            ),
        );
        toggle_class(&body, "tv-remote", pref.remote || device::tv());
        self.wall();
        choices("effects", &EFFECTS, &pref.effect);
        choices("fit", &FIT, &pref.resolution);
        set("volume", &pref.volume.to_string());
        video().set_volume((pref.volume.min(100) as f64) / 100.);
        self.render_dock();
    }
    pub fn clear_selection(&mut self) {
        self.stop_preview();
        self.clear_sheet();
    }
    fn clear_sheet(&mut self) {
        self.close_clip();
        cancel(&mut self.lookup_task);
        cancel(&mut self.detail_task);
        self.selected = None;
        self.reading_channel = None;
        self.season.clear();
        self.guide_day.clear();
        self.detail_note.clear();
        self.episodes.clear();
        shut("detail-dialog");
        element("details").set_text_content(None)
    }
    pub fn reset_filters(&mut self) {
        for id in [
            "search", "genre", "person", "minY", "maxY", "minM", "maxM", "group", "locale", "shelf",
        ] {
            set(id, "")
        }
        set("sort", "provider");
        set("watched", "any");
        self.page = 0;
    }
    pub fn filters(&mut self) {
        let codes = self.saved_region();
        let shelf = val("shelf");
        let p = self.me();
        let mut regions = BTreeMap::new();
        let mut names = BTreeMap::new();
        let mut selected = BTreeMap::new();
        let requested: HashSet<_> = codes.split(',').filter(|s| !s.is_empty()).collect();
        for (i, it) in self.list.items.iter().enumerate() {
            if !test_mode(self.active_kind(), it)
                || !self.visible(i)
                || self.mode == "stars" && !p.fav(&self.ids[i]) && !shelf.starts_with(['f', 'd'])
            {
                continue;
            }
            let code = self.locales[i];
            *regions.entry(code).or_insert(0) += 1;
            *names.entry(&it.group).or_insert(0) += 1;
            if requested.contains(code) {
                *selected.entry(&it.group).or_insert(0) += 1;
            }
        }
        options("locale", "Tous les pays et langues");
        options("shelf", "Toute la sélection");
        for (k, v) in SECTIONS {
            if !matches!(k, "collections" | "smart") {
                add_option("shelf", k, &tr(v))
            }
        }
        for (i, v) in p.collections.iter().enumerate() {
            add_option("shelf", &format!("c{i}"), &format!("+ {}", v.name))
        }
        for (i, v) in p
            .portable_state
            .favorite_lists
            .iter()
            .enumerate()
            .filter(|(_, v)| v.is_default != Some(true))
        {
            add_option("shelf", &format!("f{i}"), &format!("★ {}", v.name))
        }
        for (i, v) in p.portable_state.dock_sections.iter().enumerate() {
            add_option("shelf", &format!("d{i}"), &format!("▱ {}", v.name))
        }
        for (i, v) in p.smart_shelves.iter().enumerate().filter(|(_, s)| {
            s.enabled != Some(false) && s.source.as_deref().is_none_or(|s| s == self.alias())
        }) {
            add_option("shelf", &format!("s{i}"), &format!("⌕ {}", v.name))
        }
        for &code in regions.keys() {
            add_option("locale", code, &tr(code_name(code)))
        }
        let valid = codes
            .split(',')
            .filter(|s| regions.contains_key(s))
            .collect::<Vec<_>>()
            .join(",");
        self.region_counts = regions;
        let codes = valid;
        self.region_option(&codes);
        if let Some(value) = self
            .family
            .options
            .get(&self.me().id)
            .and_then(|o| o.orders.get(&self.room_key()))
        {
            set("sort", value)
        }
        self.groups = names
            .into_iter()
            .map(|(name, total)| {
                let count = if codes.is_empty() {
                    total
                } else {
                    selected.get(name).copied().unwrap_or(0)
                };
                (name.clone(), count)
            })
            .collect::<Vec<_>>();
        self.order_categories();
        for (id, s) in [("locale", codes), ("shelf", shelf)] {
            set(id, &s);
            if select(id).selected_index() < 0 {
                set(id, "")
            }
        }
        self.filter();
    }

    pub fn order_categories(&mut self) {
        let group = val("group");
        options("group", "Toutes les catégories");
        let mut groups = std::mem::take(&mut self.groups);
        groups.sort_by_cached_key(|(name, _)| natural_key(name));
        if let Some(order) = self.category_order() {
            order.arrange(&mut groups, |r| &r.0);
        }
        for (g, count) in &groups {
            if *count > 0 || !self.catalog_room() {
                add_option("group", g, &self.group_label(g))
            }
        }
        self.groups = groups;
        set("group", &group);
        if select("group").selected_index() < 0 {
            set("group", "");
        }
    }
    pub fn query(&self) -> Query {
        Query {
            text: val("search"),
            person: val("person"),
            genre: val("genre"),
            watched: val("watched"),
            min_year: val("minY").parse().ok(),
            max_year: val("maxY").parse().ok(),
            min_minutes: val("minM").parse().ok(),
            max_minutes: val("maxM").parse().ok(),
        }
    }
    pub fn filter(&mut self) {
        self.filter_ticket = self.filter_ticket.wrapping_add(1);
        let shelf = val("shelf");
        let group = val("group");
        let locale = val("locale");
        let regions = locale
            .split(',')
            .filter(|s| !s.is_empty())
            .collect::<HashSet<_>>();
        let by_region = !regions.is_empty() && !shelf.starts_with(['f', 'd', 's', 'c']);
        let mut order = val("sort");
        let p = self.me();
        let mut query = self.query().normalized();
        let idx = shelf
            .get(1..)
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(usize::MAX);
        let smart = if shelf.starts_with('s') {
            p.smart_shelves.get(idx)
        } else {
            None
        };
        let folder = shelf
            .starts_with('d')
            .then(|| dock::members(&p.portable_state.dock_sections, idx));
        let list = match shelf.chars().next() {
            Some('c') => p.collections.get(idx),
            Some('f') => p.portable_state.favorite_lists.get(idx),
            _ => None,
        };
        if let Some(s) = smart {
            query = s.query.clone().normalized();
            order = s.order.clone()
        }
        let mut history = HashMap::new();
        for (i, r) in p.portable_state.history.iter().enumerate() {
            history.insert(r.id.as_str(), (i, r));
            if let Some(s) = &r.series_id {
                history.insert(s.as_str(), (i, r));
            }
        }
        let mut matches = Vec::new();
        let follow: HashSet<_> = p.followed_series.iter().map(|r| &r.id).collect();
        let mut favorites = HashSet::new();
        for l in p
            .portable_state
            .favorite_lists
            .iter()
            .filter(|l| l.is_default == Some(true))
        {
            favorites.extend(l.ids.iter())
        }
        let override_text: HashMap<_, _> = p
            .overrides
            .iter()
            .map(|o| {
                (
                    &o.id,
                    fold(&format!(
                        "{} {}",
                        o.title.as_deref().unwrap_or(""),
                        o.synopsis.as_deref().unwrap_or("")
                    )),
                )
            })
            .collect();
        for (i, it) in self.list.items.iter().enumerate() {
            let id = &self.ids[i];
            if !test_mode(self.active_kind(), it)
                || !self.visible(i)
                || !group.is_empty() && it.group != group
                || by_region && !regions.contains(self.locales[i])
            {
                continue;
            }
            if (self.mode == "stars" && !shelf.starts_with(['f', 'd']) || shelf == "favorites")
                && !favorites.contains(id)
                || list.is_some_and(|l| !l.ids.contains(id))
                || folder
                    .as_ref()
                    .is_some_and(|ids| !ids.contains(id.as_str()))
            {
                continue;
            }
            let row = history.get(id.as_str()).map(|r| r.1);
            if match shelf.as_str() {
                "live" => it.kind != Kind::Live,
                "continue" => !row.is_some_and(|r| r.resume() > 0.),
                "recent" => row.is_none(),
                "followed" => !follow.contains(id),
                _ => false,
            } {
                continue;
            }
            if let Some(s) = smart {
                if s.kind != kind(it.kind)
                    || s.language_codes
                        .as_ref()
                        .is_some_and(|v| !v.is_empty() && !v.iter().any(|c| c == self.locales[i]))
                {
                    continue;
                }
            }
            let extra = override_text.get(id);
            let visible = if let Some(v) = extra {
                query.accepts(&format!("{} {v}", self.terms[i]), row)
            } else {
                query.accepts(&self.terms[i], row)
            };
            if !visible {
                continue;
            }
            if self.mode == "home"
                && p.preferences.available_minutes > 0
                && it.kind != Kind::Live
                && minutes(&self.terms[i]).is_some_and(|n| n > p.preferences.available_minutes)
            {
                continue;
            }
            matches.push(i);
        }
        if matches!(shelf.as_str(), "recent" | "continue") {
            matches
                .sort_by_key(|i| std::cmp::Reverse(history.get(self.ids[*i].as_str()).map(|r| r.0)))
        } else if shelf.starts_with('c') && order == "provider" {
            if let Some(list) = list {
                let rank: HashMap<_, _> =
                    list.ids.iter().enumerate().map(|(i, id)| (id, i)).collect();
                matches.sort_by_key(|&i| rank.get(&self.ids[i]).copied());
            }
        } else if order == "name" {
            matches.sort_by_cached_key(|&i| natural_key(self.title(i)))
        } else if order == "recent" {
            home::by_date(&mut matches, &self.list.items)
        }
        let pref = self.pref();
        let eligible: HashSet<_> = matches.iter().copied().collect();
        let mut seen = HashSet::new();
        matches = matches
            .into_iter()
            .filter_map(|i| {
                let Some(choices) = self.versions.get(&i) else {
                    return Some(i);
                };
                let row = choices[0];
                if !seen.insert(row) {
                    return None;
                }
                let selected = if pref.versions.is_empty() {
                    None
                } else {
                    version_key(self.alias(), &self.list.items[row])
                        .and_then(|key| pref.versions.get(&key))
                        // Before 0.2.12 the first row identified the group.
                        .or_else(|| {
                            choices
                                .iter()
                                .find_map(|&j| pref.versions.get(&self.ids[j]))
                        })
                };
                let cap = pref.quality.parse::<u32>().unwrap_or(u32::MAX);
                choices
                    .iter()
                    .copied()
                    .filter(|j| eligible.contains(j))
                    .max_by_key(|&j| {
                        let resolution = level(&self.list.items[j].title);
                        (
                            selected == Some(&self.ids[j]),
                            history.get(self.ids[j].as_str()).map(|r| r.0),
                            resolution <= cap,
                            resolution,
                        )
                    })
            })
            .collect();
        self.matches = matches;
        self.page = 0;
        self.focused = None;
        self.render()
    }
    pub fn open(&mut self, i: usize) {
        if !self.visible(i) {
            return;
        }
        if self.mode == "all" && self.family.options().record_search(&val("search")) {
            self.save();
        }
        if self.list.items[i].kind == Kind::Live {
            self.clear_sheet()
        } else {
            self.clear_selection()
        }
        self.selected = Some(i);
        if matches!(self.mode.as_str(), "films" | "series" | "live") {
            let (key, title) = (self.room_key(), self.ids[i].clone());
            if self.family.options().remembered.insert(key, title.clone()) != Some(title) {
                self.save();
            }
        }
        let it = self.list.items[i].clone();
        let h = self.head.as_ref().unwrap().clone();
        let it_kind = it.kind;
        let xtream = matches!(h.source, Source::Xtream { .. });
        let c = ctrl();
        self.detail_task = Some(c.clone());
        match it.kind {
            Kind::Live => {
                self.play_selected(false);
                self.ensure_guide();
                if self.guide_task.is_none() {
                    self.load_selected_guide(false);
                }
            }
            Kind::Series => {
                if self.demo() {
                    let rows = (0..192)
                        .map(|k| Item {
                            id: format!("demo-ep-{k}"),
                            title: format!("{} {}", tr("Épisode"), k % 16 + 1),
                            group: format!("{} · Saison {}", it.title, k / 16 + 1),
                            kind: Kind::Episode,
                            url: "demo:video".into(),
                            description: tr("Épisode de démonstration locale."),
                            ..Default::default()
                        })
                        .collect();
                    self.set_episodes(i, rows);
                } else {
                    self.detail_note = "Chargement des épisodes…".into();
                    spawn_local(async move {
                        let result = provider::series(&h.source, &it, &c).await;
                        update(|a| {
                            if a.selected != Some(i) || a.detail_task.as_ref() != Some(&c) {
                                return;
                            }
                            match result {
                                Ok((mut rows, info, extra)) => {
                                    if !a.extras.get(&i).is_some_and(|x| x.searched) {
                                        a.set_details(i, info);
                                        a.extras.insert(i, extra);
                                    }
                                    if let Some(extra) = a.extras.get(&i) {
                                        facts::enrich_episodes(&mut rows, extra)
                                    }
                                    a.set_episodes(i, rows);
                                    a.discover(i)
                                }
                                Err(e) => a.detail_note = e,
                            }
                            a.draw_detail();
                            if shown("detail-dialog") {
                                if let Some(row) = doc()
                                    .get_element_by_id(&format!("episode-{}", a.active_episode))
                                {
                                    let _ = row.unchecked_into::<HtmlElement>().focus();
                                }
                            }
                        })
                    });
                }
            }
            Kind::Movie if xtream && !self.details.contains_key(&i) => {
                self.detail_note = "Fiche du film…".into();
                spawn_local(async move {
                    let result = provider::movie(&h.source, &it, &c).await;
                    update(|a| {
                        if a.selected != Some(i) || a.detail_task.as_ref() != Some(&c) {
                            return;
                        }
                        let focus = doc().active_element().map(|el| el.id());
                        match result {
                            Ok((info, extra)) => {
                                a.set_details(i, info);
                                a.extras.insert(i, extra);
                            }
                            Err(_) => {
                                a.detail_note =
                                    "Fiche indisponible. Lecture directe disponible.".into()
                            }
                        }
                        a.discover(i);
                        a.draw_detail();
                        if shown("detail-dialog") {
                            if let Some(el) = focus.and_then(|id| doc().get_element_by_id(&id)) {
                                let _ = el.unchecked_into::<HtmlElement>().focus();
                            }
                        }
                    });
                });
            }
            Kind::Movie => self.discover(i),
            _ => (),
        }
        self.draw_detail();
        self.render();
        if it_kind != Kind::Live {
            popup("detail-dialog");
            if it_kind == Kind::Series {
                if let Some(row) =
                    doc().get_element_by_id(&format!("episode-{}", self.active_episode))
                {
                    let _ = row.unchecked_into::<HtmlElement>().focus();
                }
            } else if doc().get_element_by_id("play").is_some() {
                // The original film sheet gives the play button focus before
                // the asynchronous credits and badges populate the tags row.
                let tags = doc()
                    .query_selector("#details .film-actions")
                    .ok()
                    .flatten()
                    .and_then(|n| n.previous_element_sibling())
                    .filter(|n| n.class_list().contains("tags"));
                if let Some(t) = &tags {
                    attr(t, "style", "height:0;overflow:hidden")
                }
                let _ = element("play").focus();
                if let Some(t) = tags {
                    let _ = t.remove_attribute("style");
                }
            }
        }
    }
    pub fn set_details(&mut self, i: usize, mut info: MovieInfo) {
        if let Some(old) = self.details.get(&i) {
            if info.playback_urls.is_empty() {
                info.playback_urls.clone_from(&old.playback_urls)
            }
            if info.trailer.is_none() {
                info.trailer.clone_from(&old.trailer)
            }
        }
        let it = &self.list.items[i];
        if info.release_date.is_empty() && it.year.is_some() {
            // Keep the same date precedence as the optional online lookup.
            let supplied = |s: &str| dock_core::discovery::title(s).and_then(|(_, y)| y);
            info.release_date = supplied(self.title(i))
                .or_else(|| supplied(&info.original_title))
                .or(it.year)
                .map(|y| y.to_string())
                .unwrap_or_default();
        }
        if info.genre.trim().is_empty() {
            info.genre = it.genre.as_deref().unwrap_or_default().into();
        }
        if info.rating.is_none() {
            info.rating = it.rating_milli.map(|n| n as f32 / 1000.);
        }
        self.terms[i] = fold(&format!(
            "{} {} {} {} {} {} {} {} {} {}",
            it.title,
            it.group,
            it.description,
            it.genre.as_deref().unwrap_or_default(),
            info.original_title,
            info.genre,
            info.cast,
            info.director,
            info.release_date,
            info.description
        ));
        self.details.insert(i, info);
        self.detail_note.clear();
    }
    fn set_episodes(&mut self, i: usize, rows: Vec<Item>) {
        self.detail_note.clear();
        self.episodes = rows;
        let recent = self.me().entry(&self.ids[i]).map(|h| &h.id);
        self.active_episode = self
            .episodes
            .iter()
            .position(|e| Some(&reference(self.alias(), e)) == recent)
            .unwrap_or_default();
        self.season = self
            .episodes
            .get(self.active_episode)
            .map(|it| it.group.clone())
            .unwrap_or_default();
        if self
            .me()
            .followed_series
            .iter()
            .any(|f| f.id == self.ids[i])
        {
            let ids = self
                .episodes
                .iter()
                .map(|it| reference(self.alias(), it))
                .collect();
            self.save_observation(i, ids);
        }
    }
    fn save_observation(&mut self, i: usize, ids: BTreeSet<String>) {
        let Some(n) = self
            .me()
            .followed_series
            .iter()
            .position(|f| f.id == self.ids[i] && f.source == self.alias())
        else {
            return;
        };
        let mut next = self.me().followed_series[n].clone();
        if !next.observe(ids, now()) {
            return;
        }
        let old = std::mem::replace(&mut self.family.me_mut().followed_series[n], next);
        if !self.save() {
            self.family.me_mut().followed_series[n] = old;
        } else {
            self.episode_badge(i);
        }
    }
    // Refresh only the visible followed series in this profile. Requests run
    // sequentially and stop on profile/source changes, just like the Web client.
    pub fn observe_series(&mut self) {
        let Some(h) = self.head.as_ref() else { return };
        let followed: HashSet<_> = self
            .me()
            .followed_series
            .iter()
            .filter(|f| f.source == self.alias())
            .map(|f| &f.id)
            .collect();
        if followed.is_empty() {
            return;
        }
        let indexes: Vec<_> = self
            .ids
            .iter()
            .enumerate()
            .filter(|(i, id)| {
                followed.contains(id)
                    && self.list.items[*i].kind == Kind::Series
                    && self.visible(*i)
            })
            .map(|(i, _)| i)
            .collect();
        let source = h.source.clone();
        let task = ctrl();
        self.follow_task = Some(task.clone());
        spawn_local(async move {
            for i in indexes {
                if task.signal().aborted() {
                    return;
                }
                let Some(item) = APP.with_borrow(|a| {
                    (a.visible(i)
                        && a.selected != Some(i)
                        && a.me().followed_series.iter().any(|f| f.id == a.ids[i]))
                    .then(|| a.list.items[i].clone())
                }) else {
                    continue;
                };
                if let Ok((rows, _, _)) = provider::series(&source, &item, &task).await {
                    update(|a| {
                        if a.follow_task.as_ref() != Some(&task)
                            || a.selected == Some(i)
                            || !a.visible(i)
                        {
                            return;
                        }
                        let ids = rows.iter().map(|it| reference(a.alias(), it)).collect();
                        a.save_observation(i, ids);
                    });
                }
            }
            update(|a| {
                if a.follow_task.as_ref() == Some(&task) {
                    a.follow_task = None;
                }
            });
        });
    }
    // A configured XMLTV schedule has priority. Ask the channel endpoint
    // only after it becomes clear the selected channel is missing.
    pub fn load_selected_guide(&mut self, renew: bool) {
        if self.reading_channel.is_some() {
            return;
        }
        let Some(i) = self
            .selected
            .filter(|&i| self.visible(i) && self.list.items[i].kind == Kind::Live)
        else {
            return;
        };
        let Some(source @ Source::Xtream { .. }) = self.head.as_ref().map(|h| h.source.clone())
        else {
            return;
        };
        if !renew && !self.channel_due(i) {
            self.detail_note = if self.programmes(i).is_empty() {
                self.channel_failure(i)
            } else {
                String::new()
            };
            return;
        }
        let it = self.list.items[i].clone();
        let c = self.detail_task.get_or_insert_with(ctrl).clone();
        self.reading_channel = Some(i);
        if !renew {
            self.detail_note = tr("Guide en cours…");
        }
        spawn_local(async move {
            let data = epg::read_channel(&source, i, &it, &c).await;
            update(|a| {
                if a.selected != Some(i) || a.detail_task.as_ref() != Some(&c) {
                    return;
                }
                a.reading_channel = None;
                a.cache_channel(i, data);
                a.detail_note = a.channel_failure(i);
                a.draw_detail();
                a.grid_redraw();
                a.refresh_query();
            });
        });
    }
    pub fn load_guide(&mut self, url: Option<String>, file: Option<web_sys::File>) {
        cancel(&mut self.guide_task);
        let c = ctrl();
        self.guide_task = Some(c.clone());
        if self.item().is_some_and(|it| it.kind == Kind::Live) {
            self.detail_note = "Chargement du guide…".into();
        }
        let url = if file.is_some() { None } else { url };
        let english = self.language() == "en";
        spawn_local(async move {
            let result = if let Some(f) = file.clone() {
                provider::file(f, provider::MAX_LIST)
                    .await
                    .and_then(|data| dock_core::parse_xmltv_language(&data, english))
            } else if let Some(s) = &url {
                provider::guide(s, &c, english).await
            } else {
                Err("Aucun guide associé.".into())
            };
            update(|a| {
                if a.guide_task.as_ref() != Some(&c) {
                    return;
                }
                a.guide_task = None;
                match result {
                    Ok(g) => {
                        a.epg_loaded = true;
                        a.guide_file = file;
                        a.guide_english = english;
                        a.guide_error = false;
                        a.guide_expires = url.as_ref().map(|_| now() + 3_600_000);
                        a.guide = g;
                        a.guide_day.clear();
                        if a.item().is_some_and(|it| it.kind == Kind::Live) {
                            a.detail_note.clear()
                        }
                        if let Some(url) = url {
                            if let Some(h) = &mut a.head {
                                if h.guide.as_ref() != Some(&url) {
                                    h.guide = Some(url);
                                    a.persist_source();
                                }
                            }
                        }
                        status(&format!(
                            "Guide chargé · {} chaînes",
                            a.guide.schedules.len()
                        ));
                        a.render()
                    }
                    Err(e) => {
                        if url.is_some()
                            && url.as_ref() == a.head.as_ref().and_then(|h| h.guide.as_ref())
                        {
                            a.guide_error = true;
                            a.guide_english = english;
                            a.guide_expires = Some(now() + 60_000);
                            if e.contains("HTTP 429") {
                                a.guide_limit.throttle(now());
                            }
                        }
                        status(&e);
                        if a.item().is_some_and(|it| it.kind == Kind::Live) {
                            a.detail_note = e
                        }
                    }
                }
                if shown("guide-grid") {
                    a.grid_redraw();
                    a.grid_fetch();
                } else {
                    a.load_selected_guide(false);
                }
                a.refresh_query();
                a.draw_detail()
            });
        });
    }
    pub fn programmes(&self, i: usize) -> &[Programme] {
        let xml = self.guide.schedule(&self.list.items[i]);
        if !xml.is_empty() {
            return xml;
        }
        self.channel_listing(i)
            .map(|listing| listing.events.as_slice())
            .unwrap_or_default()
    }
    pub fn replay(&self, i: usize, p: &Programme) -> Option<String> {
        if self.demo() {
            return (p.start < now() / 1000).then(|| "demo:video".into());
        }
        dock_core::replay_url(
            &self.head.as_ref()?.source,
            &self.list.items[i],
            p,
            now() / 1000,
        )
    }
    pub fn draw_detail(&self) {
        let Some(i) = self.selected else { return };
        if !self.visible(i) {
            return;
        }
        let it = &self.list.items[i];
        let id = &self.ids[i];
        let p = self.me();
        let outer = element("details");
        outer.set_text_content(None);
        if it.kind == Kind::Movie {
            self.movie_detail(i, &outer);
            return;
        }
        if it.kind == Kind::Series && !self.episodes.is_empty() {
            self.episode_detail(i, &outer);
            return;
        }
        attr(
            &outer,
            "data-layout",
            if it.kind == Kind::Live {
                "channel"
            } else {
                "show"
            },
        );
        let panel = styled(&outer, "section", "detail-copy", "");
        let header = row(&panel);
        append(&header, "small", &self.group_label(&it.group)).set_class_name("grow");
        button(&header, "dismiss", "×");
        append(&panel, "h2", self.title(i));
        let info = self.details.get(&i);
        if let Some(d) = info {
            let mut facts = [d.release_date.as_str(), &d.genre, &d.director]
                .into_iter()
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect::<Vec<_>>();
            if let Some(r) = d.rating {
                facts.push(format!("★ {r:.1}"))
            }
            append(&panel, "p", &facts.join(" · "));
        }
        let actions = row(&panel);
        let pos = p.resume(id);
        if it.kind != Kind::Series || !self.episodes.is_empty() {
            button(
                &actions,
                "play",
                if pos > 0. {
                    "▶ Reprendre"
                } else if it.kind == Kind::Live {
                    "▶ Direct"
                } else {
                    "▶ Lire"
                },
            )
            .set_class_name("primary");
            if pos > 0. {
                button(
                    &actions,
                    "restart",
                    &format!("↺ {} · {}", tr("Début"), elapsed(pos)),
                );
            }
        }
        button(
            &actions,
            "star",
            if p.fav(id) {
                "★ Favori"
            } else {
                "☆ Favori"
            },
        );
        pressed("star", p.fav(id));
        if it.kind == Kind::Movie || it.kind == Kind::Episode {
            button(
                &actions,
                "mark",
                if p.entry(id).is_some_and(|r| r.completed) {
                    "✓ Vu"
                } else {
                    "Marquer vu"
                },
            );
        }
        if it.kind == Kind::Series {
            let followed = p.followed_series.iter().find(|f| f.id == *id);
            button(
                &actions,
                "follow",
                if followed.is_some() {
                    "✓ Suivie"
                } else {
                    "+ Suivre"
                },
            );
            if followed.is_some_and(|f| !f.new.is_empty()) {
                button(&actions, "read-episodes", "Nouveautés vues");
            }
        }
        button(&actions, "organize", "＋ Ranger");
        if self.admin() {
            button(&actions, "edit", "Modifier");
        }
        if let Some(v) = self.versions.get(&i) {
            let rows: Vec<_> = v.iter().copied().filter(|&j| self.visible(j)).collect();
            if rows.len() > 1 {
                dropdown(&panel, "version", "Version", &[], "");
                for j in rows {
                    add_option("version", &j.to_string(), self.title(j))
                }
                set("version", &i.to_string())
            }
        }
        if !self.detail_note.is_empty() {
            append(&panel, "p", &self.detail_note);
        }
        if !p.preferences.hide_spoilers {
            let desc = self
                .correction(i)
                .and_then(|o| o.synopsis.as_deref())
                .or_else(|| {
                    info.map(|d| d.description.as_str())
                        .filter(|s| !s.is_empty())
                })
                .unwrap_or(&it.description);
            if !desc.is_empty() {
                append(&panel, "p", desc);
            }
        }
        if let Some(info) = info {
            if !info.cast.is_empty() {
                append(&panel, "small", &info.cast);
            }
            if let Some(url) = info.trailer.as_ref().filter(|v| provider::remote(v)) {
                let link = append(&row(&panel), "a", &tr("Bande-annonce ↗"));
                attr(&link, "href", url);
                attr(&link, "target", "_blank");
                attr(&link, "rel", "noopener noreferrer");
            }
        }
        if it.kind == Kind::Live {
            let times = self.programmes(i);
            let t = now() / 1000;
            let guide = row(&panel);
            append(&guide, "h3", &tr("Guide TV")).set_class_name("grow");
            button(&guide, "epg-launch", "Grille des programmes");
            if self.admin() {
                button(&guide, "guide", "XMLTV");
            }
            if times.is_empty() {
                append(&panel, "small", &tr("Aucun programme disponible."));
            } else {
                dropdown(&panel, "day", "Jour", &[], "");
                let mut days = Vec::new();
                for p in times {
                    let d = local_time(p.start, true);
                    if days.last() != Some(&d) {
                        add_option("day", &d, &d);
                        days.push(d)
                    }
                }
                let current = local_time(t, true);
                let on_air = times.iter().position(|p| p.start <= t && t < p.end);
                let day = if days.contains(&self.guide_day) {
                    &self.guide_day
                } else if days.contains(&current) {
                    &current
                } else {
                    &days[0]
                };
                set("day", day);
                let events = with_id(&panel, "div", "programmes", "");
                events.set_class_name("stack");
                for (n, p) in times.iter().enumerate().filter(|(index, p)| {
                    local_time(p.start, true) == *day || (day == &current && on_air == Some(*index))
                }) {
                    let replay = self.replay(i, p).is_some();
                    let current = p.start <= t && t < p.end;
                    let action = if replay {
                        " ↺"
                    } else if current {
                        " ●"
                    } else {
                        ""
                    };
                    let id = format!("program-{n}");
                    let b = button(
                        &events,
                        &id,
                        &format!("{} · {}{action}", local_time(p.start, false), p.title),
                    );
                    pressed(&id, current);
                    if !replay && !current {
                        attr(&b, "disabled", "")
                    }
                    if !self.me().preferences.hide_spoilers && !p.description.is_empty() {
                        append(&b, "small", &p.description);
                    }
                }
            }
        }
    }
}
