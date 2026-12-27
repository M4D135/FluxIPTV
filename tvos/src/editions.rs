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
}
