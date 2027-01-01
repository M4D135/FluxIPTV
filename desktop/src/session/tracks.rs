//! TrackMemory.swift. Stream identifiers belong to one open file. Choices
//! that follow an episode must instead be resolved against the new labels.
use super::{Duration, Instant, Session};
use crate::personal::{Person, TrackChoice};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

type Track = (i32, String, bool);

// LibVLC's localized language names. Do not treat file naming conventions
// such as VFQ or TrueFrench as translations of a language.
pub(crate) fn language_name(word: &str) -> Option<&'static str> {
    Some(match word {
        "francais" | "french" => "fr",
        "english" | "anglais" | "ingles" => "en",
        "espanol" | "spanish" | "espagnol" | "castellano" => "es",
        "deutsch" | "german" | "allemand" => "de",
        "italiano" | "italian" | "italien" => "it",
        "portugues" | "portuguese" | "portugais" => "pt",
        "russian" | "russe" | "русский" => "ru",
        "japanese" | "japonais" | "日本語" => "ja",
        "chinese" | "chinois" | "中文" => "zh",
        "arabic" | "arabe" | "العربية" => "ar",
        "dutch" | "nederlands" | "neerlandais" => "nl",
        "polish" | "polski" | "polonais" => "pl",
        "turkish" | "turkce" | "turc" => "tr",
        "korean" | "coreen" | "한국어" | "한국어" => "ko",
        _ => return None,
    })
}

fn code(word: &str) -> Option<&'static str> {
    Some(match word {
        "fre" | "fra" | "fr" | "vf" | "vff" | "vfq" | "truefrench" => "fr",
        "eng" | "en" => "en",
        "spa" | "es" => "es",
        "ger" | "deu" | "de" => "de",
        "ita" => "it",
        "por" | "pt" => "pt",
        "rus" | "ru" => "ru",
        "jpn" | "ja" => "ja",
        "chi" | "zho" | "zh" => "zh",
        "ara" | "ar" => "ar",
        "nld" | "dut" | "nl" => "nl",
        "pol" | "pl" => "pl",
        "tur" | "tr" => "tr",
        "kor" | "ko" => "ko",
        _ => return language_name(word),
    })
}

fn words(title: &str) -> Vec<String> {
    dock_core::discovery::fold(title)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}
fn language(parts: &[String]) -> Option<&'static str> {
    // "Sous-titres en français" contains "en" but describes French.
    parts
        .iter()
        .filter(|s| s.chars().count() > 2)
        .chain(parts)
        .find_map(|s| code(s))
}
fn flavour(parts: &[String]) -> BTreeSet<&str> {
    parts
        .iter()
        .map(String::as_str)
        .filter(|s| {
            code(s).is_none()
                && !s.bytes().all(|c| c.is_ascii_digit())
                && !matches!(
                    *s,
                    "track"
                        | "piste"
                        | "pista"
                        | "audio"
                        | "stereo"
                        | "sous"
                        | "titres"
                        | "subtitles"
                        | "subtitle"
                )
        })
        .map(|s| match s {
            "commentaire" | "commentary" | "commentaires" => "commentary",
            "malentendants" | "sdh" | "sme" => "sdh",
            "forced" | "forces" | "force" => "forced",
            "audiodescription" | "descriptive" | "description" => "ad",
            _ => s,
        })
        .collect()
}

fn best(list: &[Track], choice: &TrackChoice) -> Option<i32> {
    if choice.off {
        return list.iter().find(|t| t.0 < 0).map(|t| t.0);
    }
    let wanted = words(&choice.label);
    let lang = language(&wanted)
        .or_else(|| language(&words(&choice.language)))
        .unwrap_or(choice.language.as_str());
    let kinds = flavour(&wanted);
    let mut best = None;
    for (id, name, _) in list.iter().filter(|t| t.0 >= 0) {
        let other = words(name);
        // Swift first matches the complete token sequence, even an
        // unnamed track. An imported language without a title still has
        // to match the supplied language.
        if wanted == other && (!wanted.is_empty() || lang.is_empty()) {
            return Some(*id);
        }
        if lang.is_empty() || language(&other) != Some(lang) {
            continue;
        }
        let found = flavour(&other);
        let score = 2 * found.intersection(&kinds).count() as i32
            - found.symmetric_difference(&kinds).count() as i32;
        if best.is_none_or(|(s, _)| score > s) {
            best = Some((score, *id));
        }
    }
    best.map(|(_, id)| id)
}

