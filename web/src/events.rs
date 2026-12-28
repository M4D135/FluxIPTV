use super::*;
pub const ACTIONS: [(&str, &str); 16] = [
    ("up", "Haut"),
    ("down", "Bas"),
    ("left", "Gauche"),
    ("right", "Droite"),
    ("select", "Valider"),
    ("back", "Retour"),
    ("zones", "Changer de zone"),
    ("playPause", "Lecture / pause"),
    ("home", "Accueil"),
    ("live", "TV"),
    ("films", "Films"),
    ("series", "Séries"),
    ("stars", "Favoris"),
    ("all", "Recherche"),
    ("settings", "Réglages"),
    ("dock", "Dock"),
];
fn index(id: &str, prefix: &str) -> Option<usize> {
    id.strip_prefix(prefix)?.parse().ok()
}
fn target(event: &Event) -> Option<Element> {
    event.target()?.dyn_into().ok()
}
fn target_button(e: &Event) -> Option<Element> {
    target(e)?
        .closest("button[id],a.dock-item[id],#home-bar .pill:first-child")
        .ok()
        .flatten()
}
pub fn defer(f: impl FnOnce() + 'static, ms: i32) {
    let action = Closure::once_into_js(f);
    let _ =
        window().set_timeout_with_callback_and_timeout_and_arguments_0(action.unchecked_ref(), ms);
}
fn focus(selector: &str) {
    if let Ok(Some(v)) = doc().query_selector(selector) {
        if let Ok(el) = v.dyn_into::<HtmlElement>() {
            let _ = el.focus();
        }
    }
}
pub fn move_focus(key: &str) {
    let Some(start) = doc().active_element() else {
        return;
    };
    let rect = start.get_bounding_client_rect();
    let x = rect.x() + rect.width() / 2.;
    let y = rect.y() + rect.height() / 2.;
    let scope = start
        .closest("dialog[open]")
        .ok()
        .flatten()
        .or_else(|| doc().query_selector("dialog[open]").ok().flatten())
        .unwrap_or_else(|| doc().body().unwrap().into());
    let nodes = scope
        .query_selector_all(
            "button:not(:disabled),input:not(:disabled),textarea,select,summary,a[href]",
        )
        .unwrap();
    let mut score = f64::INFINITY;
    let mut pick = None;
    for n in 0..nodes.length() {
        let el: HtmlElement = nodes.get(n).unwrap().unchecked_into();
        if start.is_same_node(Some(&el)) {
            continue;
        }
        let r = el.get_bounding_client_rect();
        if r.width() <= 0. || r.height() <= 0. {
            continue;
        }
        let dx = r.x() + r.width() / 2. - x;
        let dy = r.y() + r.height() / 2. - y;
        let (distance, cross) = match key {
            "ArrowLeft" => (-dx, dy.abs()),
            "ArrowRight" => (dx, dy.abs()),
            "ArrowUp" => (-dy, dx.abs()),
            _ => (dy, dx.abs()),
        };
        if distance <= 1. {
            continue;
        }
        let rank = distance + cross * 2. + cross * cross / distance.max(8.);
        if rank < score {
            score = rank;
            pick = Some(el)
        }
    }
    if let Some(el) = pick {
        if doc()
            .body()
            .is_some_and(|b| b.class_list().contains("tv-remote"))
        {
            tv::hold(&el)
        }
        let _ = el.focus();
    }
}
impl App {
    pub fn click(&mut self, id: &str) {
        if !id.starts_with("row-") {
            self.stop_preview();
        }
        self.controls_at = now();
        if id.starts_with("epg-") {
            self.grid_action(id);
            return;
        }
        if MODES.contains(&id) {
            if self.head.is_none() && id != "settings" {
                self.source_dialog(id)
            } else {
                self.change_room(id)
            }
            return;
        }
        if id == "restart" && shown("modal") {
            close()
        }
        if self.choose_control(id)
            || self.studio_action(id)
            || self.dock_action(id)
            || self.region_action(id)
            || self.clip_action(id)
            || self.media_action(id)
            || self.episode_click(id)
            || self.player_control(id)
        {
            return;
        }
        match id {
            "source" | "sources" => self.source_dialog("home"),
            "show-password" => {
                let p = input("password");
                p.set_type(if p.type_() == "password" {
                    "text"
                } else {
                    "password"
                })
            }
            "connect" => self.request(),
            "restore" => self.restore_source(false),
            "forget" => self.forget_source(),
            "back" | "settings-back" | "source-cancel" | "dismiss" => self.back(),
            "home" | "settings-home" | "back-home" => self.change_room("home"),
            "close" => {
                self.pending = None;
                self.capturing.clear();
                close()
            }
            "demo" => self.demo_list(),
            "m3u" | "xtream" | "local" => self.tab(id),
            "manual-refresh" | "list-now" | "refresh" => {
                if self.demo() {
                    self.demo_guide();
                    status("Catalogue de démonstration actualisé.")
                } else if self.remote_source() {
                    self.refresh()
                } else {
                    self.source_dialog("")
                }
            }
            "disconnect"
                if self.admin() && confirm("Fermer ce catalogue ? Les profils sont conservés.") =>
            {
                self.stop();
                self.abort_load();
                self.clear_selection();
                cancel(&mut self.guide_task);
                self.reset_guide_cache();
                self.close_grid();
                self.slot = None;
                forget(LAST);
                self.head = None;
                self.release_video_url();
                self.list = Rc::default();
                self.ids.clear();
                self.locales.clear();
                self.terms.clear();
                self.matches.clear();
                self.details.clear();
                self.extras.clear();
                self.tmdb_session.clear();
                self.guide = Guide::default();
                self.navigate("source")
            }
            "player-options" => popup("media-dialog"),
            "media-close" => shut("media-dialog"),
            "player-next" => self.skip(true),
            "player-fav" => self.library_action("organize"),
            "advanced" | "layout" => {
                show("smart", self.admin());
                show("epg-advanced", self.active_kind() == "live");
                popup("filters");
                if id == "layout" {
                    focus("#sort")
                }
            }
            "apply" => {
                shut("filters");
                self.filter()
            }
            "clear" | "clear-search" => {
                let key = self.room_key();
                self.family.options().orders.remove(&key);
                self.save_region(String::new());
                self.reset_filters();
                self.filter()
            }
            "only-stars" | "resume" | "everything" => {
                set("group", "");
                set(
                    "shelf",
                    match id {
                        "only-stars" => "favorites",
                        "resume" => "continue",
                        _ => "",
                    },
                );
                self.filter()
            }
            "collapse" | "reveal" => {
                let folded = id == "collapse";
                toggle_class(&element("workspace"), "folded", folded);
                show("reveal", folded);
                self.render()
            }
            "axis" => {
                let p = self.family.options();
                p.horizontal = !p.horizontal;
                self.save();
                self.render()
            }
            "zones" | "switch-zone" => self.switch_zone(),
            "more-title" => self.more_title(),
            "description" => self.description(),
            "follow" | "read-episodes" if shown("modal") => {
                close();
                self.library_action(id)
            }
            "accept-version" => {
                let choice = val("choose-version").parse();
                close();
                if let Ok(n) = choice {
                    self.version(n)
                }
            }
            "versions-check" if self.admin() && self.decoder.is_none() => release::check(self),
            "versions-reload" if self.admin() && self.decoder.is_none() => release::reload(),
            "versions-later" => close(),
            "licenses" => popup("notices"),
            "legal-close" => shut("notices"),
            "reset-bindings" => {
                let prefs = self.family.options();
                let prefix = format!("{}:", prefs.device);
                prefs.bindings.retain(|k, _| !k.starts_with(&prefix));
                self.save();
                self.settings()
            }
            "mark" if shown("modal") => {
                close();
                self.library_action(id)
            }
            _ => {
                if let Some(i) = index(id, "channel-") {
                    close();
                    self.open(i)
                } else if id.starts_with("open-c-") || id.starts_with("open-s-") {
                    self.library_action(&id.replacen("open-", "view-", 1));
                } else if let Some(i) = index(id, "search-again-") {
                    if let Some(term) = self.pref().searches.get(i).cloned() {
                        self.category.clear();
                        self.change_room("all");
                        set("search", &term);
                        self.filter()
                    }
                } else if let Some(n) =
                    index(id, "home-page-").filter(|n| *n < 11 && (!self.me().is_child || *n == 9))
                {
                    self.change_room("settings");
                    self.settings_tab = n;
                    self.settings()
                } else if let Some(i) = index(id, "row-")
                    .or_else(|| id.strip_prefix("tile-")?.rsplit('-').next()?.parse().ok())
                {
                    self.open(i)
                } else if let Some(n) = index(id, "episode-") {
                    self.episode(n, false)
                } else if let Some(n) = index(id, "program-") {
                    shut("detail-dialog");
                    self.play_program(n)
                } else if let Some(n) =
                    index(id, "page-").filter(|n| *n < 11 && (!self.me().is_child || *n == 9))
                {
                    self.settings_tab = n;
                    self.settings();
                    element("preferences").set_scroll_top(0);
                    focus("#settings-pages [aria-current]")
                } else if let Some(n) = index(id, "group-") {
                    if let Some(g) = self.groups.get(n) {
                        set("group", g);
                        set("shelf", "");
                        self.filter()
                    }
                } else if let Some(k) = id.strip_prefix("kind-") {
                    self.category = k.into();
                    self.reset_filters();
                    self.filters()
                } else if let Some(k) = id.strip_prefix("new-list-") {
                    self.category = k.into();
                    self.library_action("new-favorites");
                    self.filters()
                } else if let Some(n) = index(id, "favorites-") {
                    self.category = match self
                        .me()
                        .portable_state
                        .favorite_lists
                        .get(n)
                        .and_then(|l| l.kind.as_deref())
                    {
                        Some("live") => "live",
                        Some("series") => "series",
                        _ => "films",
                    }
                    .into();
                    set("shelf", &format!("f{n}"));
                    self.filter()
                } else if let Some(action) = id.strip_prefix("bind-") {
                    self.capturing = action.into();
                    let root = dialog("Appuyez sur une touche");
                    append(
                        &root,
                        "p",
                        &tr("Échap annule. Les touches système restent réservées."),
                    );
                } else {
                    self.library_action(id)
                }
            }
        }
    }
    fn dock_focus(&mut self, el: &Element) {
        let id = el.id();
        self.highlight(&id);
        if self.mode != "home" {
            return;
        }
        if !MODES.contains(&id.as_str()) {
            self.hover_personal(&id);
            return;
        }
        // Opening Home uses its own picture. Moving to a destination
        // selects that destination’s wallpaper and any Studio override.
        if self.home_room != id || element("home-strip").has_attribute("data-hovered") {
            self.home_room = id.clone();
            if let Some(room) = el.get_attribute("data-room") {
                self.apply_room(&doc().body().unwrap(), &self.pref(), &room);
            }
            self.render_home(&id);
        }
    }
    // Keep the row when crossing groups, including the last one-item column.
    // A held arrow stops at the end. A new press wraps to the opposite end.
    fn shelf_key(&self, key: &str, active: &Element, repeated: bool) -> bool {
        if self.mode != "home" || element("home-shelf").hidden() {
            return false;
        }
        let strip = element("home-strip");
        let tile = active.class_list().contains("home-tile");
        let lower = active.previous_element_sibling().is_some();
        let target = match key {
            "ArrowUp" if active.class_list().contains("dock-item") => {
                let left = strip
                    .get_attribute("data-last")
                    .and_then(|id| doc().get_element_by_id(&id));
                left.or_else(|| strip.query_selector(".home-tile").ok().flatten())
            }
            "ArrowUp" if tile => active.previous_element_sibling(),
            "ArrowDown" if tile => active
                .next_element_sibling()
                .or_else(|| doc().get_element_by_id(&self.home_room)),
            "ArrowRight" | "ArrowLeft" if tile => {
                let Some(column) = active.parent_element() else {
                    return false;
                };
                let columns = strip.query_selector_all(".home-column").unwrap();
                let n = columns.length();
                let Some(x) = (0..n).find(|&x| column.is_same_node(columns.get(x).as_ref())) else {
                    return false;
                };
                let going_right = key == "ArrowRight";
                if repeated && (going_right && x + 1 == n || !going_right && x == 0) {
                    return true;
                }
                let next = if going_right {
                    (x + 1) % n
                } else {
                    (x + n - 1) % n
                };
                let col: Element = columns.get(next).unwrap().unchecked_into();
                if lower {
                    col.last_element_child()
                } else {
                    col.first_element_child()
                }
            }
            _ => return false,
        };
        if let Some(target) = target {
            let _ = target.unchecked_ref::<HtmlElement>().focus();
            if target.class_list().contains("home-tile") {
                self.describe_tile(&target);
            } else if MODES.contains(&self.home_room.as_str()) {
                self.render_home(&self.home_room);
            }
        }
        true
    }
    fn switch_zone(&self) {
        let active = doc().active_element();
        let inside = |s: &str| {
            active
                .as_ref()
                .is_some_and(|e| e.closest(s).ok().flatten().is_some())
        };
        if inside(".sidebar") {
            focus("#search")
        } else if inside(".catalog-top") {
            focus(".media-item")
        } else if inside(".media-grid") && self.pref().dock_visible {
            focus(".dock-item")
        } else if self.mode == "home" {
            if inside(".home-shelf") {
                focus(".dock-item")
            } else {
                focus(".home-tile")
            }
        } else {
            focus(".sidebar button")
        }
    }
    fn change(&mut self, id: &str) {
        if self.slide_change(id) {
            return;
        }
        if self.media_change(id) {
            return;
        }
        match id {
            "locale" => {
                self.save_region(val("locale"));
                self.filter()
            }
            "sort" => {
                let key = self.room_key();
                self.family.options().orders.insert(key, val("sort"));
                self.save();
                self.filter()
            }
            "group" | "shelf" | "watched" => self.filter(),
            "version" => {
                if let Ok(i) = val(id).parse() {
                    self.version(i)
                }
            }
            "season" => {
                self.season = val(id);
                self.draw_detail()
            }
            "day" => {
                self.guide_day = val(id);
                self.draw_detail()
            }
            "import" => self.import_file(),
            _ if id.starts_with("associate") => text(
                "association-info",
                "Chaque source non associée reste détachée de son catalogue local.",
            ),
            _ if id.starts_with("opt-") => self.preference(id),
            _ => (),
        }
    }
    fn keyboard(&mut self, event: &KeyboardEvent) -> bool {
        if self.transport_key(event) {
            return true;
        }
        if event.is_composing()
            || event.key_code() == 229
            || event.alt_key()
            || (event.shift_key() && !(shown("guide-grid") && event.key() == "+"))
        {
            return false;
        }
        if event.key() == "Tab" && !self.capturing.is_empty() {
            self.capturing.clear();
            close();
            return true;
        }
        let Some(token) = remote::token(&event.key(), event.key_code()) else {
            return false;
        };
        let raw = remote::raw(&token).to_owned();
        if raw == "Enter" && event.repeat() {
            return true;
        }
        if shown("guide-grid") && !shown("modal") {
            if event.ctrl_key() || event.meta_key() {
                return false;
            }
            if raw == "Enter" && event.key() != "Enter" {
                if let Some(el) = doc().active_element() {
                    defer(move || el.unchecked_into::<HtmlElement>().click(), 0)
                }
                return true;
            }
            return self.epg_key(&raw);
        }
        if shown("studio") && self.studio_key(&raw) {
            return true;
        }
        if raw == "Enter"
            && doc()
                .active_element()
                .is_some_and(|v| v.id() == "dock-folder")
            && val("dock-folder").trim().chars().next().is_some()
        {
            self.choose_control("pref-folder-add");
            return true;
        }

        self.controls_at = now();
        if event.ctrl_key() || event.meta_key() {
            if raw.eq_ignore_ascii_case("f") && self.head.is_some() && !shown("play-dialog") {
                self.change_room("all");
                return true;
            }
            return false;
        }
        if !self.capturing.is_empty() {
            if matches!(raw.as_str(), "Escape" | "Tab") {
                self.capturing.clear();
                close();
                return true;
            }
            if event.repeat() {
                return true;
            }
            if remote::conflict(&self.pref(), &token, &self.capturing)
                && !confirm("Clé déjà affectée, la remplacer ?")
            {
                return true;
            }
            let action = std::mem::take(&mut self.capturing);
            if !remote::assign(self.family.options(), &action, &token) {
                return true;
            }
            self.save();
            close();
            self.settings();
            return true;
        }
        if matches!(raw.as_str(), "Delete" | "Backspace" | "ContextMenu")
            && doc()
                .active_element()
                .is_some_and(|el| self.edit_pin(&el.id()))
        {
            return true;
        }
        if shown("dock-fan") {
            match raw.as_str() {
                "ArrowUp" | "ArrowDown" => move_focus(&raw),
                "Escape" | "ArrowLeft" | "BrowserBack" => self.back_fan(),
                "ArrowRight" | "Enter" | "Space" => {
                    if let Some(active) = doc().active_element() {
                        if active.id().starts_with("fan-") {
                            self.click(&active.id())
                        }
                    }
                }
                _ => return false,
            }
            return true;
        }
        if regions::search_key(&raw) {
            return true;
        }
        if raw == "Escape" {
            if !event.repeat() {
                self.back()
            }
            return true;
        }
        if shown("clip-dialog") {
            if raw == "ArrowRight" || raw == "ArrowLeft" {
                if !event.repeat() {
                    self.clip_action(if raw == "ArrowRight" {
                        "clip-next"
                    } else {
                        "clip-prev"
                    });
                }
                return true;
            }
            return false;
        }
        let active = doc().active_element();
        let typing = active
            .as_ref()
            .is_some_and(|el| matches!(el.node_name().as_str(), "INPUT" | "TEXTAREA" | "SELECT"));
        if typing {
            if (device::tv() || self.pref().remote)
                && active.as_ref().is_some_and(|v| tv::control(v, &raw))
            {
                return true;
            }
            if raw == "Enter" && active.as_ref().is_some_and(|a| a.id() == "epg-query") {
                self.grid_action("epg-submit");
                return true;
            }
            if active.as_ref().is_some_and(|a| a.id() == "channel-find")
                && matches!(raw.as_str(), "Enter" | "ArrowDown")
            {
                if let Ok(Some(choice)) = doc().query_selector(
                    "#channel-rows button[id^='channel-']:not(#channel-before):not(#channel-after)",
                ) {
                    if raw == "Enter" {
                        self.click(&choice.id())
                    } else {
                        let _ = choice.unchecked_into::<HtmlElement>().focus();
                    }
                }
                return true;
            }
            if raw == "Enter"
                && shown("source-dialog")
                && active.is_some_and(|e| e.node_name() == "INPUT")
            {
                self.request();
                return true;
            }
            return false;
        }
        if let Some(node) = active.as_ref() {
            if matches!(raw.as_str(), "Enter" | "Space")
                && node
                    .closest("#home-bar [role=button]")
                    .ok()
                    .flatten()
                    .is_some()
            {
                self.profiles();
                return true;
            }
            // Direction bindings are resolved before moving through the grid.
        }
        let pref = self.pref();
        if !element("episode-panel").hidden() && matches!(raw.as_str(), "ArrowUp" | "ArrowDown") {
            if let Some(active) = active.as_ref() {
                if let Some(group) = active.closest(".episode-panel-row").ok().flatten() {
                    let adjacent = if raw == "ArrowUp" {
                        group.previous_element_sibling()
                    } else {
                        group.next_element_sibling()
                    };
                    if let Some(adj) = adjacent {
                        let target = if active.class_list().contains("episode-panel-mark") {
                            adj.last_element_child()
                        } else {
                            adj.first_element_child()
                        };
                        if let Some(node) = target {
                            let _ = node.unchecked_into::<HtmlElement>().focus();
                        }
                    }
                    return true;
                }
            }
        }
        let binding = remote::custom(&pref, &token);
        if binding.is_none()
            && matches!(raw.as_str(), "Guide" | "g")
            && !shown("modal")
            && !shown("filters")
            && !shown("media-dialog")
            && !shown("source-dialog")
            && !shown("detail-dialog")
            && (self.mode == "live" || shown("play-dialog") && !element("channel-menu").hidden())
        {
            self.open_grid();
            return true;
        }
        let key = match binding {
            Some("") if !shown("modal") && !shown("source-dialog") && !shown("play-dialog") => {
                return true
            }
            Some("up") => "ArrowUp",
            Some("down") => "ArrowDown",
            Some("left") => "ArrowLeft",
            Some("right") => "ArrowRight",
            Some("select") => "Enter",
            Some("playPause") => "MediaPlayPause",
            Some("back") => {
                self.back();
                return true;
            }
            Some("zones") => {
                self.switch_zone();
                return true;
            }
            Some("dock") => {
                focus(".dock-item");
                return true;
            }
            Some(room)
                if (MODES.contains(&room) || room == "home")
                    && !shown("modal")
                    && !shown("source-dialog")
                    && !shown("play-dialog")
                    && !shown("detail-dialog")
                    && !event.repeat() =>
            {
                self.click(room);
                return true;
            }
            _ => &raw,
        };
        if let Some(active) = active.as_ref() {
            if self.mode == "settings" && active.id().starts_with("page-") {
                let single_row = element("settings-pages").client_width() > 0
                    && element("settings-side").offset_top() < element("preferences").offset_top();
                let next = match (key, single_row) {
                    ("ArrowDown", false) | ("ArrowRight", true) => active.next_element_sibling(),
                    ("ArrowUp", false) | ("ArrowLeft", true) => active.previous_element_sibling(),
                    ("ArrowRight", false) | ("ArrowDown", true) => {
                        focus("#preferences :is(button:not(:disabled), select, summary, input):not([hidden])");
                        return true;
                    }
                    _ => None,
                };
                if let Some(tab) = next {
                    self.click(&tab.id());
                    return true;
                }
            }
            if self.shelf_key(key, active, event.repeat()) || self.grid_key(key, active) {
                return true;
            }
        }
        let playing = shown("play-dialog")
            && !shown("media-dialog")
            && !shown("modal")
            && !shown("detail-dialog");
        if pref.device == "keyboard"
            && binding.is_none()
            && !playing
            && !shown("source-dialog")
            && !shown("detail-dialog")
            && !shown("modal")
            && !shown("filters")
            && !shown("media-dialog")
        {
            let action = match key {
                "h" => "home",
                "t" => "live",
                "f" => "films",
                "s" => "series",
                "v" => "stars",
                "/" => "all",
                "r" => "settings",
                "d" => {
                    focus(".dock-item");
                    return true;
                }
                "z" => {
                    self.switch_zone();
                    return true;
                }
                _ => "",
            };
            if !action.is_empty() {
                self.click(action);
                return true;
            }
        }
        match key {
            "Enter" if raw != "Enter" || event.key() != "Enter" => {
                if let Some(el) = active {
                    defer(move || el.unchecked_into::<HtmlElement>().click(), 0)
                }
            }
            "Enter"
                if !event.repeat() && active.as_ref().is_some_and(|v| v.node_name() == "BODY") =>
            {
                if self.mode == "source" {
                    self.source_dialog("home")
                } else if let Some(&i) = self.matches.first() {
                    self.open(i)
                }
            }
            "ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown" if !playing || pref.remote => {
                move_focus(key);
                if self.mode == "home" {
                    if let Some(el) = doc().active_element() {
                        if el.class_list().contains("dock-item") {
                            self.dock_focus(&el);
                        } else if el.class_list().contains("home-tile") {
                            self.describe_tile(&el);
                        }
                    }
                }
            }
            "ArrowLeft" | "MediaRewind" if playing => self.seek(-(pref.step as f64)),
            "ArrowRight" | "MediaFastForward" if playing => self.seek(pref.step as f64),
            "ArrowUp" | "ArrowDown" if playing => {
                self.adjust_volume(if key == "ArrowUp" { 5 } else { -5 });
            }
            "MediaPlayPause" | "Space" if playing => self.pause(),
            "MediaPlay" | "MediaPause" if playing => {
                if video().paused() == (key == "MediaPlay") {
                    self.pause()
                }
            }
            "Home" if playing => self.seek(-f64::MAX),
            "End" if playing && !element("live-now").hidden() => {
                self.media_action("live-now");
            }
            "MediaStop" if playing => self.back(),
            "MediaTrackNext" | "PageDown" | "ChannelUp" if playing => self.skip(true),
            "MediaTrackPrevious" | "PageUp" | "ChannelDown" if playing => self.skip(false),
            "m" | "M" if playing => {
                self.media_action("mute");
            }
            "k" if playing => self.pause(),
            "j" if playing => self.seek(-10.),
            "l" if playing => self.seek(10.),
            "c" if playing && !element("channel-menu").hidden() => {
                self.media_action("channel-menu");
            }
            "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" if playing => {
                if !element("channel-menu").hidden() {
                    self.media_action("channel-menu");
                    set("channel-find", key);
                    self.channel_page(Some(0));
                    return true;
                }
                let v = video();
                if v.duration().is_finite() {
                    self.seek(
                        v.duration() * key.parse::<f64>().unwrap_or_default() / 10.
                            - v.current_time(),
                    );
                }
            }
            "f" | "F" if playing => {
                self.player_control("fullscreen");
            }
            "Home" if !playing => self.navigate("home"),
            "F6" => self.switch_zone(),
            _ => return false,
        }
        true
    }
}
/// Synchronously dispatched focus and media events may occur while DOM nodes are changing.
pub(super) fn if_idle(f: impl FnOnce(&mut App)) {
    APP.with(|app| {
        if let Ok(mut a) = app.try_borrow_mut() {
            f(&mut a)
        }
    })
}
#[wasm_bindgen(start)]
pub fn start() {
    std::panic::set_hook(Box::new(|info| {
        if let Some(root) = doc().body() {
            root.set_attribute(
                "data-error",
                &info
                    .location()
                    .map(|p| format!("{}-{}", p.file(), p.line()))
                    .unwrap_or_default(),
            )
            .ok();
        }
        if let Some(message) = doc().get_element_by_id("status") {
            message.set_text_content(Some(
                "L’interface a rencontré une erreur. Rechargez la page.",
            ))
        }
    }));
    update(|a| {
        a.initialize();
        a.tick();
        a.navigate_link(true)
    });
    listen(&window(), "hashchange", |_| {
        if_idle(|a| a.navigate_link(false))
    });
    listen(&doc(), "flux-remote-back", |e| {
        if !e.default_prevented() {
            if_idle(|a| {
                if a.mode != "home"
                    || doc()
                        .query_selector("dialog[open]")
                        .ok()
                        .flatten()
                        .is_some()
                {
                    e.prevent_default();
                    a.back()
                }
            })
        }
    });
    listen(&doc(), "contextmenu", |e| {
        if let Some(el) = target_button(&e) {
            if_idle(|a| {
                if a.edit_pin(&el.id()) {
                    e.prevent_default()
                }
            })
        }
    });
    listen(&element("guide-grid"), "wheel", |e| {
        if let Some(list) = target(&e).and_then(|el| el.closest(".guide-rows").ok().flatten()) {
            if list.scroll_height() <= list.client_height() {
                if let Some(dy) = js_sys::Reflect::get(&e, &"deltaY".into())
                    .ok()
                    .and_then(|v| v.as_f64())
                    .filter(|d| *d != 0.0)
                {
                    e.prevent_default();
                    if_idle(|a| a.grid_wheel(dy > 0.0));
                }
            }
        }
    });
    listen(&element("dock-fan"), "click", |e| {
        if target(&e).is_some_and(|v| v.id() == "dock-fan") {
            shut("dock-fan")
        }
    });
    listen(&doc(), "click", |e| {
        if let Some(el) = target_button(&e) {
            let id = el.id();
            e.prevent_default();
            update(|a| {
                if !a.held_click(&id) {
                    a.click(if id.is_empty() { "profiles" } else { &id });
                }
            });
        }
    });
    listen(&element("source-form"), "submit", |e| {
        e.prevent_default();
        update(App::request)
    });
    listen(&doc(), "change", |e| {
        if let Some(el) = target(&e) {
            let id = el.id();
            if_idle(|a| a.change(&id))
        }
    });
    listen(&doc(), "input", |e| {
        let Some(node) = target(&e) else { return };
        let id = node.id();
        if id == "epg-query" {
            let term = val("epg-query");
            defer(
                move || {
                    if doc().get_element_by_id("epg-query").is_some() && term == val("epg-query") {
                        if_idle(|a| a.refresh_query());
                    }
                },
                180,
            );
            return;
        }
        if id == "channel-find" {
            if_idle(|a| a.channel_page(Some(0)));
            return;
        }
        if id == "scrub" {
            if_idle(|a| a.scrub(false));
            return;
        }
        if id == "volume" {
            if_idle(|a| {
                a.media_change("volume");
            });
            return;
        }
        if id == "region-search" {
            regions::search();
            return;
        }
        if id == "category-search" {
            let q = fold(&val(&id));
            let nodes = element("category-rows").children();
            for i in 0..nodes.length() {
                let el = nodes.item(i).unwrap();
                let hidden = !fold(&el.text_content().unwrap_or_default()).contains(&q);
                let _ = el.toggle_attribute_with_force("hidden", hidden);
            }
            return;
        }
        if ["search", "genre", "person", "minY", "maxY", "minM", "maxM"].contains(&id.as_str()) {
            update(|a| {
                if a.ids.len() < 8000 {
                    a.filter()
                } else {
                    a.filter_ticket = a.filter_ticket.wrapping_add(1);
                    let ticket = a.filter_ticket;
                    defer(
                        move || {
                            update(|a| {
                                if a.filter_ticket == ticket {
                                    a.filter()
                                }
                            })
                        },
                        150,
                    )
                }
            });
        }
    });
    listen(&doc(), "keydown", |e| {
        let key = e.unchecked_into::<KeyboardEvent>();
        if_idle(|a| {
            if a.keyboard(&key) {
                key.prevent_default()
            }
        })
    });
    listen(&doc(), "focusin", |e| {
        if shown("studio") {
            if_idle(|a| a.studio_focus(target_button(&e)));
        }
        navigation::hint(target_button(&e));
    });
    listen(&doc(), "pointerdown", |e| {
        if let Some(field) = target(&e) {
            tv::enter(&field)
        }
    });
    listen(&doc(), "focusout", |e| {
        if doc()
            .body()
            .is_some_and(|b| b.class_list().contains("tv-remote"))
        {
            if let Some(field) = target(&e) {
                tv::hold(&field)
            }
        }
        navigation::hint(None)
    });
    for event in ["focusin", "pointermove"] {
        listen(&doc(), event, move |e| {
            let Some(el) = target_button(&e) else { return };
            let id = el.id();
            if id.starts_with("epg-") {
                App::preview_label(&el);
            }
            if_idle(|a| {
                if let Some(i) = index(&id, "row-") {
                    if a.focused != Some(i) {
                        a.focus_item(i)
                    }
                } else if let Some(i) = index(&id, "episode-")
                    .filter(|&i| i != a.active_episode && shown("detail-dialog"))
                {
                    a.active_episode = i;
                    a.preview_episode(i)
                } else if a.mode == "home" && el.class_list().contains("home-tile") {
                    a.describe_tile(&el);
                } else if el.class_list().contains("dock-item") {
                    a.dock_focus(&el);
                }
            });
        });
    }
    listen(&element("dock"), "pointerleave", |_| {
        if_idle(|a| a.highlight(if a.mode == "home" { &a.home_room } else { "" }))
    });
    listen(&element("dock"), "dragstart", |e| {
        if let Some(node) = target_button(&e) {
            update(|a| a.dragging = node.id())
        }
    });
    listen(&element("dock"), "dragover", |e| e.prevent_default());
    listen(&element("dock"), "drop", |e| {
        e.prevent_default();
        if let Some(node) = target_button(&e) {
            update(|a| {
                if a.drop_pin(&a.dragging.clone(), &node.id()) {
                    a.dragging.clear();
                    return;
                }
                let items = &mut a.family.options().order;
                if let (Some(i), Some(j)) = (
                    items.iter().position(|k| k == &a.dragging),
                    items.iter().position(|k| *k == node.id()),
                ) {
                    let name = items.remove(i);
                    items.insert(j, name);
                    a.save();
                    a.render_dock()
                }
                a.dragging.clear()
            })
        }
    });
    listen(&element("list"), "pointerleave", |_| {
        if_idle(|a| {
            a.stop_preview();
            a.focused = None;
        })
    });
    listen(&element("list"), "scroll", |_| if_idle(|a| a.grid_window()));
    listen(&window(), "resize", |_| {
        if_idle(|a| {
            a.render_dock();
            a.render();
            a.place_fan()
        })
    });
    listen(&window(), "pagehide", |_| if_idle(|a| a.checkpoint(false)));
    listen(&doc(), "visibilitychange", |_| {
        if_idle(|a| {
            if doc().hidden() {
                a.stop_preview();
                a.checkpoint(false)
            }
        })
    });
    transport::install();
    listen(&element("play-dialog"), "pointermove", |_| {
        if_idle(App::wake_player)
    });
    // Capture on the permanent container. Preview promotion replaces the video node.
    for (name, action) in [
        ("loadedmetadata", App::tick as fn(&mut App)),
        ("seeked", |a: &mut App| {
            if !video().seeking() {
                a.transport.pending = None;
            }
        }),
        ("loadstart", |a: &mut App| {
            a.transport.pending = None;
            a.cancel_scrub();
        }),
        ("ended", App::ended),
        ("pause", |a: &mut App| a.checkpoint(false)),
    ] {
        let f = Closure::<dyn Fn(Event)>::new(move |e: Event| {
            if target(&e).is_some_and(|el| el.id() == "player") {
                if_idle(action)
            }
        });
        element("play-dialog")
            .add_event_listener_with_callback_and_bool(name, f.as_ref().unchecked_ref(), true)
            .unwrap();
        f.forget();
    }
    let tick = Closure::<dyn Fn()>::new(|| if_idle(App::tick));
    window()
        .set_interval_with_callback_and_timeout_and_arguments_0(tick.as_ref().unchecked_ref(), 750)
        .unwrap();
    tick.forget();
    #[cfg(feature = "smoke")]
    spawn_local(super::smoke::run());
}
