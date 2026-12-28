//! One set of choices per profile, opaque source alias and catalogue section.
//! The menu edits its own copy. Only confirmation changes the active grid.
use super::{Deck, Member, Rule, Selection};
use crate::locale::label;
use dock_core::Item;

pub const LANGUAGE: u8 = 1;
pub const COUNTRY: u8 = 2;

pub fn country(it: &Item) -> &'static str {
    match dock_core::country(it) {
        "" => "unclassified",
        code => code,
    }
}

pub fn name(k: u8, code: &str, language: u8) -> String {
    let english = crate::locale::english(language);
    match (k, code) {
        (COUNTRY, "") => label(language, "Tous les pays"),
        (_, "") => label(language, "Toutes les langues"),
        (COUNTRY, _) if english => dock_core::locale::country_name_en(code),
        (_, _) if english => dock_core::locale::language_name_en(code),
        (COUNTRY, _) => dock_core::country_name(code),
        _ => dock_core::language_name(code),
    }
    .into()
}

#[derive(Default)]
pub struct Draft(pub Vec<String>);
impl Draft {
    pub fn checkbox(&self, k: u8, code: &str, language: u8) -> String {
        let mark = if self.checked(code) { "☑" } else { "☐" };
        format!("{mark}  {}", name(k, code, language))
    }
    pub fn checked(&self, code: &str) -> bool {
        if code.is_empty() {
            self.0.is_empty()
        } else {
            self.0.iter().any(|c| c.eq_ignore_ascii_case(code))
        }
    }
    pub fn toggle(&mut self, code: String) {
        if code.is_empty() {
            self.0.clear();
        } else if self.checked(&code) {
            self.0.retain(|c| !c.eq_ignore_ascii_case(&code));
        } else {
            self.0.push(code);
        }
    }
}

impl Member {
    pub fn remember_region(&mut self, scope: &str, room: usize, k: u8, codes: &[String]) {
        if scope.is_empty() || !matches!(room, 1..=3) {
            return;
        }
        let key = format!("{scope}:{room}:{k}");
        if codes.is_empty() {
            self.regions.remove(&key);
        } else {
            self.regions.insert(key, codes.to_vec());
        }
    }
    pub fn clear_regions(&mut self, scope: &str, room: usize) {
        for k in [COUNTRY, LANGUAGE] {
            self.remember_region(scope, room, k, &[]);
        }
    }
}

impl Selection {
    pub fn for_room(member: &Member, scope: &str, room: usize, deck: Deck) -> Self {
        let codes = |k| {
            member
                .regions
                .get(&format!("{scope}:{room}:{k}"))
                .cloned()
                .unwrap_or_default()
        };
        let mut selection = Self {
            deck,
            ..Self::default()
        };
        if matches!(room, 1..=3) && deck == Deck::All {
            selection.languages = codes(LANGUAGE);
            selection.countries = codes(COUNTRY);
        }
        selection
    }
    pub fn from_rule(rule: Rule) -> Self {
        Self {
            languages: if rule.language.is_empty() {
                rule.languages
            } else {
                vec![rule.language]
            },
            countries: rule.countries,
            criteria: rule.criteria,
            watched: rule.watched,
            sort: rule.sort,
            ..Self::default()
        }
    }
    pub fn codes(&self, k: u8) -> &[String] {
        if k == COUNTRY {
            &self.countries
        } else {
            &self.languages
        }
    }
    pub fn summary(&self, k: u8, language: u8) -> String {
        match self.codes(k) {
            [] => name(k, "", language),
            [a] => name(k, a, language),
            [a, b] => format!("{} · {}", name(k, a, language), name(k, b, language)),
            [a, rest @ ..] => format!("{} +{}", name(k, a, language), rest.len()),
        }
    }
    pub(super) fn region_label(&self, room: usize, language: u8) -> String {
        let primary = if room == 1 { COUNTRY } else { LANGUAGE };
        let other = if primary == COUNTRY {
            LANGUAGE
        } else {
            COUNTRY
        };
        if self.codes(primary).is_empty() {
            if self.codes(other).is_empty() {
                String::new()
            } else {
                self.summary(other, language)
            }
        } else {
            self.summary(primary, language)
        }
    }
}
pub(super) fn matches(it: &Item, languages: &[String], countries: &[String]) -> bool {
    fn accepts(codes: &[String], code: &str) -> bool {
        codes.iter().any(|c| c.eq_ignore_ascii_case(code))
    }
    (countries.is_empty() || accepts(countries, country(it)))
        && (languages.is_empty() || accepts(languages, dock_core::language(it)))
}
