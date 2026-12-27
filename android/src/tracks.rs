//! Track numbers belong to a decoder instance. Persist only a stable label
//! fingerprint per title (and, for episodes, per series) in this profile.
use crate::house::checked_text;
use dock_core::{Item, Kind};
use ring::digest::{digest, SHA256};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

type Key = [u8; 32];
fn key(s: &str) -> Key {
    let mut result = [0; 32];
    result.copy_from_slice(digest(&SHA256, s.as_bytes()).as_ref());
    result
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Choice {
    Off,
    Named(Key),
}
impl Choice {
    pub fn from_track(id: i32, label: &str) -> Option<Self> {
        if id < 0 {
            return Some(Self::Off);
        }
        let raw = checked_text(label.trim().trim_start_matches('✓'), 160)?;
        Some(Self::Named(key(&raw.to_lowercase())))
    }
    pub fn resolve(&self, list: &[(i32, String)]) -> Option<i32> {
        let mut matches = list
            .iter()
            .filter(|(id, name)| Self::from_track(*id, name) == Some(*self));
        let id = matches.next()?.0;
        matches.next().is_none().then_some(id)
    }
}
type Pair = [Option<Choice>; 2];
#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Choices(VecDeque<(Key, Pair)>);
impl Choices {
    fn keys<'a>(item: &'a Item, series: Option<&'a Item>) -> impl Iterator<Item = Key> + 'a {
        std::iter::once(item)
            .filter(|i| matches!(i.kind, Kind::Movie | Kind::Episode))
            .chain(series.filter(|it| item.kind == Kind::Episode && it.kind == Kind::Series))
            .filter(|it| !it.id.is_empty())
            .map(|it| key(&it.id))
    }
    pub fn remember(&mut self, item: &Item, series: Option<&Item>, sub: bool, value: Choice) {
        for id in Self::keys(item, series) {
            let mut tracks = self
                .0
                .iter()
                .position(|(k, _)| *k == id)
                .and_then(|i| self.0.remove(i))
                .map_or([None; 2], |(_, pair)| pair);
            tracks[sub as usize] = Some(value);
            self.0.push_front((id, tracks));
            self.0.truncate(200);
        }
    }
    pub fn get(&self, item: &Item, series: Option<&Item>, sub: bool) -> Option<Choice> {
        Self::keys(item, series)
            .find_map(|id| self.0.iter().find(|(k, _)| *k == id)?.1[sub as usize])
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn track_ids_may_change_but_ambiguous_names_and_sensitive_labels_are_rejected() {
        let french = Choice::from_track(1, "✓  Français 5.1").unwrap();
        let mut list = vec![
            (-1, "Off".into()),
            (1, "English".into()),
            (7, "  Français 5.1".into()),
        ];
        assert_eq!(french.resolve(&list), Some(7));
        assert_eq!(Choice::Off.resolve(&list), Some(-1));
        list.push((8, "FRANÇAIS 5.1".into()));
        assert_eq!(french.resolve(&list), None);
        assert!(Choice::from_track(1, "https://media.invalid/sub.srt").is_none());
        assert!(Choice::from_track(1, "").is_none());
    }
    #[test]
    fn profile_scopes_titles_and_series_and_keeps_only_the_last_two_hundred() {
        let item = |id: &str, kind| Item {
            id: id.into(),
            kind,
            ..Default::default()
        };
        let series = item("series-a", Kind::Series);
        let episode = item("episode-1", Kind::Episode);
        let next = item("episode-2", Kind::Episode);
        let french = Choice::from_track(5, "Français").unwrap();
        let mut choices = Choices::default();
        choices.remember(&episode, Some(&series), false, french);
        choices.remember(&next, Some(&series), true, Choice::Off);
        let data = serde_json::to_string(&choices).unwrap();
        assert!(!data.contains("episode-1") && !data.contains("Français"));
        let mut choices: Choices = serde_json::from_str(&data).unwrap();
        assert!(choices.get(&next, None, false).is_none());
        assert!(choices.get(&next, Some(&series), false) == Some(french));
        assert!(choices.get(&episode, Some(&series), true) == Some(Choice::Off));
        assert!(choices
            .get(&item("live", Kind::Live), Some(&series), true)
            .is_none());
        for i in 0..250 {
            choices.remember(
                &item(&format!("movie:{i}"), Kind::Movie),
                None,
                true,
                Choice::Off,
            );
        }
        assert_eq!(choices.0.len(), 200);
        assert!(choices.get(&episode, Some(&series), false).is_none());
    }
}
