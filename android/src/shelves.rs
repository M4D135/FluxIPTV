//! Portable smart shelves evaluate only information already opened locally.
//! They must not trigger per-title requests when a large list is restored.
use crate::house::Member;
use dock_core::{Item, MovieInfo};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Criteria {
    pub genre: String,
    pub person: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    min_year: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_year: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    min_minutes: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_minutes: Option<u16>,
}
struct Facts {
    genre: String,
    people: String,
    year: Option<u16>,
    minutes: Option<u64>,
}
#[derive(Default)]
pub struct Details(BTreeMap<String, Facts>);
impl Details {
    pub fn remember(&mut self, id: &str, m: &MovieInfo) {
        if self.0.len() >= 512 && !self.0.contains_key(id) {
            self.0.pop_first();
        }
        let year = m.release_date.get(..4).and_then(|v| v.parse().ok());
        self.0.insert(
            id.into(),
            Facts {
                genre: m.genre.chars().take(256).collect(),
                people: format!(
                    "{} {}",
                    m.director.chars().take(512).collect::<String>(),
                    m.cast.chars().take(2048).collect::<String>()
                ),
                year,
                minutes: crate::film::minutes(&m.duration),
            },
        );
    }
}
fn between(value: Option<u64>, min: Option<u16>, max: Option<u16>) -> bool {
    (min.is_none() && max.is_none())
        || value
            .is_some_and(|v| min.is_none_or(|a| v >= a as u64) && max.is_none_or(|a| v <= a as u64))
}
impl Criteria {
    pub fn set_year(&mut self, year: Option<u16>) {
        self.min_year = year;
        self.max_year = year;
    }
    pub fn matches(&self, item: &Item, member: &Member, details: &Details) -> bool {
        if self.min_minutes.is_some() || self.max_minutes.is_some() {
            let time = member
                .library
                .history
                .get(&item.id)
                .map(|h| h.length)
                .filter(|v| *v > 0)
                .map(|v| v.div_ceil(60000))
                .or_else(|| details.0.get(&item.id).and_then(|f| f.minutes));
            if !between(time, self.min_minutes, self.max_minutes) {
                return false;
            }
        }
        if self.min_year.is_none()
            && self.max_year.is_none()
            && self.genre.is_empty()
            && self.person.is_empty()
        {
            return true;
        }
        let info = details.0.get(&item.id);
        if self.min_year.is_some() || self.max_year.is_some() {
            let year = info
                .and_then(|m| m.year)
                .or(item.year)
                .or_else(|| dock_core::discovery::title(&item.title).and_then(|(_, stamp)| stamp));
            if !between(year.map(u64::from), self.min_year, self.max_year) {
                return false;
            }
        }
        if !self.genre.is_empty() {
            let needle = self.genre.to_lowercase();
            if !item.group.to_lowercase().contains(&needle)
                && !item
                    .genre
                    .as_deref()
                    .is_some_and(|s| s.to_lowercase().contains(&needle))
                && !info.is_some_and(|m| m.genre.to_lowercase().contains(&needle))
            {
                return false;
            }
        }
        self.person.is_empty()
            || info.is_some_and(|m| {
                m.people
                    .to_lowercase()
                    .contains(&self.person.to_lowercase())
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opened_duration_filters_unseen_films_but_measured_length_wins() {
        let mut p = Member::new("Maison", false);
        let item = Item {
            id: "movie:42".into(),
            kind: dock_core::Kind::Movie,
            ..Default::default()
        };
        let mut details = Details::default();
        let short = Criteria {
            min_minutes: Some(90),
            max_minutes: Some(95),
            ..Default::default()
        };
        assert!(!short.matches(&item, &p, &details));
        details.remember(
            &item.id,
            &MovieInfo {
                duration: "01:32:10".into(),
                ..Default::default()
            },
        );
        assert!(short.matches(&item, &p, &details));
        p.record(&item, 90_000, 6_000_000, 1715840000);
        assert!(!short.matches(&item, &p, &details));
    }
}
