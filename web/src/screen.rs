//! Historical Dock layout. Icons are the original static vectors, never provider markup.
use super::*;
use render::test_mode;

pub const ROOMS: [(&str, &str, &str); 6] = [
    ("direct", "TV", "live"),
    ("films", "Films", "movie"),
    ("series", "Séries", "series"),
    ("recherche", "Recherche", "search"),
    ("favoris", "Favoris", "star"),
    ("reglages", "Réglages", "gear"),
];
thread_local! {static ICONS:HashMap<String,String>=serde_json::from_str(include_str!("../assets/icons.json")).unwrap();}
pub fn popup(id: &str) {
    let dialog: web_sys::HtmlDialogElement = element(id).unchecked_into();
    if !dialog.open() {
        let _ = dialog.show_modal();
    }
}
pub fn shown(id: &str) -> bool {
    element(id).has_attribute("open")
}
pub fn shut(id: &str) {
    let dialog: web_sys::HtmlDialogElement = element(id).unchecked_into();
    if dialog.open() {
        dialog.close()
    }
}
pub fn styled(parent: &Element, tag: &str, class: &str, value: &str) -> HtmlElement {
    let node = append(parent, tag, value);
    node.set_class_name(class);
    node
}
fn set_icon(el: &HtmlElement, key: &str) {
    el.set_class_name("symbol");
    attr(el, "aria-hidden", "true");
    ICONS.with(|icons| {
        el.set_inner_html(&icons[if icons.contains_key(key) { key } else { "file" }])
    });
}
pub fn icon(parent: &Element, key: &str) -> HtmlElement {
    let el = append(parent, "i", "");
    set_icon(&el, key);
    el
}
pub fn sign(parent: &Element, id: &str, key: &str, title: &str) -> HtmlElement {
    let b = button(parent, id, "");
    b.set_class_name("sign-key");
    attr(&b, "data-sign", key);
    attr(&b, "title", &tr(title));
    attr(&b, "aria-label", &tr(title));
    icon(&b, key);
    b
}
fn px(el: &HtmlElement, key: &str, n: f64) {
    let _ = el.style().set_property(key, &format!("{n}px"));
}
pub fn scale(zoom: &str) -> f64 {
    match zoom {
        "off" => 0.,
        "light" => 1.,
        "strong" | "large" => 2.1,
        "maximum" => 2.7,
        _ => 1.55,
    }
}
fn mode_name(mode: &str) -> &str {
    match mode {
        "live" => "Télévision",
        "films" => "Cinéma",
        "series" => "Vidéoclub",
        _ => label(mode),
    }
}
fn media_name(mode: &str) -> &str {
    match mode {
        "live" => "chaîne",
        "films" => "film",
        "series" => "série",
        _ => "titre",
    }
}
fn plural(mode: &str, n: usize) -> String {
    let key = media_name(mode);
    format!(
        "{n} {}",
        tr(&format!("{key}{}", if n == 1 { "" } else { "s" }))
    )
}
fn marker(k: Kind) -> &'static str {
    match k {
        Kind::Live => "live",
        Kind::Movie => "movie",
        _ => "series",
    }
}
pub fn dock_item(root: &Element, id: &str, room: &str, title: &str, art: &str) -> HtmlElement {
    let b = with_id(root, "a", id, "");
    b.set_class_name("dock-item");
    if room.is_empty() {
        toggle_class(&b, "dock-shortcut", true)
    } else {
        attr(&b, "data-room", room);
        attr(&b, "draggable", "true")
    }
    attr(&b, "href", &format!("#{room}"));
    attr(&b, "aria-label", title);
    let tile = styled(&b, "span", "dock-tile", "");
    icon(&tile, art);
    styled(&b, "span", "dock-label", title);
    b
}
impl App {
    pub fn install_icons(&self) {
        let nodes = doc().query_selector_all("[data-icon]").unwrap();
        for i in 0..nodes.length() {
            let el: HtmlElement = nodes.get(i).unwrap().unchecked_into();
            set_icon(&el, &el.get_attribute("data-icon").unwrap_or_default());
        }
    }
    pub fn render_clock(&self) {
        let d = Date::new_0();
        let day = [
            "dimanche", "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi",
        ][d.get_day() as usize];
        let month = [
            "janvier",
            "février",
            "mars",
            "avril",
            "mai",
            "juin",
            "juillet",
            "août",
            "septembre",
            "octobre",
            "novembre",
            "décembre",
        ][d.get_month() as usize];
        text(
            "clock",
            &format!("{} {} {} ", tr(day), d.get_date(), tr(month)),
        );
        append(&element("clock"), "b", &local_time(now() / 1000, false));
    }
    pub fn source_name(&self) -> &str {
        if let Some(h) = &self.head {
            if !h.label.is_empty() {
                return &h.label;
            }
            if matches!(h.source, Source::Xtream { .. }) {
                "Xtream Codes"
            } else if self.remote_source() {
                "Lien vidéo ou M3U"
            } else {
                "Vidéo ou M3U"
            }
        } else {
            ""
        }
    }
    pub fn active_kind(&self) -> &str {
        if matches!(self.mode.as_str(), "all" | "stars") && !self.category.is_empty() {
            &self.category
        } else {
            &self.mode
        }
    }
    pub fn wall(&self) {
        ink::clear();
        let body = doc().body().unwrap();
        let pref = self.pref();
        let room = MODES
            .iter()
            .position(|k| *k == self.mode)
            .map(|k| ROOMS[k].0)
            .unwrap_or("accueil");
        self.apply_room(&body, &pref, room);
    }
    pub fn navigate(&mut self, room: &str) {
        self.organizing = false;
        element("side-list").set_text_content(None);
        element("sidebar").set_scroll_top(0);
        if shown("guide-grid") {
            self.close_grid()
        }
        shut("dock-fan");
        let loaded = self.head.is_some();
        let room = if !loaded && room != "settings" {
            "source"
        } else {
            room
        };
        if room != self.mode && !self.mode.is_empty() {
            if matches!(room, "home" | "source") {
                self.back_stack.clear()
            } else {
                self.back_stack.push(self.mode.clone());
                if self.back_stack.len() > 24 {
                    self.back_stack.remove(0);
                }
            }
        }
        let home = room == "home";
        let welcome = room == "source";
        let settings = room == "settings";
        let body = doc().body().unwrap();
        self.mode = room.to_owned();
        toggle_class(&body, "room-home", home || welcome);
        toggle_class(&body, "is-welcome", welcome);
        show("hero", welcome);
        show("home-name", home);
        show("home-bar", home);
        show("home-shelf", home);
        show("settings-view", settings);
        show("workspace", !settings && !home && !welcome);
        show("zones", !settings && !home && !welcome);
        if settings || home || welcome {
            element("list").set_text_content(None);
            self.focused = None;
        }
        if !home {
            element("home-strip").set_text_content(None)
        }
        if !settings {
            element("preferences").set_text_content(None);
            element("settings-side").set_text_content(None);
        }
        self.clear_selection();
        self.wall();
        self.render_dock();
        if settings {
            self.settings_tab = if self.me().is_child { 9 } else { 0 };
            self.settings();
            return;
        }
        if welcome {
            if !self.admin() {
                status("Choisissez un profil adulte pour ouvrir une source.")
            }
            return;
        }
        if matches!(room, "live" | "films" | "series") {
            self.category = room.into();
            self.home_room = room.into()
        }
        if home {
            if !MODES.contains(&self.home_room.as_str()) {
                self.home_room = "live".into()
            }
            text("home-source", self.source_name());
            self.render_clock();
            self.render_home(&self.home_room);
            self.highlight(&self.home_room);
        }
        self.saved_mode = self.mode.clone();
        if self.family.options().last_room != room {
            self.family.options().last_room = room.to_owned();
            self.save();
        }
        self.reset_filters();
        self.filters();
        self.restore_grid();
        if room == "all" {
            let _ = element("search").focus();
        }
    }
    pub fn back(&mut self) {
        if shown("studio") {
            self.close_studio();
            return;
        }
        if shown("dock-fan") {
            self.back_fan();
            return;
        }
        if shown("clip-dialog") {
            self.close_clip();
            return;
        }
        if shown("modal") {
            close();
            return;
        }
        if shown("guide-grid") {
            self.close_grid();
            return;
        }
        for id in ["media-dialog", "filters", "notices"] {
            if shown(id) {
                shut(id);
                return;
            }
        }
        if shown("play-dialog") {
            if shown("detail-dialog") {
                shut("detail-dialog");
                return;
            }
            if !element("episode-panel").hidden() {
                show("episode-panel", false);
                return;
            }
            let episode = self.playing_episode();
            self.stop();
            if self.item().is_some_and(|it| it.kind != Kind::Live) {
                self.draw_detail();
                popup("detail-dialog");
                if let Some(i) = episode.filter(|&i| i < self.episodes.len()) {
                    if let Some(row) = doc()
                        .get_element_by_id(&format!("episode-{i}"))
                        .and_then(|v| v.dyn_into::<HtmlElement>().ok())
                    {
                        let _ = row.focus();
                    }
                }
            }
            self.render();
            return;
        }
        if shown("detail-dialog") {
            self.clear_selection();
            self.render();
            return;
        }
        if shown("source-dialog") {
            self.abort_load();
            self.destination.clear();
            shut("source-dialog");
            return;
        }
        if self.pref().back_dock
            && !matches!(self.mode.as_str(), "home" | "source")
            && self.pref().dock_visible
            && doc()
                .active_element()
                .is_none_or(|el| el.closest("#dock").ok().flatten().is_none())
        {
            if let Some(el) = doc().get_element_by_id(&self.mode) {
                let _ = el.unchecked_into::<HtmlElement>().focus();
                return;
            }
        }
        let room = self.back_stack.pop().unwrap_or_else(|| "home".into());
        let previous = std::mem::take(&mut self.back_stack);
        self.mode.clear();
        self.navigate(&room);
        self.back_stack = previous
    }
    pub fn source_dialog(&mut self, destination: &str) {
        if !self.admin() {
            self.profiles();
            return;
        }
        self.destination = destination.to_owned();
        text("source-result", "");
        self.tab("xtream");
        popup("source-dialog");
    }
    pub fn render_dock(&self) {
        let dock = element("dock");
        dock.set_text_content(None);
        let pref = self.pref();
        for id in &pref.order {
            let Some(idx) = MODES.iter().position(|v| v == id) else {
                continue;
            };
            if doc().get_element_by_id(id).is_some() {
                continue;
            }
            let (room, name, glyph) = ROOMS[idx];
            let title = pref.labels.get(id).cloned().unwrap_or_else(|| tr(name));
            let b = dock_item(&dock, id, room, &title, glyph);
            if self.mode == *id {
                attr(&b, "aria-current", "page")
            }
        }
        self.render_personal_dock(&dock, &pref);
        self.highlight(if self.mode == "home" {
            &self.home_room
        } else {
            ""
        });
        let rect = dock.get_bounding_client_rect();
        if rect.width() > 0. {
            let body = doc().body().unwrap();
            px(&body, "--dock-width", rect.width());
            px(&body, "--dock-height", rect.height());
        }
    }
    pub fn highlight(&self, target: &str) {
        let nodes = element("dock").children();
        let index = (0..nodes.length()).find(|&n| nodes.item(n).is_some_and(|v| v.id() == target));
        let p = self.pref();
        let home = matches!(self.mode.as_str(), "source" | "home");
        let strength = if device::name(&p) == "fluid" {
            0.
        } else {
            scale(&p.zoom) * if home { 0.36 } else { 0.42 }
        };
        for n in 0..nodes.length() {
            let el: HtmlElement = nodes.item(n).unwrap().unchecked_into();
            let distance = index.map_or(1., |i| (n.abs_diff(i) as f64 / 2.2).min(1.));
            let size = 1. + strength * (1. + (std::f64::consts::PI * distance).cos()) / 2.;
            let _ = el
                .style()
                .set_property("--dock-scale", &format!("{size:.4}"));
            toggle_class(&el, "magnified", index == Some(n));
        }
    }
    pub fn describe_tile(&self, el: &Element) {
        let strip = element("home-strip");
        let id = el.id();
        if strip.get_attribute("data-hovered").as_deref() == Some(&id) {
            return;
        }
        attr(&strip, "data-hovered", &id);
        attr(&strip, "data-last", &id);
        toggle_class(&element("home-name"), "of-tile", true);
        let title = el.get_attribute("aria-label").unwrap_or_default();
        text("room-title", &title);
        text("room-story", "");
        if id.starts_with("search-again-") {
            text("room-line", "Refaire cette recherche");
        } else if id.starts_with("home-page-") {
            text("room-line", "Réglages");
        } else if let Some(i) = id
            .strip_prefix("tile-")
            .and_then(|v| v.rsplit('-').next()?.parse().ok())
            .filter(|&i| self.visible(i))
        {
            let facts = self.facts(i);
            text(
                "room-line",
                if facts.is_empty() {
                    &self.list.items[i].group
                } else {
                    &facts
                },
            );
            text("room-story", self.summary(i));
        }
    }
    pub fn render_home(&self, room: &str) {
        if self.mode != "home" {
            return;
        }
        let stage = element("home-shelf");
        let strip = element("home-strip");
        let _ = strip.remove_attribute("data-hovered");
        toggle_class(&element("home-name"), "of-tile", false);
        strip.set_text_content(None);
        let favorites = (room == "stars").then(|| {
            self.me()
                .portable_state
                .favorite_lists
                .iter()
                .flat_map(|list| list.ids.iter())
                .collect::<HashSet<_>>()
        });
        let rows: Vec<_> = self
            .list
            .items
            .iter()
            .enumerate()
            .filter(|(i, it)| {
                test_mode(room, it)
                    && self.visible(*i)
                    && favorites
                        .as_ref()
                        .is_none_or(|ids| ids.contains(&self.ids[*i]))
            })
            .map(|(i, _)| i)
            .collect();
        text(
            "room-title",
            if room == "live" {
                "Télévision"
            } else {
                label(room)
            },
        );
        let line = match room {
            "settings" => tr("Sources, interface, dock et lecture"),
            "all" => tr(match self.category.as_str() {
                "films" => "Rechercher un film",
                "series" => "Rechercher une série",
                _ => "Rechercher une chaîne",
            }),
            "stars" => {
                let mut lists = HashSet::from(["Favoris"]);
                let mut titles = favorites.unwrap_or_default();
                for list in &self.me().portable_state.favorite_lists {
                    lists.insert(&list.name);
                }
                for folder in &self.me().portable_state.dock_sections {
                    titles.extend(folder.ids.iter());
                }
                format!(
                    "{} {} · {}",
                    lists.len(),
                    tr(if lists.len() == 1 { "liste" } else { "listes" }),
                    plural(room, titles.len())
                )
            }
            "live" => format!("{}{}", plural(room, rows.len()), tr(" en direct")),
            _ => plural(room, rows.len()),
        };
        text("room-line", &line);
        text("room-story", "");
        let probe = append(&doc().body().unwrap(), "i", "");
        probe
            .style()
            .set_css_text("position:absolute;visibility:hidden;width:calc(500 * var(--s))");
        let u = (probe.get_bounding_client_rect().width() / 1000.).max(0.5);
        probe.remove();
        let top = element("home-bar").get_bounding_client_rect().bottom();
        let dock = element("dock");
        let foot = dock.get_bounding_client_rect().top();
        let tile = dock
            .query_selector(".dock-tile")
            .ok()
            .flatten()
            .map_or(0., |e| {
                e.unchecked_into::<HtmlElement>().offset_height() as f64
            });
        let foot = foot.min(foot + 20. * u - tile * 0.36 * scale(&self.pref().zoom));
        let room_height = foot - top - (22. + 8. + 158. + 26. + 52.) * u;
        let h = (430. * u).min(room_height);
        let display = h >= 190. * u;
        show("home-shelf", display);
        let headline = element("home-name");
        toggle_class(&headline, "over-shelf", display);
        if !display {
            headline.style().set_css_text("");
            return;
        }
        let y = top + 8. * u + (room_height - h).max(0.) * 0.4;
        px(&headline, "top", y);
        px(&headline, "height", 158. * u);
        px(&stage, "top", y + 184. * u);
        let cover = h.round();
        let line = ((cover - 26. * u) / 2.).floor();
        let small = ((line - 49.25 * u) * 16. / 9.).round();
        let double = small >= 250. * u;
        let screen_height = if double {
            line
        } else {
            cover.min(284. * u).floor()
        };
        let screen_width = if double {
            small
        } else {
            ((screen_height - 60.8 * u) * 16. / 9.).round()
        };
        for (k, value) in [
            ("--cover-w", (cover * 2. / 3.).round()),
            ("--cover-h", cover),
            ("--screen-w", screen_width),
            ("--screen-h", screen_height),
            ("--plate-w", small.max(250. * u).round()),
            ("--plate-h", line),
            ("--u", u),
        ] {
            px(&stage, k, value)
        }
        let _ = stage
            .style()
            .set_property("--screen-text", if double { "1" } else { "1.28" });
        self.home_groups(&strip, room, &rows, double);
        if strip.child_element_count() == 0 {
            show("home-shelf", false);
            toggle_class(&headline, "over-shelf", false);
            headline.style().set_css_text("")
        }
    }
    pub fn face(&self, b: &Element, i: usize, class: &str, channel: Option<usize>) {
        let it = &self.list.items[i];
        let id = &self.ids[i];
        let s = styled(b, "span", &format!("sleeve {class}"), "");
        icon(
            &s,
            if it.kind == Kind::Series {
                "movie"
            } else {
                marker(it.kind)
            },
        );
        append(&s, "strong", self.title(i));
        styled(&s, "span", "saved-star", "★");
        toggle_class(b, "is-favorite", self.me().fav(id));
        let art = self
            .correction(i)
            .and_then(|c| c.artwork.as_ref())
            .unwrap_or(&it.logo);
        let art = if provider::remote(art) {
            art
        } else {
            self.extras.get(&i).map_or(art, |e| &e.art)
        };
        let settings = self.family.options.get(&self.me().id);
        let fallback = if !self.demo()
            && self.admin()
            && settings.is_some_and(|o| o.logos && o.online_logos)
        {
            logos::address(it).filter(|url| url != art && logos::available(url))
        } else {
            None
        };
        let primary = if settings.is_none_or(|o| o.logos) && logos::available(art) {
            Some(art.as_str())
        } else {
            None
        };
        if let Some(art) = primary.or(fallback.as_deref()) {
            let img = append(&s, "img", "");
            attr(&img, "alt", "");
            attr(&img, "loading", "lazy");
            attr(&img, "decoding", "async");
            attr(&img, "referrerpolicy", "no-referrer");
            if let Some(alternate) = fallback.as_deref().filter(|f| *f != art) {
                attr(&img, "data-alternative", alternate)
            }
            attr(&img, "src", art);
            toggle_class(&s, "pictured", true);
        }
        if self.demo() && settings.is_none_or(|o| o.logos) && it.kind != Kind::Live {
            let cover = it
                .id
                .strip_prefix("demo-film-")
                .map_or_else(|| "series".into(), |n| format!("film-{n}"));
            attr(&s, "data-demo", &cover);
        }
        if let Some(n) = channel {
            let number = it.channel_number.map_or(n, |v| v as usize);
            styled(&s, "span", "channel-no", &number.to_string());
        }
        if let Some(v) = self.versions.get(&i) {
            let count = v.iter().filter(|&&j| self.visible(j)).count();
            if count > 1 {
                styled(&s, "span", "version-count", &format!("{count} versions"));
            }
        }
        if let Some(h) = self.me().entry(id) {
            if h.completed {
                styled(&s, "span", "channel-no", "✓");
            }
            if h.duration > 0. && h.resume() > 0. {
                let bar = append(&s, "progress", "");
                attr(&bar, "max", &h.duration.to_string());
                attr(&bar, "value", &h.seconds.to_string());
            }
        }
    }
    pub fn facts(&self, i: usize) -> String {
        if self.demo() {
            return match self.list.items[i].kind {
                Kind::Movie => format!(
                    "{} · 1 h 48 · {}",
                    if i % 4 == 1 { "1994" } else { "2011" },
                    tr("Aventure · Drame")
                ),
                Kind::Series => format!("2014 · {}", tr("Drame")),
                _ => String::new(),
            };
        }
        let it = &self.list.items[i];
        let fallback = MovieInfo {
            release_date: it.year.map(|v| v.to_string()).unwrap_or_default(),
            genre: it.genre.as_deref().unwrap_or_default().into(),
            rating: it.rating_milli.map(|n| n as f32 / 1000.),
            ..Default::default()
        };
        let info = self.details.get(&i).unwrap_or(&fallback);
        let mut facts = [info.release_date.as_str(), &info.genre]
            .into_iter()
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>();
        if let Some(n) = info.rating {
            facts.push(format!("★ {n:.1}"))
        }
        if let Some(extra) = self.extras.get(&i) {
            facts.extend(extra.tags.iter().cloned())
        }
        facts.join(" · ")
    }
    fn summary(&self, i: usize) -> &str {
        if self.me().preferences.hide_spoilers {
            return "";
        }
        self.correction(i)
            .and_then(|o| o.synopsis.as_deref())
            .or_else(|| {
                self.details
                    .get(&i)
                    .map(|d| d.description.as_str())
                    .filter(|s| !s.is_empty())
            })
            .unwrap_or(&self.list.items[i].description)
    }
    pub fn banner(&self, i: usize) {
        if !matches!(self.mode.as_str(), "films" | "series") {
            show("banner", false);
            return;
        }
        self.backdrop(i);
        let b = element("banner");
        b.set_text_content(None);
        show("banner", true);
        styled(
            &b,
            "p",
            "eyebrow",
            &self.group_label(&self.list.items[i].group),
        );
        append(&b, "h2", self.title(i));
        append(&b, "p", &self.facts(i));
        styled(&b, "p", "synopsis", self.summary(i));
    }
    pub fn movie_detail(&self, i: usize, panel: &HtmlElement) {
        attr(panel, "data-layout", "film");
        let it = &self.list.items[i];
        let id = &self.ids[i];
        let p = self.me();
        let top = styled(panel, "div", "detail-top", "");
        sign(&top, "dismiss", "back", "Retour");
        sign(&top, "more-title", "ellipsis", "Options du titre");
        styled(&top, "span", "badge orange", &tr("Cinéma"));
        let content = styled(panel, "section", "detail-copy", "");
        append(&content, "h1", self.title(i));
        let tags = styled(&content, "div", "tags", "");
        for tag in self.facts(i).split(" · ").filter(|s| !s.is_empty()) {
            styled(&tags, "span", "badge", tag);
        }
        if p.entry(id).is_some_and(|h| h.completed) {
            styled(&tags, "span", "badge", "✓ Vu");
        }
        if p.resume(id) > 0. {
            styled(
                &tags,
                "span",
                "badge",
                &format!("↺ {}", elapsed(p.resume(id))),
            );
        }
        let actions = styled(&content, "div", "inline film-actions", "");
        let primary = styled(&actions, "div", "detail-primary-actions", "");
        let btn = sign(
            &primary,
            "play",
            "play",
            if p.resume(id) > 0. {
                "Reprendre"
            } else {
                "Voir le film"
            },
        );
        toggle_class(&btn, "accent", true);
        let fav = sign(&primary, "star", "star", "Favoris");
        toggle_class(&fav, "favorite-control", true);
        pressed("star", p.fav(id));
        toggle_class(&fav, "active", p.fav(id));
        sign(&actions, "description", "list", "Description complète");
        let slot = styled(&actions, "div", "film-action-slot", "");
        let info = self.details.get(&i);
        self.clip_button(&slot, i, false);
        if !self.detail_note.is_empty() {
            append(&content, "p", &self.detail_note);
        }
        if let Some(v) = self.versions.get(&i) {
            dropdown(&content, "version", "Version", &[], "");
            for &j in v.iter().filter(|&&j| self.visible(j)) {
                add_option("version", &j.to_string(), self.title(j))
            }
            set("version", &i.to_string())
        }
        let summary = self.summary(i);
        if !summary.is_empty() {
            let synopsis = styled(&content, "section", "film-synopsis", "");
            styled(&synopsis, "h3", "eyebrow", &tr("Synopsis"));
            let text = append(&synopsis, "p", summary);
            let _ = text.style().set_property("-webkit-line-clamp", "17");
            if let Some(extra) = self.extras.get(&i).filter(|x| !x.source.is_empty()) {
                append(&synopsis, "small", &extra.source);
            }
        }
        let poster = styled(panel, "aside", "detail-poster", "");
        self.face(&poster, i, "", None);
        let credits = styled(panel, "section", "credits", "");
        let demo = it.id == "demo-film-0";
        let director = if demo {
            "Alexandre Laurent"
        } else {
            info.map(|d| d.director.as_str()).unwrap_or_default()
        };
        if !director.is_empty() {
            append(
                &credits,
                "p",
                &format!("{}   {director}", tr("Réalisation")),
            );
        }
        if demo {
            append(&credits, "p", &tr("Production   Marion Dumas"));
        }
        let cast = if demo {
            "Camille Morel, Gabriel Martin, Louise Perrin"
        } else {
            info.map(|d| d.cast.as_str()).unwrap_or_default()
        };
        if !cast.is_empty() {
            let h = styled(&credits, "div", "film-cast-heading", "");
            styled(&h, "h3", "eyebrow", &tr("Distribution"));
            let r = styled(&credits, "div", "cast-row", "");
            for (n, who) in cast.split(',').map(str::trim).take(16).enumerate() {
                let v = append(&r, "div", "");
                let initials = who
                    .split_whitespace()
                    .filter_map(|s| s.chars().next())
                    .take(2)
                    .collect::<String>()
                    .to_uppercase();
                let portrait = styled(&v, "div", "cast-photo", &initials);
                if let Some(extra) = self.extras.get(&i) {
                    if let Some(url) = extra.credits.get(who).filter(|_| self.pref().logos) {
                        let img = append(&portrait, "img", "");
                        attr(&img, "loading", "lazy");
                        attr(&img, "alt", "");
                        attr(&img, "referrerpolicy", "no-referrer");
                        attr(&img, "src", url);
                    }
                }
                append(&v, "strong", who);
                if let Some(role) = self.extras.get(&i).and_then(|x| x.roles.get(who)) {
                    append(&v, "small", role);
                }
                if demo {
                    append(
                        &v,
                        "small",
                        &tr(["La projectionniste", "Le musicien", "L’ancienne comédienne"][n]),
                    );
                }
            }
        }
    }
    pub fn version(&mut self, n: usize) {
        let Some(i) = self.selected else { return };
        let Some(rows) = self.versions.get(&i) else {
            return;
        };
        if !rows.contains(&n) || !self.visible(n) {
            return;
        }
        let Some(key) = version_key(self.alias(), &self.list.items[i]) else {
            return;
        };
        self.family
            .options()
            .versions
            .insert(key, self.ids[n].clone());
        self.save();
        self.filter();
        self.open(n)
    }
    pub fn description(&self) {
        let Some(i) = self.selected else { return };
        let root = dialog(self.title(i));
        let info = self.details.get(&i);
        if let Some(name) = info
            .map(|m| &m.original_title)
            .filter(|n| !n.is_empty() && n.as_str() != self.title(i))
        {
            append(&root, "p", name);
        }
        append(&root, "p", &self.facts(i));
        let summary = self.summary(i);
        if !summary.is_empty() {
            append(&root, "p", summary);
        }
        if let Some(m) = info {
            for (key, value) in [("Réalisation", &m.director), ("Distribution", &m.cast)] {
                if !value.is_empty() {
                    append(&root, "h3", &tr(key));
                    append(&root, "p", value);
                }
            }
        }
        button(&root, "organize", "Ranger ce titre");
    }
    pub fn more_title(&self) {
        let Some(i) = self.selected else { return };
        let root = dialog(self.title(i));
        if let Some(v) = self.versions.get(&i) {
            dropdown(&root, "choose-version", "Version", &[], "");
            for &j in v.iter().filter(|&&j| self.visible(j)) {
                add_option("choose-version", &j.to_string(), self.title(j))
            }
            set("choose-version", &i.to_string());
            button(&root, "accept-version", "Employer cette version");
        }
        if self.list.items[i].kind == Kind::Series {
            let followed = self
                .me()
                .followed_series
                .iter()
                .find(|f| f.id == self.ids[i]);
            button(
                &root,
                "follow",
                if followed.is_some() {
                    "Ne plus suivre la série"
                } else {
                    "Suivre la série"
                },
            );
            if followed.is_some_and(|f| !f.new.is_empty()) {
                button(&root, "read-episodes", "Nouveautés vues");
            }
        } else {
            button(&root, "restart", "Reprendre depuis le début");
            button(
                &root,
                "mark",
                if self.me().entry(&self.ids[i]).is_some_and(|h| h.completed) {
                    "Retirer la marque Vu"
                } else {
                    "Marquer vu"
                },
            );
        }
        if self.admin() {
            button(&root, "edit", "Modifier");
        }
        button(&root, "organize", "Ranger ce titre");
    }
}

