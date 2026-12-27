//! Keep per-profile edition choices separate from provider playback addresses.
//! An edition must still belong to this film and be accessible to this profile.
use super::{variants, Catalog, Index, Kind, Personal};

pub fn matches_filter(filter: &str, code: &str) -> bool {
    filter.split(',').any(|s| s == code)
}
impl Index {
    pub fn editions_for(&self, c: &Catalog, source: &str, p: &Personal, row: usize) -> Vec<usize> {
        if !c
            .items
            .get(row)
            .is_some_and(|i| i.kind == Kind::Movie && p.permits(source, i))
        {
            return Vec::new();
        }
        let mut ids = std::iter::once(row)
            .chain(self.editions.others(row))
            .filter(|&i| c.items.get(i).is_some_and(|item| p.permits(source, item)))
            .collect::<Vec<_>>();
        ids.sort_unstable();
        ids
    }
    pub fn choose_edition(
        &self,
        c: &Catalog,
        source: &str,
        p: &mut Personal,
        row: usize,
        chosen: Option<usize>,
    ) -> bool {
        let options = self.editions_for(c, source, p, row);
        if options.len() < 2 || chosen.is_some_and(|id| !options.contains(&id)) {
            return false;
        }
        for id in options {
            p.film_choices.remove(&self.keys[id]);
        }
        if let Some(id) = chosen {
            p.film_choices.insert(self.keys[id].clone());
        }
        true
    }
    pub fn rank_editions(
        &self,
        c: &Catalog,
        source: &str,
        p: &Personal,
        row: usize,
        urls: &mut Vec<String>,
    ) {
        let candidates = self.editions_for(c, source, p, row);
        if candidates.is_empty() {
            urls.clear();
            return;
        }
        if candidates.len() == 1 {
            return;
        }
        let filter = p.group_filter.get(&format!("{source}-2"));
        let selected = candidates
            .iter()
            .find(|&&id| p.film_choices.contains(&self.keys[id]))
            .or_else(|| {
                candidates
                    .iter()
                    .find(|&&id| filter.is_some_and(|s| matches_filter(s, self.locales[id])))
            })
            .copied()
            .unwrap_or(row);
        for id in candidates {
            if id == row {
                continue;
            }
            let Some(url) = variants(&c.items[id], &[], 0).into_iter().next() else {
                continue;
            };
            if id == selected {
                urls.retain(|v| v != &url);
                urls.insert(0, url);
            } else if !urls.contains(&url) {
                urls.push(url)
            }
        }
    }
}

/// A key names a catalogue item, never a provider address. Different cuts
/// must not overwrite one another's progress when an alternate URL wins.
#[derive(Clone, Default)]
pub struct Timeline {
    key: String,
    length: f64,
}
impl Timeline {
    pub fn new(key: String, length: f64) -> Self {
        Self { key, length }
    }

    pub fn saved(profile: &Personal, key: String) -> Self {
        let length = profile
            .data
            .history
            .get(&key)
            .map_or(0., |entry| entry.length as f64 / 1000.);
        Self::new(key, length)
    }

    /// The second return value requests a decoder duration check *before*
    /// seeking. A same-edition engine change always uses the precise position
    /// held in memory, even with no persistent profile history.
    pub fn on(&self, profile: &Personal, key: &str, position: f64) -> (f64, Option<f64>) {
        if self.key == key {
            return (position, None);
        }
        if profile.data.history.contains_key(key) {
            return (profile.data.resume(key) as f64 / 1000., None);
        }
        if position > 0. && self.length > 0. && self.length.is_finite() {
            (position, Some(self.length))
        } else {
            (0., None)
        }
    }
}