fn series(id: &str) -> Option<&str> {
    id.split_once(":episode:")
        .map(|(key, _)| key)
        .filter(|s| !s.is_empty())
}
fn sound(name: &str) -> &'static str {
    language(&words(name)).unwrap_or("?")
}

#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Memory {
    audio: Option<TrackChoice>,
    series: Vec<(String, TrackChoice)>,
    subtitles: Option<TrackChoice>,
    by_audio: BTreeMap<String, TrackChoice>,
}
impl Memory {
    pub fn empty(&self) -> bool {
        self.audio.is_none()
            && self.subtitles.is_none()
            && self.series.is_empty()
            && self.by_audio.is_empty()
    }
    fn save(&mut self, item: &str, sub: bool, id: i32, name: &str, audio: &str) {
        let choice = TrackChoice {
            off: id < 0,
            language: language(&words(name)).unwrap_or_default().into(),
            label: name.chars().take(256).collect(),
        };
        if sub {
            self.by_audio.insert(sound(audio).into(), choice.clone());
            self.subtitles = Some(choice);
        } else {
            if let Some(key) = series(item) {
                self.series.retain(|(k, _)| k != key);
                self.series.push((key.into(), choice.clone()));
                self.series.drain(..self.series.len().saturating_sub(200));
            }
            self.audio = Some(choice);
        }
    }
    fn choice(&self, item: &str, sub: bool, audio: &str) -> Option<&TrackChoice> {
        if sub {
            let key = sound(audio);
            return self.by_audio.get(key).or_else(|| {
                if key == "?" {
                    self.subtitles.as_ref()
                } else {
                    None
                }
            });
        }
        series(item)
            .and_then(|key| {
                self.series
                    .iter()
                    .rev()
                    .find(|(k, _)| k == key)
                    .map(|(_, c)| c)
            })
            .or(self.audio.as_ref())
    }
}

pub(super) fn resolve(
    list: &[Track],
    person: &Person,
    item: &str,
    sub: bool,
    audio: &str,
    live: bool,
) -> Option<i32> {
    let ids = person.tracks.get(item).copied().unwrap_or_default();
    let (saved, default) = if sub {
        (ids.1, &person.sub)
    } else {
        (ids.0, &person.audio)
    };
    // Preserve old per-title IDs and explicit imported choices. New user
    // selections retire the corresponding ID, keeping the other track intact.
    if let Some(id) = saved.filter(|id| list.iter().any(|t| t.0 == *id)) {
        return Some(id);
    }
    let imported = |key: &str| person.imported_tracks.get(key)?[usize::from(sub)].as_ref();
    let choice = imported(item).or_else(|| series(item).and_then(imported));
    if let Some(id) = choice.and_then(|c| best(list, c)) {
        return Some(id);
    }
    if !live {
        if let Some(id) = person
            .track_memory
            .choice(item, sub, audio)
            .and_then(|c| best(list, c))
        {
            return Some(id);
        }
    }
    super::preferred_track(list, None, default)
}

#[derive(Default)]
pub(super) struct Restore {
    applied: [bool; 2],
    next: Option<Instant>,
    pending: Option<(i32, Instant)>,
}

