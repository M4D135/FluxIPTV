//! Catalogue preferences live on this device. A list shortcut refers to its
//! stable ID so it follows reordering, renaming and changes to its contents.
use super::*;
use dock_core::sidebar::CategoryOrder;

fn focus(id: &str) {
    if let Some(el) = doc().get_element_by_id(id) {
        let _ = el.unchecked_into::<HtmlElement>().focus();
    }
}

fn caption(button: &Element, action: &str, name: &str) {
    attr(button, "title", &tr(action));
    attr(button, "aria-label", &format!("{} · {name}", tr(action)));
}

impl App {
    pub fn catalog_room(&self) -> bool {
        matches!(self.mode.as_str(), "live" | "films" | "series")
    }

    pub fn category_order(&self) -> Option<&CategoryOrder> {
        self.family
            .options
            .get(&self.me().id)?
            .category_orders
            .get(&self.room_key())
    }

    fn visible_groups(&self) -> Vec<usize> {
        let query = fold(&val("category-search"));
        self.groups
            .iter()
            .enumerate()
            .filter(|(_, (name, count))| {
                *count > 0
                    && (query.is_empty() || fold(&self.group_label(name)).contains(query.trim()))
            })
            .map(|(i, _)| i)
            .collect()
    }

    pub fn category_controls(&self, root: &Element) {
        let line = styled(root, "div", "category-title", "");
        styled(&line, "h3", "eyebrow", &tr("Catégories"));
        if self.admin() && self.catalog_room() && !self.alias().is_empty() {
            button(
                &line,
                "categories-edit",
                if self.organizing {
                    "Terminé"
                } else {
                    "Organiser"
                },
            );
            pressed("categories-edit", self.organizing);
            if self.organizing {
                let b = button(root, "categories-reset", "Rétablir l’ordre initial");
                if !self.category_order().is_some_and(CategoryOrder::custom) {
                    attr(&b, "disabled", "");
                }
            }
        }
        with_id(root, "div", "category-rows", "");
        self.category_rows();
    }

    pub fn category_rows(&self) {
        let root = element("category-rows");
        root.set_text_content(None);
        let selected = val("group");
        let order = self.category_order();
        let pinned = |i: usize| order.is_some_and(|o| o.pinned(&self.groups[i].0));
        let visible = self.visible_groups();
        for (pos, &i) in visible.iter().enumerate() {
            let (key, count) = &self.groups[i];
            let name = self.group_label(key);
            let pin = pinned(i);
            if !self.organizing {
                screen::side_row(
                    &root,
                    &format!("group-{i}"),
                    if pin { "star" } else { "folder" },
                    &name,
                    Some(*count),
                    *key == selected,
                    if pin { "starred" } else { "" },
                );
                continue;
            }
            let row = styled(&root, "div", "category-edit", "");
            toggle_class(&row, "selected", *key == selected);
            let star = button(
                &row,
                &format!("category-pin-{i}"),
                if pin { "★" } else { "☆" },
            );
            caption(
                &star,
                if pin {
                    "Désépingler"
                } else {
                    "Épingler en haut"
                },
                &name,
            );
            pressed(&star.id(), pin);
            attr(&append(&row, "span", &name), "title", &name);
            for (step, key, symbol, label) in
                [(-1, "up", "↑", "Monter"), (1, "down", "↓", "Descendre")]
            {
                let b = button(&row, &format!("category-{key}-{i}"), symbol);
                caption(&b, label, &name);
                if let Some(&j) = pos
                    .checked_add_signed(step)
                    .and_then(|n| visible.get(n))
                    .filter(|&&j| pinned(j) == pin)
                {
                    attr(&b, "data-to", &j.to_string());
                } else {
                    attr(&b, "disabled", "");
                }
            }
        }
    }

    fn edit_category(&mut self, id: &str) {
        if !self.admin() || !self.catalog_room() || self.alias().is_empty() {
            return;
        }
        if id == "categories-edit" {
            self.organizing = !self.organizing;
            self.sidebar();
            focus(id);
            return;
        }
        if !self.organizing {
            return;
        }
        let room = self.room_key();
        let orders = &mut self.family.options().category_orders;
        let mut target = None;
        if id == "categories-reset" {
            orders.remove(&room);
        } else {
            let Some((action, i)) = id
                .rsplit_once('-')
                .and_then(|(a, n)| Some((a, n.parse::<usize>().ok()?)))
            else {
                return;
            };
            let Some((key, _)) = self.groups.get(i) else {
                return;
            };
            let order = orders.entry(room.clone()).or_default();
            if action == "category-pin" {
                order.pin(key);
            } else if let Some(j) = element(id)
                .get_attribute("data-to")
                .and_then(|s| s.parse().ok())
            {
                if !order.swap(&self.groups, i, j, |r| &r.0) {
                    return;
                }
            } else {
                return;
            }
            if !order.custom() {
                orders.remove(&room);
            }
            target = Some((key.clone(), action));
        }
        self.save();
        self.order_categories();
        self.category_rows();
        let _ = element("categories-reset").toggle_attribute_with_force(
            "disabled",
            !self.category_order().is_some_and(CategoryOrder::custom),
        );
        if let Some((key, action)) = target {
            if let Some(i) = self.groups.iter().position(|(name, _)| name == &key) {
                let next = format!("{action}-{i}");
                if !element(&next).has_attribute("disabled") {
                    focus(&next);
                } else {
                    focus(&format!("category-pin-{i}"));
                }
            }
        } else {
            focus("categories-edit");
        }
    }
}