pub(super) fn side_row(
    root: &Element,
    id: &str,
    image: &str,
    title: &str,
    count: Option<usize>,
    selected: bool,
    class: &str,
) {
    let b = button(root, id, "");
    b.set_class_name(&format!("side-row {class}"));
    icon(&b, image);
    attr(&append(&b, "span", title), "title", title);
    if let Some(n) = count {
        append(&b, "small", &n.to_string());
    }
    if selected {
        toggle_class(&b, "selected", true);
        icon(&b, "check");
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Grid {
    pub lanes: usize,
    pub width: f64,
    pub height: f64,
    pub gap: f64,
    pub dy: f64,
}
/// Choose the densest complete rows close to the size specified in the original CSS.
pub fn grid(
    width: f64,
    height: f64,
    columns: usize,
    gap: f64,
    ratio: f64,
    labels: f64,
    horizontal: bool,
) -> Grid {
    let c = columns.clamp(1, 20);
    let asked = ((width - (c - 1) as f64 * gap) / (c as f64)).max(36.);
    let tall = asked * ratio + labels;
    if horizontal {
        let lanes = (((height + gap) / (tall + gap)).floor() as usize).clamp(1, 20);
        let size = ((height - (lanes - 1) as f64 * gap) / lanes as f64).max(36.);
        return Grid {
            lanes,
            width: ((size - labels) / ratio).max(36.),
            height: size,
            gap,
            dy: gap,
        };
    }
    let dy = gap.max((tall * 0.055).min(height * 0.03));
    let layout = |n: usize, rows: f64, tile: f64| {
        let h = tile * ratio + labels;
        Grid {
            lanes: n,
            width: tile,
            height: h,
            gap: if n > 1 {
                gap.max((width - n as f64 * tile) / (n - 1) as f64)
            } else {
                gap
            },
            dy: dy.max((height - rows * h) / (rows + 1.)),
        }
    };
    let mut best = layout(
        c,
        ((height - dy) / (tall + dy) + 1e-9).floor().max(1.),
        asked,
    );
    let mut score = 0.;
    for n in c.saturating_sub(2).max(1)..=(c + 3).min(20) {
        for rows in 1..=24 {
            let rows = rows as f64;
            let across = (width - (n - 1) as f64 * gap) / n as f64;
            let down = ((height - (rows + 1.) * dy) / rows - labels) / ratio;
            let tile = across.min(down).min(asked * 1.24);
            if tile < asked * 0.78 {
                continue;
            }
            let candidate = layout(n, rows, tile);
            if (if n > 1 {
                candidate.gap - gap
            } else {
                width - tile
            }) > asked * 0.14
            {
                continue;
            }
            let area = n as f64 * rows * tile * tile;
            if area > score + 1e-9 {
                score = area;
                best = candidate
            }
        }
    }
    best
}
impl App {
    pub fn sidebar(&self) {
        let root = element("side-list");
        let query = doc()
            .get_element_by_id("category-search")
            .map(|_| val("category-search"))
            .unwrap_or_default();
        root.set_text_content(None);
        let mode = self.active_kind();
        let shelf = val("shelf");
        let group = val("group");
        text(
            "side-title",
            if self.mode == "live" {
                "Télévision"
            } else {
                label(&self.mode)
            },
        );
        let mut visible = HashSet::new();
        let mut favorites = [0; 3];
        let total = self.groups.iter().map(|(_, n)| n).sum();
        for (i, it) in self.list.items.iter().enumerate() {
            if !self.visible(i) {
                continue;
            }
            if self.me().fav(&self.ids[i]) {
                favorites[match it.kind {
                    Kind::Live => 0,
                    Kind::Movie => 1,
                    _ => 2,
                }] += 1;
            }
            if self.mode == "stars" {
                visible.insert(&self.ids[i]);
            }
        }
        if matches!(self.mode.as_str(), "stars" | "all") {
            let stars = self.mode == "stars";
            for (n, (key, name)) in [
                ("live", if stars { "Chaînes TV" } else { "Chaînes" }),
                ("films", "Films"),
                ("series", "Séries"),
            ]
            .into_iter()
            .enumerate()
            {
                if stars {
                    styled(&root, "h3", "eyebrow", &tr(name));
                    side_row(
                        &root,
                        &format!("kind-{key}"),
                        "star",
                        &tr("Favoris"),
                        Some(favorites[n]),
                        mode == key && shelf.is_empty(),
                        "starred",
                    );
                    for (j, l) in self
                        .me()
                        .portable_state
                        .favorite_lists
                        .iter()
                        .enumerate()
                        .filter(|(_, l)| {
                            l.is_default != Some(true)
                                && l.kind.as_deref() == Some(["live", "movie", "series"][n])
                        })
                    {
                        let count = l.ids.iter().filter(|id| visible.contains(id)).count();
                        self.personal_row(&root, j, l, shelf == format!("f{j}"), count);
                    }
                    side_row(
                        &root,
                        &format!("new-list-{key}"),
                        "plus",
                        &tr("Nouvelle liste"),
                        None,
                        false,
                        "function",
                    );
                } else {
                    side_row(
                        &root,
                        &format!("kind-{key}"),
                        ROOMS[n].2,
                        &tr(name),
                        None,
                        mode == key,
                        "function",
                    )
                }
            }
            if !stars {
                side_row(
                    &root,
                    "clear-search",
                    "refresh",
                    &tr("Effacer la recherche"),
                    None,
                    false,
                    "function",
                )
            }
            if stars && !self.me().portable_state.dock_sections.is_empty() {
                styled(&root, "h3", "eyebrow", &tr("Dock"));
                for (n, f) in self.me().portable_state.dock_sections.iter().enumerate() {
                    let name = if f.id == "shortcuts" && f.name == "Raccourcis" {
                        tr(&f.name)
                    } else {
                        f.name.clone()
                    };
                    side_row(
                        &root,
                        &format!("shelf-dock-{n}"),
                        if f.symbol.as_deref() == Some("star") {
                            "star"
                        } else {
                            "folder"
                        },
                        &name,
                        Some(f.ids.iter().filter(|id| visible.contains(id)).count()),
                        shelf == format!("d{n}"),
                        "starred",
                    )
                }
            }
            return;
        }
        let search = with_id(&root, "input", "category-search", "");
        attr(&search, "type", "search");
        attr(&search, "placeholder", &tr("Filtrer les catégories"));
        attr(&search, "aria-label", &tr("Filtrer les catégories"));
        set("category-search", &query);
        let live = mode == "live";
        if self.region_counts.len() > 1 {
            let region = button(&root, "regions", "");
            region.set_class_name("region");
            attr(&region, "aria-haspopup", "dialog");
            icon(&region, "globe");
            let name = self.show_region();
            append(&region, "span", &name);
            let extra = val("locale").matches(',').count();
            if extra > 0 {
                append(&region, "b", &format!("+{extra}"));
            }
            attr(&append(&region, "i", "⌄"), "aria-hidden", "true");
        }
        side_row(
            &root,
            "everything",
            "grid",
            &tr(if live {
                "Toutes les chaînes"
            } else if mode == "series" {
                "Toutes les séries"
            } else {
                "Tous les films"
            }),
            Some(total),
            group.is_empty() && shelf.is_empty(),
            "function",
        );
        side_row(
            &root,
            "only-stars",
            "star",
            &tr("Favoris"),
            Some(
                favorites[match mode {
                    "live" => 0,
                    "films" => 1,
                    _ => 2,
                }],
            ),
            shelf == "favorites",
            "function starred",
        );
        if mode == "films" {
            side_row(
                &root,
                "resume",
                "clock",
                &tr("À reprendre"),
                None,
                shelf == "continue",
                "function",
            )
        }
        self.category_controls(&root);
    }
    pub fn render(&self) {
        self.stop_preview();
        if self.mode == "home" {
            self.render_home(&self.home_room);
            return;
        }
        if matches!(self.mode.as_str(), "source" | "settings") {
            return;
        }
        self.sidebar();
        self.update_list_pin();
        let mode = self.active_kind();
        let live = mode == "live";
        let n = self.matches.len();
        text(
            "heading",
            if self.mode == "all" {
                "Recherche"
            } else if self.mode == "stars" {
                "Favoris"
            } else {
                mode_name(mode)
            },
        );
        if self.mode == "stars" {
            let subtitle = match mode {
                "live" => "Chaînes TV",
                "series" => "Séries",
                "films" => "Films",
                _ => "Tous",
            };
            let title = self
                .current_list()
                .map(|n| self.me().portable_state.favorite_lists[n].name.clone())
                .unwrap_or_else(|| tr("Favoris"));
            text("heading", &format!("{} · {}", title, tr(subtitle)));
        }
        text(
            "count",
            &format!("{} · {}", plural(mode, n), tr(self.source_name())),
        );
        attr(
            &element("search"),
            "placeholder",
            &tr(match mode {
                "live" => "Rechercher une chaîne",
                "films" => "Rechercher un film",
                "series" => "Rechercher une série",
                _ => "Rechercher",
            }),
        );
        show("layout", !live);
        let guide_sidebar = self.mode == "live" && (device::tv() || self.pref().remote);
        show("epg-open", guide_sidebar);
        toggle_class(&element("sidebar"), "guide-column", guide_sidebar);
        toggle_class(&element("side-list"), "guide-scopes", guide_sidebar);
        show("epg-find", live && self.mode == "all");
        if let Some(&i) = self.matches.first() {
            self.banner(i)
        } else {
            ink::clear();
            show("banner", false)
        }
        let list = element("list");
        list.set_text_content(None);
        let class = if live { "channels" } else { "posters" };
        let pref = self.pref();
        text(
            "axis-label",
            if pref.horizontal {
                "Horizontal"
            } else {
                "Vertical"
            },
        );
        pressed("axis", pref.horizontal);
        if n == 0 {
            list.set_class_name(&format!("media-grid {class} empty-grid"));
            for name in [
                "role",
                "aria-label",
                "data-scroll-axis",
                "data-catalog-lanes",
                "data-grid",
                "style",
            ] {
                let _ = list.remove_attribute(name);
            }
            icon(&list, "search");
            let query = val("search");
            let query = query.trim();
            let title = if !query.is_empty() {
                tr("Rien pour « %@ »").replace("%@", query)
            } else {
                tr(if self.mode == "stars" {
                    "Aucun favori"
                } else {
                    "Aucun titre"
                })
            };
            append(&list, "h2", &title);
            append(
                &list,
                "p",
                &tr(if query.is_empty() {
                    "Choisissez une autre catégorie ou une autre source."
                } else {
                    "Essayez un autre mot, ou cherchez ailleurs dans la colonne."
                }),
            );
            return;
        }
        let horizontal = pref.horizontal;
        list.set_class_name(&format!("media-grid {class} continuous-grid"));
        attr(&list, "role", "listbox");
        attr(
            &list,
            "aria-label",
            &element("heading").text_content().unwrap_or_default(),
        );
        attr(
            &list,
            "data-scroll-axis",
            if horizontal { "horizontal" } else { "vertical" },
        );
        list.style().set_css_text(if horizontal {
            "overflow:auto hidden"
        } else {
            "overflow:hidden auto"
        });
        let width = list.client_width().max(1) as f64;
        let height = list.client_height().max(1) as f64;
        let style = window().get_computed_style(&list).unwrap().unwrap();
        let css = |name: &str| {
            style
                .get_property_value(name)
                .unwrap_or_default()
                .trim()
                .trim_end_matches("px")
                .parse::<f64>()
                .unwrap_or_default()
        };
        let gap = css("gap");
        let probe = styled(&list, "button", "media-item", "");
        let font = window()
            .get_computed_style(&probe)
            .ok()
            .flatten()
            .and_then(|style| style.get_property_value("font-size").ok())
            .and_then(|v| v.trim_end_matches("px").parse::<f64>().ok())
            .unwrap_or_else(|| css("font-size"));
        probe.remove();
        let cols = css("--catalog-columns") as usize;
        let mut g = grid(
            width,
            height,
            cols,
            gap,
            if live { 9. / 16. } else { 1.5 },
            if live { font * 3.2 } else { 0. },
            horizontal,
        );
        if pref.layout == "list" {
            g = Grid {
                lanes: 1,
                width,
                height: font * 5.2,
                gap,
                dy: gap,
            }
        }
        let strips = n.div_ceil(g.lanes) as f64;
        let extent = styled(&list, "div", "catalog-extent", "");
        attr(&extent, "aria-hidden", "true");
        px(
            &extent,
            "width",
            if horizontal {
                width.max(strips * (g.width + g.gap) - g.gap)
            } else {
                width
            },
        );
        px(
            &extent,
            "height",
            if horizontal {
                height
            } else {
                height.max(g.dy + strips * (g.height + g.dy))
            },
        );
        attr(&list, "data-catalog-lanes", &g.lanes.to_string());
        attr(
            &list,
            "data-grid",
            &format!("{},{},{},{},{}", g.lanes, g.width, g.height, g.gap, g.dy),
        );
        self.grid_window();
    }
    pub fn grid_window(&self) {
        let list = element("list");
        if self.matches.is_empty() || !list.class_list().contains("continuous-grid") {
            return;
        }
        let horizontal = list.get_attribute("data-scroll-axis").as_deref() == Some("horizontal");
        let data = list.get_attribute("data-grid").unwrap_or_default();
        let parts: Vec<f64> = data.split(',').filter_map(|s| s.parse().ok()).collect();
        let [lanes, w, h, dx, dy] = parts[..] else {
            return;
        };
        let lanes = lanes as usize;
        let total = self.matches.len();
        let (offset, stride, viewport) = if horizontal {
            (list.scroll_left(), w + dx, list.client_width())
        } else {
            (list.scroll_top(), h + dy, list.client_height())
        };
        let start = ((offset as f64 / stride).floor() as usize).saturating_sub(2) * lanes;
        let end = ((((offset + viewport) as f64 / stride).ceil() as usize + 2) * lanes).min(total);
        let cells = list.children();
        for k in (1..cells.length()).rev() {
            let Some(el) = cells.item(k) else { continue };
            let index = el
                .get_attribute("data-catalog-index")
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or_default();
            if !(start..end).contains(&index) && doc().active_element().as_ref() != Some(&el) {
                el.remove()
            }
        }
        let live = self.active_kind() == "live";
        let compact = self.pref().layout == "list";
        for n in start..end {
            let i = self.matches[n];
            let id = format!("row-{i}");
            if doc().get_element_by_id(&id).is_some() {
                continue;
            }
            let it = &self.list.items[i];
            let b = button(&list, &id, "");
            b.set_class_name("media-item");
            attr(&b, "role", "option");
            attr(&b, "data-catalog-id", &it.id);
            attr(&b, "aria-setsize", &total.to_string());
            attr(&b, "data-catalog-index", &n.to_string());
            attr(&b, "aria-posinset", &(n + 1).to_string());
            attr(
                &b,
                "aria-selected",
                if self.focused == Some(i) || self.focused.is_none() && n == 0 {
                    "true"
                } else {
                    "false"
                },
            );
            attr(&b, "aria-label", self.title(i));
            let column = if horizontal { n / lanes } else { n % lanes };
            let r = if horizontal { n % lanes } else { n / lanes };
            px(&b, "left", column as f64 * (w + dx));
            px(
                &b,
                "top",
                if horizontal { 0. } else { dy } + r as f64 * (h + dy),
            );
            px(&b, "width", w);
            px(&b, "height", h);
            if !live && !compact {
                attr(&b, "data-color", &(i % 7).to_string());
            }
            self.face(&b, i, "", live.then_some(n + 1));
            if live || compact {
                append(&b, "strong", self.title(i));
                append(&b, "small", &self.group_label(&it.group));
            }
            if compact {
                toggle_class(&b, "compact-row", true)
            }
        }
    }
    pub fn focus_item(&mut self, i: usize) {
        if !self.visible(i) {
            return;
        }
        if self.focused.is_none() {
            if let Ok(Some(el)) = doc().query_selector("#list [aria-selected=true]") {
                attr(&el, "aria-selected", "false")
            }
        }
        if let Some(previous) = self.focused {
            if let Some(el) = doc().get_element_by_id(&format!("row-{previous}")) {
                attr(&el, "aria-selected", "false")
            }
        }
        self.focused = Some(i);
        if let Some(el) = doc().get_element_by_id(&format!("row-{i}")) {
            attr(&el, "aria-selected", "true")
        }
        self.banner(i);
        self.schedule_preview(i);
    }
}
