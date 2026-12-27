//! Per-profile track choice. Compare names and language, never decoder indices.
//! Keep fingerprints rather than copying arbitrary provider labels into backups.
use crate::{digest, track_language};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use unicode_normalization::UnicodeNormalization;

fn language_word(word: &str) -> Option<&'static str> {
    Some(match word {
        "francais" | "french" | "fre" | "fra" | "fr" | "vf" | "vff" | "vfq" | "truefrench" => "fr",
        "english" | "anglais" | "ingles" | "eng" | "en" => "en",
        "espanol" | "spanish" | "espagnol" | "castellano" | "spa" | "es" => "es",
        "deutsch" | "german" | "allemand" | "ger" | "deu" | "de" => "de",
        "italiano" | "italian" | "italien" | "ita" => "it",
        "portugues" | "portuguese" | "portugais" | "por" | "pt" => "pt",
        "russian" | "russe" | "rus" | "ru" | "русский" => "ru",
        "japanese" | "japonais" | "jpn" | "ja" | "日本語" => "ja",
        "chinese" | "chinois" | "chi" | "zho" | "zh" | "中文" => "zh",
        "arabic" | "arabe" | "ara" | "ar" | "العربية" => "ar",
        "dutch" | "nederlands" | "neerlandais" | "nld" | "dut" | "nl" => "nl",
        "polish" | "polski" | "polonais" | "pol" | "pl" => "pl",
        "turkish" | "turkce" | "turc" | "tur" | "tr" => "tr",
        "korean" | "coreen" | "kor" | "ko" | "한국어" => "ko",
        _ => return None,
    })
}

fn words(label: &str) -> impl Iterator<Item = &str> {
    label
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
}