fn neighbor(lists: &[List], n: usize, step: isize) -> Option<usize> {
    let source = lists.get(n)?;
    if source.is_default == Some(true) {
        return None;
    }
    let mut at = n;
    loop {
        at = at.checked_add_signed(step)?;
        let other = lists.get(at)?;
        if other.is_default != Some(true) && other.kind == source.kind {
            return Some(at);
        }
    }
}

impl App {
    pub fn list_pinned(&self, list: &List) -> bool {
        self.admin()
            && list.is_default != Some(true)
            && self
                .family
                .options
                .get(&self.me().id)
                .is_some_and(|p| p.list_pins.contains(&list.id))
    }

    pub fn current_list(&self) -> Option<usize> {
        if self.mode != "stars" {
            return None;
        }
        let n = val("shelf").strip_prefix('f')?.parse::<usize>().ok()?;
        let list = self.me().portable_state.favorite_lists.get(n)?;
        (list.is_default != Some(true)).then_some(n)
    }

    pub fn open_list(&mut self, n: usize) {
        let Some(list) = self
            .me()
            .portable_state
            .favorite_lists
            .get(n)
            .filter(|l| l.is_default != Some(true))
        else {
            return;
        };
        self.category = match list.kind.as_deref() {
            Some("live") => "live",
            Some("series") => "series",
            _ => "films",
        }
        .into();
        if self.mode != "stars" {
            self.change_room("stars");
        }
        set("group", "");
        set("shelf", &format!("f{n}"));
        self.filters();
    }

    pub fn personal_row(
        &self,
        root: &Element,
        n: usize,
        list: &List,
        selected: bool,
        count: usize,
    ) {
        let line = styled(root, "div", "personal-row", "");
        let pinned = self.list_pinned(list);
        screen::side_row(
            &line,
            &format!("favorites-{n}"),
            if pinned { "star" } else { "folder" },
            &list.name,
            Some(count),
            selected,
            if pinned { "starred" } else { "" },
        );
        if self.admin() {
            let b = button(&line, &format!("list-options-{n}"), "•••");
            caption(&b, "Organiser la liste", &list.name);
            attr(&b, "aria-haspopup", "dialog");
        }
    }

    fn edit_list(&mut self, action: &str, n: usize) {
        if !self.admin() || self.mode != "stars" {
            return;
        }
        let lists = &self.me().portable_state.favorite_lists;
        let Some(list) = lists.get(n).filter(|l| l.is_default != Some(true)) else {
            return;
        };
        let pinned = self.list_pinned(list);
        match action {
            "options" => {
                let root = dialog("");
                root.first_element_child()
                    .unwrap()
                    .set_text_content(Some(&list.name));
                root.set_scroll_top(0);
                for (step, key, label) in [(-1, "up", "Monter"), (1, "down", "Descendre")] {
                    let b = button(&root, &format!("list-{key}-{n}"), label);
                    if neighbor(lists, n, step).is_none() {
                        attr(&b, "disabled", "");
                    }
                }
                let b = button(
                    &root,
                    &format!("list-pin-{n}"),
                    if pinned {
                        "Retirer du dock"
                    } else {
                        "Épingler au Dock"
                    },
                );
                pressed(&b.id(), pinned);
                let _ = root
                    .query_selector("button:enabled")
                    .unwrap()
                    .unwrap()
                    .unchecked_into::<HtmlElement>()
                    .focus();
            }
            "pin" => {
                let id = list.id.clone();
                toggle(&mut self.family.options().list_pins, &id);
                close();
                self.save();
                self.render_dock();
                self.update_list_pin();
                self.sidebar();
                focus(&format!("list-options-{n}"));
            }
            "up" | "down" => {
                let Some(to) = neighbor(lists, n, if action == "up" { -1 } else { 1 }) else {
                    return;
                };
                let selected = self.current_list();
                let mut p = self.me().clone();
                p.portable_state.favorite_lists.swap(n, to);
                self.family.edit(p);
                close();
                self.save();
                self.render_dock();
                if let Some(i) = selected {
                    let current = if i == n {
                        to
                    } else if i == to {
                        n
                    } else {
                        i
                    };
                    set("shelf", &format!("f{current}"));
                }
                self.filters();
                focus(&format!("list-options-{to}"));
            }
            _ => {}
        }
    }

