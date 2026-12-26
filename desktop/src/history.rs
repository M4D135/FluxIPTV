//! Roll up episodes for the catalogue while preserving their own bookmarks.
//! A channel has no seek position. Only a decoded frame makes it recent.
use super::*;
use dock_playback::Bookmark;
use std::collections::HashMap;

#[derive(Default)]
pub struct History<'a> {
    recent: HashMap<&'a str, &'a Bookmark>,
    ongoing: HashMap<&'a str, (&'a str, &'a Bookmark)>,
}
impl<'a> History<'a> {
    pub fn from(lib: &'a Library) -> Self {
        let mut out = Self::default();
        for (id, b) in &lib.history {
            let parent = id
                .split_once(":episode:")
                .map_or(id.as_str(), |(series, _)| series);
            if out.recent.get(parent).is_none_or(|a| a.seen <= b.seen) {
                out.recent.insert(parent, b);
            }
            if lib.resume(id) > 0
                && out
                    .ongoing
                    .get(parent)
                    .is_none_or(|(_, a)| a.seen <= b.seen)
            {
                out.ongoing.insert(parent, (id, b));
            }
        }
        out
    }
    pub fn has(&self, id: &str) -> bool {
        self.recent.contains_key(id)
    }
    pub fn progress(&self, id: &str) -> Option<&'a str> {
        self.ongoing.get(id).map(|p| p.0)
    }
    pub fn order(&self, id: &str, resume: bool) -> u64 {
        if resume {
            self.ongoing.get(id).map_or(0, |p| p.1.seen)
        } else {
            self.recent.get(id).map_or(0, |b| b.seen)
        }
    }
}
pub fn visit(lib: &mut Library, id: &str, seen: u64) {
    if !id.is_empty() {
        lib.history.insert(
            id.to_string(),
            Bookmark {
                at: 0,
                length: 0,
                seen,
            },
        );
    }
}
pub fn forget(lib: &mut Library, id: &str) {
    lib.history.retain(|key, _| {
        key != id
            && key
                .split_once(":episode:")
                .is_none_or(|(series, _)| series != id)
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn history_rolls_up_episodes_without_merging_positions() {
        let mut d = Dock::default();
        d.catalog.items = vec![
            Item {
                id: "channel".into(),
                kind: Kind::Live,
                ..Default::default()
            },
            Item {
                id: "show".into(),
                kind: Kind::Series,
                ..Default::default()
            },
            Item {
                id: "show2".into(),
                kind: Kind::Series,
                ..Default::default()
            },
        ];
        visit(&mut d.lib, "channel", 41);
        d.lib.record("show:episode:1", 42000, 100000, 42);
        d.lib.record("show:episode:2", 100000, 100000, 44);
        d.lib.record("show2:episode:1", 10000, 100000, 43);
        d.desk.index(&d.catalog);
        d.desk.library(&d.lib);
        assert_eq!(d.desk.recent, [1, 2, 0]);
        d.tab = 5;
        d.filter();
        assert_eq!(d.results, [2, 1]);
        d.tab = 0;
        d.desk.space = 9;
        d.filter();
        assert_eq!(d.results, [1, 2, 0]);
        forget(&mut d.lib, "show");
        d.filter();
        assert_eq!(d.results, [2, 0]);
        assert_eq!(d.lib.resume("show2:episode:1"), 10000);
        assert_eq!(d.lib.resume("channel"), 0);
    }
}
