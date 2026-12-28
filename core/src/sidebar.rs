//! Custom order applies to provider categories, never to the titles inside them.
//! Each profile stores one instance per source and section.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, HashSet};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CategoryOrder {
    pins: BTreeSet<String>,
    order: Vec<String>,
}

impl CategoryOrder {
    pub fn custom(&self) -> bool {
        !self.order.is_empty() || !self.pins.is_empty()
    }

    pub fn pinned(&self, key: &str) -> bool {
        self.pins.contains(key)
    }

    pub fn pin(&mut self, key: &str) -> bool {
        if self.pins.remove(key) {
            return false;
        }
        self.pins.insert(key.to_owned())
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn arrange<T>(&self, rows: &mut [T], key: impl Fn(&T) -> &str) {
        if !self.custom() || rows.len() < 2 {
            return;
        }
        let mut ranks = HashMap::with_capacity(self.order.len());
        for (i, k) in self.order.iter().enumerate() {
            // Use the same first occurrence as swap for imported duplicate ranks.
            ranks.entry(k.as_str()).or_insert(i);
        }
        rows.sort_by_cached_key(|row| {
            let k = key(row);
            (!self.pinned(k), ranks.get(k).copied().unwrap_or(usize::MAX))
        });
    }

    /// Keep unavailable categories in their existing slots, even across a refresh.
    pub fn swap<T>(&mut self, rows: &[T], a: usize, b: usize, key: impl Fn(&T) -> &str) -> bool {
        let (Some(a), Some(b)) = (rows.get(a), rows.get(b)) else {
            return false;
        };
        let (a, b) = (key(a), key(b));
        if a == b || self.pinned(a) != self.pinned(b) {
            return false;
        }
        let mut known: HashSet<_> = self.order.iter().map(String::as_str).collect();
        let new: Vec<_> = rows
            .iter()
            .map(key)
            .filter(|k| known.insert(*k))
            .map(str::to_owned)
            .collect();
        self.order.extend(new);
        let (Some(i), Some(j)) = (
            self.order.iter().position(|k| k == a),
            self.order.iter().position(|k| k == b),
        ) else {
            return false;
        };
        self.order.swap(i, j);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_profiles_start_in_provider_order_and_reset_restores_it() {
        let mut saved: CategoryOrder = serde_json::from_str("{}").unwrap();
        let original = ["B", "A", "E", "D", "C"];
        assert!(!saved.custom());
        assert!(saved.pin("D"));
        assert!(saved.pin("E"));
        let mut rows = original;
        saved.arrange(&mut rows, |s| *s);
        assert_eq!(rows, ["E", "D", "B", "A", "C"]);
        assert!(!saved.pin("D"));
        assert!(saved.swap(&rows, 3, 4, |s| *s));
        saved.reset();
        assert_eq!(saved, CategoryOrder::default());
        rows = original;
        saved.arrange(&mut rows, |s| *s);
        assert_eq!(rows, original);
    }

    #[test]
    fn hidden_ranks_survive_filter_and_restart_with_counts_attached() {
        let mut saved: CategoryOrder =
            serde_json::from_str(r#"{"order":["A","B","C","D"]}"#).unwrap();
        assert!(saved.swap(&["A", "C"], 0, 1, |s| *s));
        saved.pin("D");
        let restored: CategoryOrder =
            serde_json::from_slice(&serde_json::to_vec(&saved).unwrap()).unwrap();
        let mut rows = [("F", 6), ("A", 1), ("E", 5), ("D", 4), ("B", 2), ("C", 3)];
        restored.arrange(&mut rows, |row| row.0);
        assert_eq!(
            rows,
            [("D", 4), ("C", 3), ("B", 2), ("A", 1), ("F", 6), ("E", 5)]
        );
        assert_eq!(saved, restored);
    }

    #[test]
    fn invalid_moves_do_not_change_preferences_or_invent_ranks() {
        let rows = ["A", "B", "A", "C"];
        let mut saved = CategoryOrder::default();
        saved.pin("B");
        let before = saved.clone();
        for (a, b) in [(0, 1), (0, 0), (0, 2), (4, 0), (1, usize::MAX)] {
            assert!(!saved.swap(&rows, a, b, |s| *s));
        }
        assert_eq!(saved, before);
        assert!(saved.swap(&rows, 0, 3, |s| *s));
        assert_eq!(saved.order, ["C", "B", "A"]);
    }

    #[test]
    fn duplicate_ranks_after_import_use_the_first_position_consistently() {
        let mut saved: CategoryOrder = serde_json::from_str(r#"{"order":["B","A","B"]}"#).unwrap();
        let mut rows = ["A", "B"];
        saved.arrange(&mut rows, |s| *s);
        assert_eq!(rows, ["B", "A"]);
        assert!(saved.swap(&rows, 0, 1, |s| *s));
        saved.arrange(&mut rows, |s| *s);
        assert_eq!(rows, ["A", "B"]);
    }
}