    pub fn update_list_pin(&self) {
        let selected = self.current_list().filter(|_| self.admin());
        show("pin-list", selected.is_some());
        if let Some(i) = selected {
            let pinned = self.list_pinned(&self.me().portable_state.favorite_lists[i]);
            text(
                "pin-list",
                if pinned {
                    "Retirer du dock"
                } else {
                    "Afficher dans le dock"
                },
            );
            pressed("pin-list", pinned);
        }
    }

    pub fn sidebar_action(&mut self, id: &str) -> bool {
        if matches!(id, "categories-edit" | "categories-reset") || id.starts_with("category-") {
            self.edit_category(id);
        } else if id == "pin-list" {
            if let Some(n) = self.current_list() {
                self.edit_list("pin", n);
                focus(id);
            }
        } else if let Some((action, n)) = id
            .strip_prefix("list-")
            .and_then(|v| v.rsplit_once('-'))
            .and_then(|(a, n)| Some((a, n.parse().ok()?)))
        {
            self.edit_list(action, n);
        } else {
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_neighbors_skip_other_media_and_the_main_favorites() {
        let make = |kind: &str, main: bool| List {
            kind: Some(kind.into()),
            is_default: Some(main),
            ..List::default()
        };
        let rows = [
            make("movie", false),
            make("movie", true),
            make("series", false),
            make("movie", false),
        ];
        assert_eq!(neighbor(&rows, 0, 1), Some(3));
        assert_eq!(neighbor(&rows, 3, -1), Some(0));
        assert_eq!(neighbor(&rows, 1, 1), None);
        assert_eq!(neighbor(&rows, 2, -1), None);
        assert_eq!(neighbor(&rows, 0, -1), None);
        assert_eq!(neighbor(&rows, 3, 1), None);
    }

    #[test]
    fn sidebar_preferences_survive_reload_within_their_scope_only() {
        let mut a = App {
            mode: "films".into(),
            head: Some(Header {
                source: Source::Playlist(String::new()),
                alias: "first".into(),
                guide: None,
                saved_at: 0.,
                label: String::new(),
                ts: false,
                partial: false,
            }),
            ..Default::default()
        };
        let key = a.room_key();
        let opts = a.family.options();
        opts.category_orders
            .entry(key.clone())
            .or_default()
            .pin("Drama");
        opts.regions.insert(key, "en,fr".into());
        opts.list_pins.insert("personal".into());
        let mut list = List {
            id: "personal".into(),
            kind: Some("movie".into()),
            is_default: Some(false),
            ..Default::default()
        };
        a.family = serde_json::from_str(&serde_json::to_string(&a.family).unwrap()).unwrap();
        assert!(a.category_order().unwrap().pinned("Drama"));
        assert_eq!(a.saved_region(), "en,fr");
        list.name = "Renamed".into();
        assert!(a.list_pinned(&list));
        a.mode = "series".into();
        assert!(a.category_order().is_none());
        assert_eq!(a.saved_region(), "");
        a.mode = "films".into();
        a.head.as_mut().unwrap().alias = "second".into();
        assert!(a.category_order().is_none());
        assert_eq!(a.saved_region(), "");
        a.head.as_mut().unwrap().alias = "first".into();
        a.family.profiles.push(Profile {
            id: "guest".into(),
            name: "Guest".into(),
            ..Default::default()
        });
        a.family.active = 1;
        assert!(a.category_order().is_none());
        assert_eq!(a.saved_region(), "");
        assert!(!a.list_pinned(&list));
        a.family.options().list_pins.insert(list.id.clone());
        a.family.me_mut().is_child = true;
        assert!(!a.list_pinned(&list));
        let backup = a.family.backup(0).unwrap();
        assert!(!backup.contains("category_orders") && !backup.contains("list_pins"));
    }

    #[test]
    fn earlier_web_preferences_load_without_sidebar_customizations() {
        let opts: Appearance =
            serde_json::from_str(r#"{"regions":{"demo:films:films":"fr"}}"#).unwrap();
        assert_eq!(opts.regions["demo:films:films"], "fr");
        assert!(opts.category_orders.is_empty() && opts.list_pins.is_empty());
    }
}