impl Index {
    pub fn edition_for_address(
        &self,
        c: &Catalog,
        source: &str,
        p: &Personal,
        row: usize,
        url: &str,
    ) -> Option<usize> {
        if c.items.get(row)?.url == url {
            return None;
        }
        self.editions_for(c, source, p, row)
            .into_iter()
            .find(|&n| c.items[n].url == url)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{digest, search, Item, Library, Query};
    fn films() -> (Catalog, Index) {
        let mut c = Catalog::default();
        for (i, title) in [
            "Les marées (2024) HD VF",
            "Les marées (2024) 4K VO",
            "Les marées (1984) HD",
            "Les marées (2024) extended",
            "Les marées (2024) 720p",
        ]
        .into_iter()
        .enumerate()
        {
            c.items.push(Item {
                kind: Kind::Movie,
                id: format!("film-{i}"),
                title: title.into(),
                url: format!("https://example.invalid/{i}.mp4"),
                group: format!("G{i}"),
                ..Default::default()
            });
        }
        let i = Index::from_catalog(&c, "a");
        (c, i)
    }
    #[test]
    fn sidebar_counts_exclude_hidden_groups_before_a_category_is_selected() {
        let (c, i) = films();
        let mut profile = Personal::default();
        for n in 0..2 {
            profile.data.favorites.insert(i.keys[n].clone());
            profile.record(&i.keys[n], 1100., 7200., 123);
        }
        profile.hidden.insert(digest("a/G1"));
        let query = Query {
            tab: 2,
            text: "".into(),
            scope: 0,
            source: "a".into(),
            facet: None,
            group: Some("G0".into()),
            list: None,
        };
        let shown = search(&c, &i, &profile, &query);
        assert_eq!(shown.matches, [0]);
        assert_eq!(
            shown.sidebar,
            crate::SidebarCounts {
                all: 4,
                favorites: 1,
                continue_watching: 1
            }
        );
        profile.child = true;
        profile.allowed.insert(i.keys[4].clone());
        let shown = search(&c, &i, &profile, &query);
        assert!(shown.matches.is_empty());
        assert_eq!(
            shown.sidebar,
            crate::SidebarCounts {
                all: 1,
                ..Default::default()
            }
        );
    }
    #[test]
    fn version_playback_and_fallback_stay_inside_the_movie() {
        let (c, i) = films();
        let mut p = Library::default();
        assert_eq!(i.editions_for(&c, "a", &p, 0), [0, 1, 4]);
        assert!(!i.choose_edition(&c, "a", &mut p, 0, Some(3)));
        assert!(i.choose_edition(&c, "a", &mut p, 0, Some(1)));
        let mut revived = Library::from_json(&serde_json::to_string(&p).unwrap()).unwrap();
        let urls = |p: &Personal| {
            let mut list = vec![c.items[0].url.clone()];
            i.rank_editions(&c, "a", p, 0, &mut list);
            list
        };
        assert_eq!(urls(&revived)[0], c.items[1].url);
        assert!(revived.switch("A", true));
        revived.allowed.insert(i.keys[0].clone());
        assert_eq!(urls(&revived), [c.items[0].url.as_str()]);
        assert!(!i.choose_edition(&c, "a", &mut revived, 0, Some(1)));
        revived.switch("Principal", false);
        revived.hidden.insert(digest("a/G1"));
        assert!(!urls(&revived).contains(&c.items[1].url));
        revived.hidden.clear();
        assert!(i.choose_edition(&c, "a", &mut revived, 0, None));
        assert_eq!(urls(&revived)[0], c.items[0].url);
        assert!(!serde_json::to_string(&revived)
            .unwrap()
            .contains("example.invalid"));
    }
    #[test]
    fn countries_and_languages_accept_multiple_codes_and_empty_country() {
        let mut c = Catalog::default();
        for title in [
            "FR: Cinéma",
            "DE: Nachrichten",
            "ES: Cine",
            "Autre",
            "FR: météo",
        ] {
            c.items.push(Item {
                kind: Kind::Live,
                title: title.into(),
                group: title.into(),
                ..Default::default()
            });
        }
        let index = Index::from_catalog(&c, "t");
        let matches = |code: &str| {
            search(
                &c,
                &index,
                &Personal::default(),
                &Query {
                    tab: 1,
                    scope: 0,
                    source: "t".into(),
                    text: "".into(),
                    facet: Some(code.into()),
                    group: None,
                    list: None,
                },
            )
            .matches
        };
        assert_eq!(matches("DE,FR"), [0, 1, 4]);
        assert_eq!(matches("unclassified"), [3]);
        assert_eq!(matches("unclassified,ES"), [2, 3]);
        assert!(matches_filter("vo,en", "en"));
        assert!(!matches_filter("vo,en", "e"));
    }
    #[test]
    fn version_resumes_the_right_timeline_and_preserves_old_history() {
        let (c, i) = films();
        let mut profile = Personal::default();
        profile.record(&i.keys[0], 1100., 7200., 1);
        let source = Timeline::saved(&profile, i.keys[0].clone());
        let target = i
            .edition_for_address(&c, "a", &profile, 0, &c.items[1].url)
            .unwrap();
        assert_eq!(target, 1);
        assert_eq!(
            source.on(&profile, &i.keys[target], 1100.),
            (1100., Some(7200.))
        );
        assert_eq!(
            i.edition_for_address(&c, "a", &profile, 0, &c.items[3].url),
            None
        );
        profile.record(&i.keys[target], 332., 8100., 2);
        assert_eq!(source.on(&profile, &i.keys[target], 1100.), (332., None));
        assert_eq!(source.on(&profile, &i.keys[0], 1103.45), (1103.45, None));
        assert_eq!(profile.data.resume(&i.keys[0]), 1100000);
        profile.hidden.insert(digest("a/G1"));
        assert_eq!(
            i.edition_for_address(&c, "a", &profile, 0, &c.items[1].url),
            None
        );
        profile.clear_history();
        assert_eq!(
            Timeline::saved(&profile, i.keys[0].clone()).on(&profile, &i.keys[target], 1100.),
            (0., None)
        );
    }
    #[test]
    fn switching_engines_keeps_the_successful_fallback_first() {
        let mut routes = crate::Routes::new(&["a".into(), "b".into()], false, 4);
        routes.pop();
        routes.pop();
        assert_eq!(routes.pop(), Some(("b".to_string(), false)));
        let mut list = vec!["a".to_string(), "b".to_string()];
        routes.prefer_playing(&mut list);
        assert_eq!(list, ["b", "a"]);
        let mut removed = vec!["a".to_string()];
        routes.prefer_playing(&mut removed);
        assert_eq!(removed, ["a"]);
    }
}
