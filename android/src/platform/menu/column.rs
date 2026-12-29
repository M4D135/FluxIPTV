use super::*;
use Command::*;

impl Menu {
    pub(super) fn focus_category(&mut self, name: &str) {
        if let Some(i) = self
            .rows
            .iter()
            .position(|(_, cmd)| matches!(cmd, PinCategory(key) | Facet(0,key) if key == name))
        {
            self.selected = i;
        }
    }
}

impl App {
    pub(super) fn column(&self, m: &mut Menu) {
        let p = &self.house.current;
        let t = |s| crate::locale::label(p.settings.language, s);
        let b = self.root();
        let room = b.filter;
        let editing = matches!(m.page, Page::Categories);
        let can_edit = matches!(room, 1..=3) && !self.scope.is_empty();
        let groups = b.sidebar_groups(
            p,
            &self.scope,
            room,
            matches!(self.selection.deck, Deck::Folder(_)),
        );
        let order = p.category_order(&self.scope, room);
        if editing {
            m.head(
                t("Organiser"),
                t("OK ★ Épingler ou désépingler    ← Monter    → Descendre"),
            );
            m.row(
                if crate::locale::english(p.settings.language) {
                    "Done"
                } else {
                    "Terminé"
                },
                Back,
            );
            if order.is_some_and(|o| o.custom()) {
                m.row(t("Rétablir l’ordre initial"), ResetCategories);
            }
        } else {
            m.head(t("Catégories"), "");
            if room == 4 || matches!(self.selection.deck, Deck::Folder(_)) {
                m.head(t("Favoris"), t("OK pour ouvrir une liste ou l’organiser."));
                m.row(t("Mes favoris"), Select(4, Deck::All));
                for (i, f) in p.lists() {
                    if self.selection.deck == Deck::Folder(i) {
                        m.selected = m.rows.len();
                    }
                    let pinned = if p.dock.has_folder(i, f.section) {
                        "★  "
                    } else {
                        ""
                    };
                    m.open(
                        format!("{pinned}{}   ·   {}   •••", f.name, t(f.list_label())),
                        Page::Folder(i),
                    );
                }
                m.open(t("Mes dossiers et recherches"), Page::Folders(None));
            }
            if matches!(room, 2 | 3) {
                m.row(
                    t(if room == 2 {
                        "Tous les films"
                    } else {
                        "Toutes les séries"
                    }),
                    Select(room, Deck::All),
                );
                m.row(t("À reprendre"), Select(5, Deck::All));
                m.row(t("Favoris"), Select(4, Deck::All));
                m.open(t("Genres"), Page::Genre);
                m.open(t("Collections"), Page::Folders(None));
                m.open(t("Années"), Page::Year);
                m.open(t("Dossiers"), Page::Locations);
            }
            if matches!(room, 1..=3) {
                let facet = if room == 1 { COUNTRY } else { LANGUAGE };
                m.open(
                    format!(
                        "{}    •    {}",
                        t(if facet == COUNTRY { "Pays" } else { "Langues" }),
                        self.selection.summary(facet, p.settings.language)
                    ),
                    Page::Facet(facet),
                );
            }
            if !self.browser.episodes
                && self.selection.deck != Deck::Hidden
                && self
                    .browser
                    .current()
                    .is_some_and(|it| it.kind == Kind::Live)
            {
                m.row(t("Guide TV et replay"), Guide);
            }
            m.row(t("Tous"), Facet(0, String::new()));
            if can_edit && (!groups.rows.is_empty() || order.is_some()) {
                m.open(t("Organiser"), Page::Categories);
            }
        }
        let first = m.rows.len();
        for (name, count) in groups.rows {
            let pin = order.is_some_and(|o| o.pinned(name));
            let star = if pin {
                "★  "
            } else if editing {
                "☆  "
            } else {
                ""
            };
            if name == self.selection.group || editing && first == m.rows.len() {
                m.selected = m.rows.len();
            }
            if editing {
                m.row(format!("{star}{name}"), PinCategory(name.into()));
            } else {
                m.row(format!("{star}{name}   ·   {count}"), Facet(0, name.into()));
            }
        }
    }

    pub(super) fn change_category(&mut self, name: Option<String>) {
        let room = self.root().filter;
        self.house
            .current
            .edit_categories(&self.scope, room, |order| {
                if let Some(ref key) = name {
                    order.pin(key);
                } else {
                    order.reset();
                }
            });
        self.save();
        self.rebuild();
        if let (Some(key), Some(m)) = (name, self.menu.last_mut()) {
            m.focus_category(&key);
        }
    }

    // Same left/right gesture as Dock order. Use the already-authorized
    // menu rows, without rescanning the catalogue when holding the D-pad.
    pub(super) fn category_key(&mut self, key: i32) -> bool {
        if !matches!(key, 21 | 22) {
            return false;
        }
        let room = self.root().filter;
        let Some(m) = self
            .menu
            .last_mut()
            .filter(|m| matches!(m.page, Page::Categories))
        else {
            return false;
        };
        let first = m
            .rows
            .iter()
            .take_while(|(_, c)| !matches!(c, PinCategory(_)))
            .count();
        let Some(a) = m.selected.checked_sub(first) else {
            return true;
        };
        let Some(b) = a.checked_add_signed(if key == 21 { -1 } else { 1 }) else {
            return true;
        };
        let mut moved = false;
        self.house
            .current
            .edit_categories(&self.scope, room, |order| {
                moved = order.swap(&m.rows[first..], a, b, |(_, c)| match c {
                    PinCategory(name) => name,
                    _ => unreachable!(),
                });
            });
        if moved {
            m.rows.swap(first + a, first + b);
            m.selected = first + b;
            if first == 1 {
                m.rows.insert(
                    1,
                    (
                        crate::locale::label(
                            self.house.current.settings.language,
                            "Rétablir l’ordre initial",
                        )
                        .into(),
                        ResetCategories,
                    ),
                );
                m.selected += 1;
            }
            self.save();
        }
        true
    }
}
