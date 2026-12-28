//! Folders are portable. Layout and the recent tile limit belong to this device.
use super::*;

const PAGE: usize = 36;
const ROOT: &str = "shortcuts";
fn pinned(folder: &List) -> bool {
    folder.id == ROOT || folder.symbol.as_deref() == Some("star")
}
pub fn slots(length: f64, cell: f64, gap: f64, padding: f64, zoom: f64) -> usize {
    if cell <= 0. {
        return 1;
    }
    ((length - padding - cell * zoom * 2.25 + gap) / (cell + gap))
        .floor()
        .max(1.) as usize
}
fn fit(wanted: usize, count: impl Fn(f64) -> usize) -> f64 {
    for i in 0..=8 {
        let scale = (100 - 4 * i) as f64 / 100.;
        if count(scale) >= wanted {
            return scale;
        }
    }
    0.66
}
pub fn branch(lists: &[List], n: usize) -> Vec<usize> {
    // At most four levels in accepted profiles. Keep a visited set as a guard
    // while editing a parent relation that has not yet been saved.
    if n >= lists.len() {
        return vec![];
    }
    let mut ids = vec![n];
    let mut i = 0;
    while i < ids.len() {
        let parent = &lists[ids[i]].id;
        for (j, f) in lists.iter().enumerate() {
            if f.parent.as_ref() == Some(parent) && !ids.contains(&j) {
                ids.push(j)
            }
        }
        i += 1
    }
    ids
}
pub fn members(lists: &[List], n: usize) -> HashSet<&str> {
    branch(lists, n)
        .into_iter()
        .flat_map(|i| lists[i].ids.iter().map(String::as_str))
        .collect()
}
pub fn toggle_pin(lists: &mut Vec<List>, id: &str) -> bool {
    let n = lists.iter().position(|f| f.id == ROOT).unwrap_or_else(|| {
        lists.insert(
            0,
            List {
                id: ROOT.into(),
                name: "Raccourcis".into(),
                symbol: Some("star".into()),
                ..Default::default()
            },
        );
        0
    });
    let row = &mut lists[n];
    row.ids.toggle(id);
    row.ids.contains(id)
}
fn quick(id: &str) -> Option<(usize, usize)> {
    let (a, b) = id.strip_prefix("quick-")?.split_once('-')?;
    Some((a.parse().ok()?, b.parse().ok()?))
}
fn folder(id: &str) -> Option<usize> {
    id.strip_prefix("dock-")?.parse().ok()
}
fn number(el: &Element, attr: &str) -> usize {
    el.get_attribute(attr)
        .and_then(|v| v.parse().ok())
        .unwrap_or_default()
}
fn tile_item(id: &str) -> Option<usize> {
    quick(id)
        .map(|p| p.1)
        .or_else(|| id.strip_prefix("recent-")?.parse().ok())
}
fn focus(id: &str) {
    if let Some(v) = doc().get_element_by_id(id) {
        let _ = v.unchecked_into::<HtmlElement>().focus();
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Entry {
    Folder(usize),
    Title(usize, usize),
    Recent(usize),
    List(usize),
    Favorite(usize),
    More,
}
impl Entry {
    fn id(self) -> String {
        match self {
            Self::Folder(n) => format!("dock-{n}"),
            Self::Title(n, i) => format!("quick-{n}-{i}"),
            Self::Recent(i) => format!("recent-{i}"),
            Self::List(n) => format!("shelf-dock-{n}"),
            Self::Favorite(n) => format!("dock-favorite-{n}"),
            Self::More => "dock-more".into(),
        }
    }
}
impl App {
    fn folder_name(&self, n: usize) -> String {
        let f = &self.me().portable_state.dock_sections[n];
        if f.id == ROOT && f.name == "Raccourcis" {
            tr(&f.name)
        } else {
            f.name.clone()
        }
    }
    fn entry_info(&self, e: Entry) -> (String, &'static str, Option<usize>) {
        match e {
            Entry::Folder(n) => (self.folder_name(n), "folder", None),
            Entry::Title(_, i) | Entry::Recent(i) => (
                self.title(i).to_owned(),
                if matches!(e, Entry::Recent(_)) {
                    "clock"
                } else {
                    match self.list.items[i].kind {
                        Kind::Live => "live",
                        Kind::Movie => "movie",
                        _ => "series",
                    }
                },
                Some(i),
            ),
            Entry::List(_) => (tr("Voir dans Favoris"), "star", None),
            Entry::Favorite(n) => (
                self.me().portable_state.favorite_lists[n].name.clone(),
                "star",
                None,
            ),
            Entry::More => (tr("Autres"), "list", None),
        }
    }
    fn dock_entries(&self, parent: Option<usize>) -> Vec<Entry> {
        let p = self.me();
        let lists = &p.portable_state.dock_sections;
        let prefs = self.family.options.get(&p.id);
        let recents = prefs.is_some_and(|v| v.show_recent);
        let mut entries = Vec::new();
        if parent.is_none() && self.head.is_some() {
            entries.extend(
                p.portable_state
                    .favorite_lists
                    .iter()
                    .enumerate()
                    .filter(|(_, l)| self.list_pinned(l))
                    .map(|(n, _)| Entry::Favorite(n)),
            );
        }
        if lists.is_empty() && !recents {
            return entries;
        }
        // One lookup table per rebuild instead of scanning a large catalogue for every pin.
        let mut map = HashMap::new();
        if self.head.is_some() {
            for (i, key) in self.ids.iter().enumerate() {
                map.entry(key.as_str()).or_insert(i);
            }
        }
        let visible = |key: &str| map.get(key).copied().filter(|&i| self.visible(i));
        let id = parent.and_then(|n| lists.get(n)).map(|l| &l.id);
        if parent.is_some() && id.is_none() {
            return entries;
        }
        for (n, f) in lists.iter().enumerate() {
            let direct = parent == Some(n);
            if !direct && f.parent.as_ref() != id {
                continue;
            }
            if direct || pinned(f) {
                entries.extend(
                    f.ids
                        .iter()
                        .filter_map(|v| visible(v))
                        .map(|i| Entry::Title(n, i)),
                )
            } else {
                entries.push(Entry::Folder(n))
            }
        }
        if let Some(n) = parent {
            entries.push(Entry::List(n));
        } else if let Some(pref) = prefs.filter(|v| v.show_recent) {
            let mut shown = HashSet::new();
            for item in p.portable_state.history.iter().rev() {
                let Some(i) = visible(item.series_id.as_ref().unwrap_or(&item.id)) else {
                    continue;
                };
                if shown.insert(i) {
                    entries.push(Entry::Recent(i))
                }
                if shown.len() >= pref.recent_count.clamp(1, 16) {
                    break;
                }
            }
        }
        entries
    }
    pub(super) fn channel_art(&self, tile: &Element, item: Option<usize>) {
        let Some(i) = item else { return };
        if self
            .family
            .options
            .get(&self.me().id)
            .is_some_and(|pref| !pref.logos)
        {
            return;
        }
        let art = self
            .correction(i)
            .and_then(|c| c.artwork.as_ref())
            .unwrap_or(&self.list.items[i].logo);
        if !provider::remote(art) || !logos::available(art) {
            return;
        }
        let image = append(tile, "img", "");
        for (k, v) in [
            ("alt", ""),
            ("loading", "lazy"),
            ("decoding", "async"),
            ("referrerpolicy", "no-referrer"),
            ("src", art),
        ] {
            attr(&image, k, v)
        }
    }
    fn side(&self) -> String {
        if matches!(self.mode.as_str(), "home" | "source") {
            "bottom".into()
        } else {
            self.pref().position
        }
    }
    pub fn render_personal_dock(&self, dock: &HtmlElement, pref: &Appearance) {
        let _ = dock.style().remove_property("--dock-fit");
        let _ = dock.remove_attribute("data-kept");
        let entries = self.dock_entries(None);
        let home = self.mode == "home";
        let expanded = home && pref.show_recent && pref.recent_count > 3;
        toggle_class(dock, "is-full", expanded);
        if entries.is_empty() {
            return;
        }
        let vertical = matches!(self.side().as_str(), "left" | "right");
        let rooms = dock.child_element_count() as usize;
        let css = window().get_computed_style(dock).ok().flatten();
        let value = |k: &str| {
            css.as_ref()
                .and_then(|s| s.get_property_value(k).ok())
                .and_then(|s| s.trim_end_matches("px").parse::<f64>().ok())
                .unwrap_or_default()
        };
        let gap = value(if vertical { "row-gap" } else { "column-gap" });
        let padding = if vertical {
            value("padding-top") + value("padding-bottom")
        } else {
            value("padding-left") + value("padding-right")
        };
        let cap = value(if vertical { "max-height" } else { "max-width" });
        let page = doc().document_element().unwrap();
        let mut length = f64::from(if vertical {
            page.client_height()
        } else {
            page.client_width()
        }) - 16.;
        if cap > 0. {
            length = length.min(cap)
        }
        let cell = dock
            .first_element_child()
            .map(|b| {
                let b = b.unchecked_into::<HtmlElement>();
                f64::from(if vertical {
                    b.offset_height()
                } else {
                    b.offset_width()
                })
            })
            .unwrap_or(0.);
        let zoom = if vertical {
            0.
        } else {
            screen::scale(&pref.zoom) * if home { 0.36 } else { 0.42 }
        };
        let slots = |s: f64| slots(length, cell * s, gap * s, padding + 2., zoom);
        let most = (entries.len() + rooms).min(if page.client_width() <= 720 && !vertical {
            rooms + 1
        } else if vertical {
            9
        } else if expanded {
            rooms + pref.recent_count.min(16) + 3
        } else {
            12
        });
        let scale = if home { fit(most, slots) } else { 1. };
        if scale < 1. {
            let _ = dock.style().set_property("--dock-fit", &scale.to_string());
        }
        let available = slots(scale).min(most);
        let visible = available.saturating_sub(rooms).max(1);
        let overflow = visible < entries.len();
        let keep = if overflow { visible - 1 } else { entries.len() };
        attr(dock, "data-kept", &keep.to_string());
        for item in entries
            .into_iter()
            .take(keep)
            .chain(overflow.then_some(Entry::More))
        {
            let (name, glyph, index) = self.entry_info(item);
            let tile = screen::dock_item(dock, &item.id(), "", &name, glyph);
            if let Some(face) = tile.first_element_child() {
                self.channel_art(&face, index)
            }
            if matches!(item, Entry::Title(..) | Entry::Folder(_)) {
                attr(&tile, "draggable", "true")
            }
            if matches!(item, Entry::Folder(_) | Entry::More) {
                attr(&tile, "aria-haspopup", "dialog");
                attr(&tile, "aria-controls", "dock-fan")
            }
        }
    }
    fn open_fan(&self, key: &str, anchor: &str, page: usize) {
        let n = folder(key);
        if n.is_some_and(|i| i >= self.me().portable_state.dock_sections.len()) {
            return;
        }
        let mut entries = self.dock_entries(n);
        if n.is_none() {
            entries.drain(..number(&element("dock"), "data-kept").min(entries.len()));
        }
        if entries.is_empty() {
            return;
        }
        let panel = element("dock-fan");
        panel.set_text_content(None);
        let page = page.min((entries.len() - 1) / PAGE);
        attr(&panel, "data-page", &page.to_string());
        attr(&panel, "data-anchor", anchor);
        attr(&panel, "data-key", key);
        let title = if let Some(n) = n {
            self.folder_name(n)
        } else {
            tr("Autres")
        };
        attr(&panel, "aria-label", &title);
        let up = self.side() == "bottom";
        let mut rows = vec![];
        if page > 0 {
            rows.push(("fan-prev".to_owned(), tr("Précédente"), "back", None))
        }
        for &e in entries.iter().skip(page * PAGE).take(PAGE) {
            let (label, glyph, index) = self.entry_info(e);
            rows.push((format!("fan-{}", e.id()), label, glyph, index))
        }
        if entries.len() > (page + 1) * PAGE {
            rows.push(("fan-next".to_owned(), tr("Suivante"), "next", None))
        }
        if up {
            rows.reverse()
        }
        for (id, label, glyph, index) in rows {
            let row = button(&panel, &id, "");
            row.set_class_name("dock-fan-item");
            attr(&row, "aria-label", &label);
            self.channel_art(&row, index);
            icon(&row, glyph);
            attr(&append(&row, "span", &label), "dir", "auto");
        }
        popup("dock-fan");
        self.place_fan();
        let first = if up {
            panel.last_element_child()
        } else {
            panel.first_element_child()
        };
        if let Some(first) = first {
            focus(&first.id())
        }
        if up {
            panel.set_scroll_top(panel.scroll_height());
        }
    }
    pub fn place_fan(&self) {
        let panel = element("dock-fan");
        if !shown("dock-fan") {
            return;
        }
        let anchor = panel.get_attribute("data-anchor").unwrap_or_default();
        let Some(anchor) = doc()
            .get_element_by_id(&anchor)
            .or_else(|| doc().get_element_by_id("dock-more"))
        else {
            shut("dock-fan");
            return;
        };
        let origin = anchor.get_bounding_client_rect();
        let tile = anchor
            .first_element_child()
            .unwrap_or(anchor)
            .get_bounding_client_rect();
        let bar = element("dock").get_bounding_client_rect();
        let root = doc().document_element().unwrap();
        let (w, h) = (root.client_width() as f64, root.client_height() as f64);
        let side = self.side();
        let left = side == "left";
        let vertical = left || side == "right";
        let up = side == "bottom";
        let end = side == "right" || (!left && origin.left() + origin.width() / 2. > w / 2.);
        attr(&panel, "data-align", if end { "end" } else { "start" });
        let above = bar.top().min(tile.top()) - 8.;
        let below = bar.bottom().max(tile.bottom()) + 8.;
        let width = if vertical {
            if left {
                w - bar.right()
            } else {
                bar.left()
            }
        } else {
            w
        };
        let height = if vertical {
            h
        } else if up {
            above
        } else {
            h - below
        };
        let px = |name: &str, n: f64| {
            let _ = panel.style().set_property(name, &format!("{n}px"));
        };
        px("max-width", (width - 16.).max(1.));
        px("max-height", (height - 16.).max(1.));
        let rect = panel.get_bounding_client_rect();
        let x = if vertical {
            if left {
                bar.right() + 8.
            } else {
                bar.left() - rect.width() - 8.
            }
        } else if end {
            origin.right() - rect.width()
        } else {
            origin.left()
        };
        let y = if vertical {
            origin.top() + (origin.height() - rect.height()) / 2.
        } else if up {
            above - rect.height()
        } else {
            below
        };
        px("left", x.min(w - rect.width() - 8.).max(8.));
        px("top", y.min(h - rect.height() - 8.).max(8.))
    }
    pub fn back_fan(&self) {
        let panel = element("dock-fan");
        let anchor = panel.get_attribute("data-anchor").unwrap_or_default();
        let key = panel.get_attribute("data-key").unwrap_or_default();
        if anchor != key {
            let folders = &self.me().portable_state.dock_sections;
            let parent = folder(&key)
                .and_then(|n| folders.get(n))
                .and_then(|f| f.parent.as_ref())
                .and_then(|id| folders.iter().position(|f| f.id == *id));
            let source = parent.map_or_else(|| anchor.clone(), |n| format!("dock-{n}"));
            self.open_fan(&source, &anchor, 0);
            focus(&format!("fan-{key}"));
        } else {
            shut("dock-fan");
            focus(&anchor)
        }
    }
    fn arrange(&self, n: usize, page: usize) {
        let Some(f) = self.me().portable_state.dock_sections.get(n) else {
            return;
        };
        let name = self.folder_name(n);
        let root = dialog(&name);
        button(&root, "lists", "Mes listes");
        let titles = self
            .ids
            .iter()
            .enumerate()
            .filter(|(i, _)| self.visible(*i))
            .map(|(i, id)| (id, i))
            .collect::<HashMap<_, _>>();
        let count = f.ids.len();
        let start = page.min((count.saturating_sub(1)) / PAGE) * PAGE;
        if start > 0 {
            button(
                &root,
                &format!("page-titles-{n}-{}", page - 1),
                "Précédente",
            );
        }
        for (k, key) in f.ids.iter().enumerate().skip(start).take(PAGE) {
            let line = row(&root);
            let name = titles
                .get(key)
                .map(|&i| self.title(i).to_owned())
                .unwrap_or_else(|| tr("Titre indisponible"));
            append(&line, "span", &name).set_class_name("grow");
            for (op, label, hint, enabled) in [
                ("raise", "↑", "Monter", k > 0),
                ("lower", "↓", "Descendre", k + 1 < count),
                ("remove", "×", "Retirer", true),
            ] {
                if enabled {
                    let b = button(&line, &format!("{op}-titles-{n}-{k}"), label);
                    attr(&b, "aria-label", &format!("{} · {name}", tr(hint)));
                }
            }
        }
        if start + PAGE < count {
            button(&root, &format!("page-titles-{n}-{}", page + 1), "Suivante");
        }
        if count == 0 {
            append(&root, "p", &tr("Ce dossier est vide."));
        }
    }
    fn arrange_action(&mut self, id: &str) -> bool {
        if let Some(n) = id.strip_prefix("arrange-").and_then(|s| s.parse().ok()) {
            self.arrange(n, 0);
            return true;
        }
        let Some((action, indices)) = id.split_once("-titles-") else {
            return false;
        };
        let Some((n, k)) = indices
            .split_once('-')
            .and_then(|(a, b)| Some((a.parse::<usize>().ok()?, b.parse::<usize>().ok()?)))
        else {
            return false;
        };
        if action == "page" {
            self.arrange(n, k);
            return true;
        }
        let Some(row) = self.family.me_mut().portable_state.dock_sections.get_mut(n) else {
            return false;
        };
        let Some(item) = row.ids.iter().nth(k).cloned() else {
            return false;
        };
        let Some(target) = (match action {
            "raise" => k.checked_sub(1),
            "lower" => k.checked_add(1),
            "remove" => Some(k),
            _ => None,
        }) else {
            return false;
        };
        if action == "remove" {
            row.ids.toggle(&item)
        } else {
            let Some(other) = row.ids.iter().nth(target).cloned() else {
                return false;
            };
            row.ids.move_to(&item, &other)
        }
        self.save();
        self.render_dock();
        self.arrange(n, target / PAGE);
        focus(&format!("{action}-titles-{n}-{target}"));
        true
    }
    pub fn dock_action(&mut self, raw: &str) -> bool {
        if self.arrange_action(raw) {
            return true;
        }

        let panel = element("dock-fan");
        let id = raw.strip_prefix("fan-").unwrap_or(raw);
        if matches!(id, "next" | "prev") && raw.starts_with("fan-") {
            let page = number(&panel, "data-page");
            self.open_fan(
                &panel.get_attribute("data-key").unwrap_or_default(),
                &panel.get_attribute("data-anchor").unwrap_or_default(),
                if id == "next" {
                    page + 1
                } else {
                    page.saturating_sub(1)
                },
            );
        } else if let Some(n) = id
            .strip_prefix("dock-favorite-")
            .and_then(|s| s.parse::<usize>().ok())
        {
            shut("dock-fan");
            if self
                .me()
                .portable_state
                .favorite_lists
                .get(n)
                .is_some_and(|l| self.list_pinned(l))
            {
                self.open_list(n);
            }
        } else if id == "dock-more" || folder(id).is_some() {
            let anchor = if raw == id {
                id.into()
            } else {
                panel.get_attribute("data-anchor").unwrap_or_default()
            };
            self.open_fan(id, &anchor, 0);
        } else if let Some(i) = tile_item(id) {
            shut("dock-fan");
            if self.visible(i) {
                self.open(i)
            }
        } else if let Some(n) = id
            .strip_prefix("shelf-dock-")
            .and_then(|s| s.parse::<usize>().ok())
        {
            shut("dock-fan");
            if n < self.me().portable_state.dock_sections.len() {
                self.category.clear();
                self.change_room("stars");
                set("shelf", &format!("d{n}"));
                self.filters()
            }
        } else if id == "pin-shortcut" {
            if let Some(i) = self.selected.filter(|i| self.visible(*i)) {
                let mut p = self.me().clone();
                toggle_pin(&mut p.portable_state.dock_sections, &self.ids[i]);
                if !p.validate() {
                    status("Limite de listes atteinte.");
                    return true;
                }
                *self.family.me_mut() = p;
                self.save();
                self.filters();
                self.render_dock();
                self.library_action("organize");
            }
        } else {
            return false;
        }
        true
    }
    pub fn edit_pin(&mut self, id: &str) -> bool {
        let id = id.strip_prefix("fan-").unwrap_or(id);
        if let Some(i) = tile_item(id).filter(|i| self.visible(*i)) {
            shut("dock-fan");
            self.selected = Some(i);
            self.library_action("organize");
            return true;
        }
        false
    }
    pub fn drop_pin(&mut self, from: &str, to: &str) -> bool {
        let mut p = self.me().clone();
        let lists = &mut p.portable_state.dock_sections;
        if let Some((n, i)) = quick(from) {
            if n >= lists.len() || !self.visible(i) {
                return false;
            }
            if let Some((m, j)) = quick(to).filter(|(m, j)| *m == n && self.visible(*j)) {
                lists[m].ids.move_to(&self.ids[i], &self.ids[j])
            } else if let Some(m) = folder(to).filter(|&m| m < lists.len() && m != n) {
                lists[m].ids.insert(self.ids[i].clone());
                lists[n].ids.toggle(&self.ids[i]);
            } else {
                return false;
            }
        } else if let (Some(a), Some(b)) = (folder(from), folder(to)) {
            if a >= lists.len() || b >= lists.len() {
                return false;
            }
            let item = lists.remove(a);
            lists.insert(b, item);
        } else {
            return false;
        }
        if !p.validate() {
            return false;
        }
        *self.family.me_mut() = p;
        self.save();
        self.render_dock();
        true
    }
    pub fn hover_personal(&mut self, key: &str) {
        if self.mode != "home" || self.home_room == key {
            return;
        }
        let n = folder(key).or_else(|| quick(key).map(|p| p.0));
        if n.is_none() && key != "dock-more" && !key.starts_with("recent-") {
            return;
        }
        self.home_room = key.into();
        let entries = self.dock_entries(n);
        let strip = element("home-strip");
        strip.set_text_content(None);
        let title = n.map_or_else(
            || {
                tr(if key == "dock-more" {
                    "Autres"
                } else {
                    "Historique"
                })
            },
            |i| self.folder_name(i),
        );
        text("room-title", &title);
        text("room-story", "");
        let skip = if key == "dock-more" {
            number(&element("dock"), "data-kept")
        } else {
            0
        };
        let mut count = 0usize;
        for (movie, name) in [(false, "En direct"), (true, "Films et séries")] {
            let rows = entries
                .iter()
                .skip(skip)
                .filter_map(|e| match *e {
                    Entry::Recent(i) | Entry::Title(_, i)
                        if (self.list.items[i].kind != Kind::Live) == movie =>
                    {
                        Some(i)
                    }
                    _ => None,
                })
                .take(24)
                .collect::<Vec<_>>();
            count += rows.len();
            self.home_group(
                &strip,
                if movie { "cover" } else { "screen" },
                name,
                &rows,
                false,
            )
        }
        text(
            "room-line",
            &format!(
                "{count} {}",
                tr(if count == 1 { "titre" } else { "titres" })
            ),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_space_for_the_magnifier_and_overflow() {
        assert_eq!(slots(600., 60., 4., 20., 0.), 9);
        assert_eq!(slots(600., 60., 4., 20., 1.), 7);
        assert_eq!(slots(470., 60., 4., 20., 1.), 4);
        assert_eq!(slots(0., 60., 4., 20., 1.), 1);
        let count = |s| slots(1690., 142. * s, 16. * s, 74., 0.558);
        let zoom = fit(12, count);
        assert!(zoom > 0.66 && zoom < 1. && count(zoom) >= 12 && count(zoom + 0.04) < 12);
        assert_eq!(fit(100, count), 0.66);
    }
    #[test]
    fn pins_preserve_viewer_order_and_reject_duplicates() {
        let mut lists = Vec::new();
        for id in ["video-2", "video-1", "video-3"] {
            assert!(toggle_pin(&mut lists, id));
        }
        let items = &mut lists[0].ids;
        items.move_to("video-1", "video-3");
        items.move_to("video-4", "video-2");
        assert!(!items.insert("video-3".into()));
        let json = serde_json::to_string(items).unwrap();
        assert_eq!(json, r#"["video-2","video-3","video-1"]"#);
        let decoded: ListItems = serde_json::from_str(&json).unwrap();
        assert!(decoded.contains("video-2"));
        assert!(!toggle_pin(&mut lists, "video-2"));
        assert_eq!(lists[0].ids.len(), 2);
        assert!(serde_json::from_str::<ListItems>(r#"["x","x"]"#).is_err());
    }
    #[test]
    fn descendants_bounded_and_isolated() {
        let mut family = Family::restore(include_str!("../tests/portable-v1.json")).unwrap();
        let p = family.me_mut();
        let folder = |id: usize| {
            let mut list = List {
                name: format!("Room {id}"),
                id: format!("f-{id}"),
                parent: (id > 0).then(|| format!("f-{}", id - 1)),
                ..Default::default()
            };
            list.ids.insert(format!("title-{id}"));
            list
        };
        p.portable_state.dock_sections = (0..4).map(folder).collect();
        assert!(p.validate());
        let lists = &p.portable_state.dock_sections;
        assert_eq!(members(lists, 2), HashSet::from(["title-2", "title-3"]));
        assert!(members(lists, 5).is_empty());
        p.portable_state.dock_sections.push(folder(4));
        assert!(!p.validate());
        p.portable_state.dock_sections.pop();
        p.portable_state.dock_sections[0].parent = Some("f-3".into());
        assert!(!p.validate());
        assert_eq!(branch(&p.portable_state.dock_sections, 0), vec![0, 1, 2, 3]);
        p.portable_state.dock_sections[0].parent = Some("missing".into());
        assert!(!p.validate());
    }
}
