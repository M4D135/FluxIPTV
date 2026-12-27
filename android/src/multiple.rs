//! Actions of the historical catalogue toolbar. Store row numbers only for
//! the lifetime of this catalogue. Undo records only actual changes.
use crate::house::{Member, Section};
use dock_core::{Catalog, Kind};
use dock_playback::Bookmark;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Query,
    Filters,
    Several,
    Order,
    Refresh,
    Axis,
}
impl Tool {
    pub fn all(child: bool, live: bool) -> impl Iterator<Item = Self> {
        use Tool::*;
        [Query, Filters, Several, Order, Refresh, Axis]
            .into_iter()
            .filter(move |t| !(*t == Several && child || *t == Order && live))
    }
    pub fn advance(self, child: bool, live: bool, right: bool) -> Self {
        let keys = Self::all(child, live).collect::<Vec<_>>();
        let i = keys.iter().position(|v| *v == self).unwrap_or_default();
        keys[i
            .saturating_add_signed(if right { 1 } else { -1 })
            .min(keys.len() - 1)]
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Query => "Rechercher",
            Self::Filters => "Filtres de recherche",
            Self::Several => "Sélection multiple",
            Self::Order => "Changer l’ordre des titres",
            Self::Refresh => "Actualiser",
            Self::Axis => "Défilement du catalogue",
        }
    }
}
#[derive(Clone, Copy)]
pub enum Action {
    Exit,
    Hide,
    Star,
    Collect(usize),
    Seen(bool),
    Undo,
}
enum Change {
    Hide(String),
    Star(String),
    Add(usize, String),
    Mark(String, bool, Option<Bookmark>),
}
#[derive(Default)]
pub struct Batch {
    pub active: bool,
    pub selected: Vec<usize>,
    undo: Vec<Change>,
}
impl Batch {
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn toggle(&mut self, index: usize) {
        if let Some(i) = self.selected.iter().position(|k| *k == index) {
            self.selected.remove(i);
        } else {
            self.selected.push(index);
        }
    }
    pub fn apply(&mut self, action: Action, p: &mut Member, c: &Catalog, scope: &str) {
        self.active = false;
        let selected = std::mem::take(&mut self.selected);
        if p.child {
            self.undo.clear();
            return;
        }
        if matches!(action, Action::Exit) {
            return;
        }
        if matches!(action, Action::Undo) {
            for change in self.undo.drain(..).rev() {
                match change {
                    Change::Hide(id) => {
                        p.hidden.remove(&id);
                    }
                    Change::Star(id) => {
                        p.library.favorites.remove(&id);
                    }
                    Change::Add(index, id) => {
                        if let Some(f) = p
                            .folders
                            .get_mut(index)
                            .filter(|f| f.section == Section::Collection)
                        {
                            f.ids.retain(|v| v != &id);
                        }
                    }
                    Change::Mark(id, was, bookmark) => {
                        if was {
                            p.seen.insert(id.clone());
                        } else {
                            p.seen.remove(&id);
                        }
                        if let Some(bookmark) = bookmark {
                            p.library.history.entry(id).or_insert(bookmark);
                        }
                    }
                }
            }
            return;
        }
        let mut changes = vec![];
        for index in selected {
            let Some(it) = c.items.get(index).filter(|it| p.visible(it, scope)) else {
                continue;
            };
            let id = &it.id;
            match action {
                Action::Hide if p.hidden.insert(id.clone()) => {
                    changes.push(Change::Hide(id.clone()))
                }
                Action::Star if p.library.favorites.insert(id.clone()) => {
                    changes.push(Change::Star(id.clone()))
                }
                Action::Collect(n) => {
                    if let Some(f) = p
                        .folders
                        .get_mut(n)
                        .filter(|f| f.section == Section::Collection && !f.ids.contains(id))
                    {
                        f.ids.push(id.clone());
                        changes.push(Change::Add(n, id.clone()));
                    }
                }
                Action::Seen(value) if it.kind != Kind::Live && value != p.completed(id) => {
                    changes.push(Change::Mark(
                        id.clone(),
                        p.seen.contains(id),
                        p.library.history.get(id).cloned(),
                    ));
                    p.toggle_seen(id);
                }
                _ => {}
            }
        }
        if !changes.is_empty() {
            self.undo = changes;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{browse::demo, house::Folder};
    #[test]
    fn tools_keep_live_order_and_hide_multiple_for_children() {
        assert_eq!(Tool::Filters.advance(false, false, true), Tool::Several);
        assert_eq!(Tool::Filters.advance(true, false, true), Tool::Order);
        assert_eq!(Tool::Filters.advance(true, true, true), Tool::Refresh);
        assert_eq!(Tool::Axis.advance(false, true, true), Tool::Axis);
    }
    #[test]
    fn multiple_undo_keeps_existing_favorites_order_and_resume_and_skips_live() {
        let c = demo();
        let mut p = Member::new("Adulte", false);
        p.folders.push(Folder {
            name: "Soir".into(),
            section: Section::Collection,
            parent: None,
            ids: vec!["demo-1".into()],
        });
        p.library.favorites.insert("demo-1".into());
        p.record(&c.items[0], 11000, 190000, 10);
        let mut batch = Batch::default();
        for action in [
            Action::Star,
            Action::Collect(0),
            Action::Hide,
            Action::Seen(true),
        ] {
            for i in [2, 0, 1, 1, 1] {
                batch.toggle(i);
            }
            batch.apply(action, &mut p, &c, "demo");
            assert!(batch.can_undo() && batch.selected.is_empty());
            match action {
                Action::Star => assert_eq!(p.library.favorites.len(), 3),
                Action::Collect(_) => assert_eq!(p.folders[0].ids, ["demo-1", "demo-2", "demo-0"]),
                Action::Hide => assert_eq!(p.hidden.len(), 3),
                _ => assert!(p.completed("demo-0") && !p.completed("demo-1")),
            }
            batch.apply(Action::Undo, &mut p, &c, "demo");
            assert_eq!(p.library.favorites.len(), 1);
            assert!(p.library.favorites.contains("demo-1"));
            assert!(p.hidden.is_empty() && p.seen.is_empty());
            assert_eq!(p.folders[0].ids, ["demo-1"]);
            assert_eq!(p.resume("demo-0"), 11000);
        }
        p.child = true;
        batch.toggle(0);
        batch.apply(Action::Hide, &mut p, &c, "demo");
        assert!(p.hidden.is_empty());
    }
}