impl Session {
    pub fn choose_track(
        &mut self,
        person: &mut Person,
        sub: bool,
        id: i32,
        name: &str,
        audio: &str,
    ) -> bool {
        if !self.player.select(sub, id) {
            return false;
        }
        self.track_restore.applied[usize::from(sub)] = true;
        let item = &self.item.id;
        if self.live() {
            let pair = person.tracks.entry(item.clone()).or_default();
            if sub {
                pair.1 = Some(id)
            } else {
                pair.0 = Some(id)
            }
            return true;
        }
        if let Some(pair) = person.tracks.get_mut(item) {
            if sub {
                pair.1 = None;
            } else {
                pair.0 = None;
            }
            if *pair == (None, None) {
                person.tracks.remove(item);
            }
        }
        for key in [Some(item.as_str()), series(item)].into_iter().flatten() {
            if let Some(pair) = person.imported_tracks.get_mut(key) {
                pair[usize::from(sub)] = None;
                if pair.iter().all(Option::is_none) {
                    person.imported_tracks.remove(key);
                }
            }
        }
        person.track_memory.save(item, sub, id, name, audio);
        if !sub {
            self.track_restore.pending = Some((id, Instant::now()));
            self.track_restore.applied[1] = false;
            self.track_restore.next = None;
        }
        true
    }