fn language(label: &str, tag: &str) -> String {
    // In "Sous-titres en français", "en" is a preposition.
    let mut short = None;
    for word in words(label) {
        if let Some(code) = language_word(word) {
            if word.len() > 2 {
                return code.into();
            }
            short = short.or(Some(code));
        }
    }
    let code = tag.split(['-', '_']).next().unwrap_or("");
    short
        .or_else(|| language_word(code))
        .unwrap_or_else(|| track_language(tag))
        .into()
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Track {
    pub language: String,
    name: String,
    detail: BTreeSet<String>,
}

impl Track {
    pub fn from_label(label: &str, tag: &str) -> Self {
        // Folding strips diacritics after NFKD. Recompose Hangul syllables so
        // a native Korean track still matches both "한국어" and "ko".
        let label: String =
            dock_core::discovery::fold(&label.chars().take(256).collect::<String>())
                .nfc()
                .collect();
        let language = language(&label, &tag.to_lowercase());
        let detail = words(&label)
            .filter(|word| {
                language_word(word).is_none()
                    && !word.bytes().all(|b| b.is_ascii_digit())
                    && !matches!(
                        *word,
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
            .take(24)
            .map(digest)
            .collect();
        Self {
            language,
            name: digest(&words(&label).collect::<Vec<_>>().join(" ")),
            detail,
        }
    }

    pub fn best(&self, options: &[Track]) -> Option<usize> {
        if !self.name.is_empty() {
            if let Some(i) = options
                .iter()
                .position(|t| t.name == self.name && t.language == self.language)
            {
                return Some(i);
            }
        }
        if self.language.is_empty() {
            return None;
        }
        options
            .iter()
            .enumerate()
            .filter(|(_, t)| t.language == self.language)
            .max_by_key(|(i, t)| {
                let common = t.detail.intersection(&self.detail).count() as i32;
                (
                    4 * common - t.detail.len() as i32 - self.detail.len() as i32,
                    std::cmp::Reverse(*i),
                )
            })
            .map(|(i, _)| i)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Choice {
    Off,
    Track(Track),
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    audio: Option<Track>,
    collections: VecDeque<(String, Track)>,
    subtitles: Option<Choice>,
    by_audio: BTreeMap<String, Choice>,
}

impl Memory {
    pub fn keys(&self) -> impl Iterator<Item = &String> {
        self.collections.iter().map(|(k, _)| k)
    }
    pub fn migrate(&mut self, map: &HashMap<String, String>) {
        for (key, _) in &mut self.collections {
            if let Some(value) = map.get(key) {
                key.clone_from(value)
            }
        }
    }
    fn audio(&self, collection: Option<&str>) -> Option<&Track> {
        self.collections
            .iter()
            .rev()
            .find(|(k, _)| Some(k.as_str()) == collection)
            .map(|(_, track)| track)
            .or(self.audio.as_ref())
    }
    fn subtitles(&self, under: &str) -> Option<&Choice> {
        if under.is_empty() {
            self.subtitles.as_ref()
        } else {
            self.by_audio.get(under)
        }
    }
}

/// A snapshot for a single route. Only explicit picks are remembered.
#[derive(Clone, Default)]
pub struct Plan {
    memory: Memory,
    collection: Option<String>,
    preferred: [String; 2],
    legacy: [String; 2],
    dirty: bool,
}

impl Plan {
    pub fn new(
        preferred: [String; 2],
        collection: Option<String>,
        memory: Option<&Memory>,
        legacy: Option<&[String; 2]>,
    ) -> Self {
        Self {
            preferred,
            collection,
            memory: memory.cloned().unwrap_or_default(),
            legacy: legacy.cloned().unwrap_or_default(),
            dirty: false,
        }
    }
    pub fn changed(&mut self) -> Option<Memory> {
        std::mem::take(&mut self.dirty).then(|| self.memory.clone())
    }
    pub fn choose(&mut self, n: usize, choice: Choice, under: &str) {
        self.preferred[n].clear();
        if n == 0 {
            let Choice::Track(track) = choice else { return };
            if let Some(key) = &self.collection {
                self.memory.collections.retain(|(k, _)| k != key);
                self.memory
                    .collections
                    .push_back((key.clone(), track.clone()));
                if self.memory.collections.len() > 200 {
                    self.memory.collections.pop_front();
                }
            }
            self.memory.audio = Some(track);
        } else {
            if !under.is_empty() {
                self.memory.by_audio.insert(under.into(), choice.clone());
            }
            self.memory.subtitles = Some(choice);
        }
        self.dirty = true;
    }
    pub fn wanted(&self, n: usize, under: &str) -> Option<Choice> {
        let forced = &self.preferred[n];
        let saved = if n == 0 {
            self.memory
                .audio(self.collection.as_deref())
                .cloned()
                .map(Choice::Track)
        } else {
            self.memory.subtitles(under).cloned()
        };
        let code = if forced.is_empty() {
            if saved.is_some() || n == 1 && self.memory.subtitles.is_some() {
                return saved;
            }
            if n == 1 && !under.is_empty() && !self.legacy[0].is_empty() && self.legacy[0] != under
            {
                return None;
            }
            &self.legacy[n]
        } else {
            forced
        };
        match code.as_str() {
            "" => None,
            "off" if n == 1 => Some(Choice::Off),
            _ => Some(Choice::Track(Track {
                language: code.clone(),
                ..Track::default()
            })),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn track(label: &str) -> Track {
        Track::from_label(label, "")
    }
    fn pick(label: &str) -> Choice {
        Choice::Track(track(label))
    }
    #[test]
    fn spoken_names_take_precedence_over_prepositions() {
        for (s, code) in [
            ("Français", "fr"),
            ("Anglais (version originale)", "en"),
            ("Track 2 - [Spanish]", "es"),
            ("AC3 5.1 FR", "fr"),
            ("eng", "en"),
            ("日本語", "ja"),
            ("한국어", "ko"),
            ("Piste 1", ""),
            ("Making of it", ""),
            ("Italiano", "it"),
            ("Sous-titres en français", "fr"),
            ("Audio en español", "es"),
        ] {
            assert_eq!(track(s).language, code, "{s}");
        }
    }
    #[test]
    fn decoder_language_resolves_renumbered_tracks() {
        let choice = Track::from_label("Piste 2", "jpn");
        assert_eq!(
            choice.best(&[
                Track::from_label("Piste 1", "ja-JP"),
                Track::from_label("Piste 2", "eng")
            ]),
            Some(0)
        );
        assert_eq!(
            track("Piste 2").best(&[track("Piste 1"), track("Piste 2")]),
            Some(1)
        );
        assert_eq!(
            track("Piste 2").best(&[track("Piste 1"), track("Piste 3")]),
            None
        );
    }
    #[test]
    fn title_then_language_and_flavour() {
        let plain = track("Français");
        let sdh = track("Français (malentendants)");
        assert_eq!(
            plain.best(&[track("English"), track("French"), track("Spanish")]),
            Some(1)
        );
        assert_eq!(plain.best(&[track("eng"), track("fre")]), Some(1));
        assert_eq!(plain.best(&[track("English"), track("Deutsch")]), None);
        assert_eq!(plain.best(&[sdh.clone(), plain.clone()]), Some(1));
        assert_eq!(sdh.best(&[plain.clone(), sdh.clone()]), Some(1));
        assert_eq!(
            plain.best(&[track("French commentary"), track("FR piste 2")]),
            Some(1)
        );
        assert_eq!(sdh.best(&[track("English"), plain]), Some(1));
        assert_eq!(sdh.best(&[]), None);
    }
    #[test]
    fn series_sound_wins_over_the_last_film() {
        let mut p = Plan::default();
        p.choose(0, pick("Français"), "");
        p.collection = Some("series".into());
        p.choose(0, pick("Japonais"), "");
        p.collection = None;
        assert_eq!(p.wanted(0, ""), Some(pick("Japonais")));
        p.choose(0, pick("Français"), "");
        assert_eq!(p.wanted(0, ""), Some(pick("Français")));
        p.collection = Some("series".into());
        assert_eq!(p.wanted(0, ""), Some(pick("Japonais")));
    }
    #[test]
    fn off_is_per_language_and_unknown_uses_last() {
        let mut p = Plan::default();
        p.choose(1, pick("Français"), "ja");
        p.choose(1, Choice::Off, "fr");
        assert_eq!(p.wanted(1, "ja"), Some(pick("Français")));
        assert_eq!(p.wanted(1, "fr"), Some(Choice::Off));
        assert_eq!(p.wanted(1, "en"), None);
        assert_eq!(p.wanted(1, ""), Some(Choice::Off));
    }
    #[test]
    fn bounded_store_migrates_without_provider_text() {
        let mut p = Plan::default();
        for n in 0..230 {
            p.collection = Some(n.to_string());
            p.choose(0, pick("Français commentaire"), "");
        }
        p.choose(1, pick("English SDH"), "fr");
        let json = serde_json::to_string(&p.changed().unwrap()).unwrap();
        assert!(!json.contains("commentaire") && !json.contains("SDH"));
        assert!(p.changed().is_none());
        let mut m: Memory = serde_json::from_str(&json).unwrap();
        assert_eq!(m.collections.len(), 200);
        assert_eq!(m.collections.front().unwrap().0, "30");
        m.migrate(&HashMap::from([("229".into(), "new".into())]));
        assert!(m.keys().any(|k| k == "new"));
        assert_eq!(m.subtitles("fr"), Some(&pick("English SDH")));
    }
    #[test]
    fn automatic_migrates_legacy_and_manual_settings_win() {
        let legacy = ["ja".into(), "fr".into()];
        let p = Plan::new(Default::default(), None, None, Some(&legacy));
        assert!(matches!(p.wanted(0,""),Some(Choice::Track(t)) if t.language=="ja"));
        assert!(matches!(p.wanted(1,"ja"),Some(Choice::Track(t)) if t.language=="fr"));
        assert!(p.wanted(1, "de").is_none());
        let p = Plan::new(["en".into(), "off".into()], None, None, Some(&legacy));
        assert!(matches!(p.wanted(0,""),Some(Choice::Track(t)) if t.language=="en"));
        assert_eq!(p.wanted(1, "ja"), Some(Choice::Off));
    }
}
