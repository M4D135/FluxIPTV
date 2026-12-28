//! Categories belong to the current source and room. Personal lists keep their
//! original indices: deck selection, undo, parent links and the Dock use them.
use super::{Browser, Folder, Member, Section};
use dock_core::{sidebar::CategoryOrder, Item, Kind};
use std::collections::HashMap;

#[derive(Default)]
pub struct Groups<'a> {
    pub rows: Vec<(&'a str, usize)>,
    pub total: usize,
    pub stars: usize,
}

impl Member {
    pub fn category_order(&self, scope: &str, room: usize) -> Option<&CategoryOrder> {
        self.categories.get(&format!("{scope}:{room}"))
    }

    pub fn edit_categories(
        &mut self,
        scope: &str,
        room: usize,
        edit: impl FnOnce(&mut CategoryOrder),
    ) {
        if scope.is_empty() || !matches!(room, 1..=3) {
            return;
        }
        let key = format!("{scope}:{room}");
        let order = self.categories.entry(key.clone()).or_default();
        edit(order);
        if !order.custom() {
            self.categories.remove(&key);
        }
    }

    fn groups<'a>(
        &self,
        scope: &str,
        room: usize,
        items: impl Iterator<Item = &'a Item>,
    ) -> Groups<'a> {
        let mut positions = HashMap::new();
        let mut groups = Groups::default();
        for it in items {
            let eligible = match room {
                1 => it.kind == Kind::Live,
                2 => it.kind == Kind::Movie,
                3 => it.kind == Kind::Series,
                4 => self.library.favorites.contains(&it.id),
                5 => self.resume(&it.id) > 0,
                _ => true,
            };
            if !eligible || !self.visible(it, scope) {
                continue;
            }
            groups.total += 1;
            groups.stars += usize::from(self.library.favorites.contains(&it.id));
            if !it.group.is_empty() {
                let i = positions.entry(it.group.as_str()).or_insert_with(|| {
                    groups.rows.push((&it.group, 0));
                    groups.rows.len() - 1
                });
                groups.rows[*i].1 += 1;
            }
        }
        if let Some(order) = self.category_order(scope, room) {
            order.arrange(&mut groups.rows, |row| row.0);
        }
        groups
    }

    pub fn ordered_folders(&self) -> impl Iterator<Item = (usize, &Folder)> {
        self.dock
            .folder_order(self.folders.len())
            .into_iter()
            .map(|i| (i, &self.folders[i]))
    }

    pub fn lists(&self) -> Vec<(usize, &Folder)> {
        let mut lists = self
            .ordered_folders()
            .filter(|(_, f)| f.personal())
            .collect::<Vec<_>>();
        lists.sort_by_key(|(_, f)| f.list_kind());
        lists
    }

    pub fn neighbour_list(&self, id: usize, delta: isize) -> Option<usize> {
        let folder = self.folders.get(id).filter(|f| f.personal())?;
        let ids = self.lists();
        let i = ids.iter().position(|&(v, _)| v == id)?;
        let (other, target) = ids.get(i.checked_add_signed(delta)?)?;
        (target.list_kind() == folder.list_kind()).then_some(*other)
    }

    pub fn move_list(&mut self, id: usize, delta: isize) -> bool {
        let Some(other) = self.neighbour_list(id, delta) else {
            return false;
        };
        self.dock.move_folder(self.folders.len(), id, other)
    }

    pub fn pin_list(&mut self, id: usize) {
        if self.folders.get(id).is_some_and(Folder::personal) {
            self.dock.toggle_folder(id);
        }
    }
}

impl Folder {
    pub fn personal(&self) -> bool {
        self.parent.is_none() && self.section != Section::Dock
    }
    fn list_kind(&self) -> usize {
        match self.section {
            Section::Favorites(Kind::Live) => 0,
            Section::Favorites(Kind::Movie) => 1,
            Section::Favorites(_) => 2,
            _ => 3,
        }
    }
    pub fn list_label(&self) -> &'static str {
        if self.section == Section::Dock {
            "Dock"
        } else {
            ["Chaînes TV", "Films", "Séries", "Collections"][self.list_kind()]
        }
    }
}

impl Browser {
    pub fn sidebar_groups<'a>(
        &'a self,
        p: &Member,
        scope: &str,
        room: usize,
        folder: bool,
    ) -> Groups<'a> {
        if folder {
            return p.groups(
                scope,
                0,
                self.matches
                    .iter()
                    .filter_map(|&i| self.catalog.items.get(i)),
            );
        }
        let items = self.catalog.items.iter().filter(|it| {
            room != self.filter
                || super::regions::matches(it, &self.region_codes[0], &self.region_codes[1])
        });
        p.groups(scope, room, items)
    }
}