    pub fn restore_tracks(&mut self, person: &Person) {
        let now = Instant::now();
        let live = self.live();
        let state = &mut self.track_restore;
        if state.applied == [true, true] || state.next.is_some_and(|t| t > now) {
            return;
        }
        // VLC publishes audio and subtitles independently, sometimes seconds
        // after the first image. Never poll an absent track list on every frame.
        state.next = Some(
            now + if self.opened.elapsed() < Duration::from_secs(8) {
                Duration::from_millis(200)
            } else {
                Duration::from_secs(2)
            },
        );
        let audio = self.player.tracks(false);
        if !audio.iter().any(|t| t.0 >= 0) && self.opened.elapsed() < Duration::from_secs(4) {
            return;
        }
        let current = audio.iter().find(|t| t.0 >= 0 && t.2);
        if !state.applied[0] && audio.iter().any(|t| t.0 >= 0) {
            if let Some(id) = resolve(&audio, person, &self.item.id, false, "", live) {
                if current.is_none_or(|t| t.0 != id) {
                    if !self.player.select(false, id) {
                        return;
                    }
                    state.pending = Some((id, now));
                }
            }
            state.applied[0] = true;
        }
        if let Some((id, since)) = state.pending {
            if current.is_none_or(|t| t.0 != id) && since.elapsed() < Duration::from_secs(2) {
                return;
            }
            state.pending = None;
        }
        if state.applied[1] {
            return;
        }
        let subs = self.player.tracks(true);
        if !subs.iter().any(|t| t.0 >= 0) {
            return;
        }
        let name = current.map_or("", |t| t.1.as_str());
        if let Some(id) = resolve(&subs, person, &self.item.id, true, name, live) {
            if !subs.iter().any(|t| t.0 == id && t.2) && !self.player.select(true, id) {
                return;
            }
        }
        state.applied[1] = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tracks(names: &[&str]) -> Vec<Track> {
        names
            .iter()
            .enumerate()
            .map(|(i, name)| (i as i32 + 17, name.to_string(), false))
            .collect()
    }
    #[test]
    fn original_language_rules() {
        for (label, expected) in [
            ("Sous-titres en français", "fr"),
            ("Anglais (version originale)", "en"),
            ("AC3 5.1 FR", "fr"),
            ("Audio en español", "es"),
            ("Track 2 - [Spanish]", "es"),
            ("日本語", "ja"),
            ("한국어", "ko"),
            ("Piste 1", "?"),
            ("Making of it", "?"),
            ("Italiano", "it"),
            ("Português", "pt"),
            ("العربية", "ar"),
            // Diacritic folding changes й to и. The native spelling
            // identifies the same label, not a match for a different one.
            ("Русский", "?"),
            ("Русский [ru]", "ru"),
        ] {
            assert_eq!(sound(label), expected, "{label}");
        }
    }
    #[test]
    fn series_wins_over_the_last_film_and_follows_changed_track_numbers() {
        let mut p = Person::default();
        p.track_memory
            .save("anime:episode:3", false, 17, "日本語", "");
        p.track_memory.save("movie", false, 22, "Français", "");
        let json = serde_json::to_string(&p).unwrap();
        let p: Person = serde_json::from_str(&json).unwrap();
        let audio = tracks(&[
            "Français commentaire",
            "Piste 2 - [jpn]",
            "French",
            "Français (audiodescription)",
        ]);
        assert_eq!(
            resolve(&audio, &p, "anime:episode:4", false, "", false),
            Some(18)
        );
        assert_eq!(
            resolve(&audio, &p, "other:episode:1", false, "", false),
            Some(19)
        );
        assert_eq!(resolve(&audio, &p, "movie2", false, "", false), Some(19));
        assert_eq!(resolve(&audio, &p, "channel", false, "", true), None);
        assert_eq!(
            resolve(&tracks(&["English"]), &p, "movie2", false, "", false),
            None
        );
    }
    #[test]
    fn subtitles_follow_spoken_language_and_prefer_the_selected_kind() {
        let mut p = Person::default();
        p.track_memory.save("movie", true, -1, "Off", "Français");
        p.track_memory
            .save("movie", true, 4, "Français (malentendants)", "Anglais");
        let mut subs = tracks(&["French", "Piste 3 - French SDH", "Français forcés"]);
        subs.push((-1, "Off".into(), false));
        for (audio, id) in [
            ("English", Some(18)),
            ("Piste 2", Some(18)),
            ("VF", Some(-1)),
            ("Español", None),
        ] {
            assert_eq!(resolve(&subs, &p, "film", true, audio, false), id);
        }
        let french = p.track_memory.choice("film", true, "English").unwrap();
        assert_eq!(best(&tracks(&["Anglais", "Français"]), french), Some(18));
        assert_eq!(best(&[], french), None);
    }
    #[test]
    fn named_and_unnamed_tracks_remain_distinct() {
        let mut m = Memory::default();
        m.save("a", false, 1, "Piste 2", "");
        let choice = m.choice("b", false, "").unwrap();
        assert_eq!(best(&tracks(&["Piste 1", "Piste 2"]), choice), Some(18));
        assert_eq!(best(&tracks(&["Piste 1", "Piste 3"]), choice), None);
        m.save("a", false, 1, "Русский", "");
        assert_eq!(
            best(&tracks(&["ru", "русский"]), m.audio.as_ref().unwrap()),
            Some(18)
        );
        assert_eq!(
            best(&tracks(&["English", "ru"]), m.audio.as_ref().unwrap()),
            None
        );
        m.save("a", false, 1, "", "");
        assert_eq!(
            best(&tracks(&["French", ""]), m.audio.as_ref().unwrap()),
            Some(18)
        );
        let imported = TrackChoice {
            language: "en".into(),
            label: String::new(),
            off: false,
        };
        assert_eq!(best(&tracks(&["", "English"]), &imported), Some(18));
        m.save("a", false, 1, "Français commentaire", "");
        assert_eq!(
            best(
                &tracks(&["French", "French commentary"]),
                m.audio.as_ref().unwrap()
            ),
            Some(18)
        );
    }
    #[test]
    fn keep_the_last_two_hundred_collections_per_profile() {
        let mut m = Memory::default();
        for n in 0..200 {
            m.save(&format!("s{n}:episode:2"), false, 1, "English", "");
        }
        m.save("s0:episode:3", false, 2, "Italiano", "");
        m.save("s201:episode:1", false, 3, "Français", "");
        assert_eq!(m.series.len(), 200);
        assert_eq!(m.choice("s0:episode:5", false, "").unwrap().language, "it");
        assert_eq!(m.choice("s1:episode:2", false, "").unwrap().language, "fr");
        let old: Person = serde_json::from_str("{}").unwrap();
        assert!(old.track_memory.empty());
    }
}
