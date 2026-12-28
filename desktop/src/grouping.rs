//! Sidebar groups are independent from title ordering, as in CatalogGrouping.swift.
use crate::personal::Home;
use chrono::{Datelike, NaiveDate};
use dock_core::{discovery::fold, Item};
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{borrow::Cow, collections::HashMap};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum By {
    #[default]
    Provider,
    Letter,
    Year,
    Genre,
    Rating,
    Added,
}
use By::*;

fn initial(it: &Item) -> &'static str {
    let (name, _) = crate::catalog_ui::printed_name(&it.title);
    let text = fold(name);
    let bare = text.trim_start_matches(|c: char| !c.is_alphanumeric());
    let skip = bare
        .strip_prefix("l’")
        .or_else(|| bare.strip_prefix("l'"))
        .or_else(|| {
            bare.split_once(' ').and_then(|(first, rest)| {
                matches!(
                    first,
                    "the" | "an" | "a" | "le" | "la" | "les" | "des" | "un" | "une"
                )
                .then_some(rest)
            })
        });
    let first = skip
        .and_then(|s| s.chars().find(|c| c.is_alphanumeric()))
        .or_else(|| bare.chars().next());
    match first {
        Some(c @ 'a'..='z') => {
            let i = (c as u8 - b'a') as usize;
            &"ABCDEFGHIJKLMNOPQRSTUVWXYZ"[i..i + 1]
        }
        Some('0'..='9') => "0–9",
        Some(_) => "#",
        None => "?",
    }
}
fn first_genre(it: &Item) -> Option<&str> {
    it.genre
        .as_deref()?
        .split([',', '/', '|', '·'])
        .map(str::trim)
        .find(|s| !s.is_empty() && !s.eq_ignore_ascii_case("null"))
}
impl By {
    pub fn for_space(self, space: usize) -> Self {
        if matches!(space, 2 | 3) {
            self
        } else {
            Provider
        }
    }
    pub fn heading(self) -> &'static str {
        match self {
            Provider => "Catégories",
            Letter => "De A à Z",
            Year => "Par année",
            Genre => "Par genre",
            Rating => "Par note",
            Added => "Par date d’ajout",
        }
    }
    fn key(self, it: &Item) -> Cow<'_, str> {
        let unknown = Cow::Borrowed("?");
        match self {
            Provider => Cow::Borrowed(&it.group),
            Letter => Cow::Borrowed(initial(it)),
            Year => crate::catalog_ui::release_year(it)
                .map(|v| Cow::Owned(v.to_string()))
                .unwrap_or(unknown),
            Genre => first_genre(it)
                .map(|s| Cow::Owned(fold(s)))
                .unwrap_or(unknown),
            Rating => Cow::Borrowed(match it.rating_milli {
                Some(x @ 1..=10000) => match (x + 50) / 100 {
                    90.. => "★ 9 – 10",
                    80.. => "★ 8 – 9",
                    70.. => "★ 7 – 8",
                    60.. => "★ 6 – 7",
                    50.. => "★ 5 – 6",
                    _ => "★ 0 – 5",
                },
                _ => "?",
            }),
            Added => it
                .added_on
                .map(|day| {
                    let date = NaiveDate::from_ymd_opt(2000, 1, 1).unwrap()
                        + chrono::Days::new(day as u64);
                    Cow::Owned(format!("{}-{:02}", date.year(), date.month()))
                })
                .unwrap_or(unknown),
        }
    }
    pub fn label(self, key: &str, en: bool) -> Cow<'_, str> {
        if self == Provider {
            return Cow::Borrowed(key);
        }
        if key == "?" {
            let pair = match self {
                Year => ("Année inconnue", "Unknown year"),
                Genre => ("Genre inconnu", "Unknown genre"),
                Rating => ("Sans note", "Unrated"),
                Added => ("Date inconnue", "Unknown date"),
                _ => ("Autres", "Others"),
            };
            return Cow::Borrowed(if en { pair.1 } else { pair.0 });
        }
        if self == Added {
            if let Some((year, m)) = key.split_once('-') {
                let months = if en {
                    [
                        "January",
                        "February",
                        "March",
                        "April",
                        "May",
                        "June",
                        "July",
                        "August",
                        "September",
                        "October",
                        "November",
                        "December",
                    ]
                } else {
                    [
                        "Janvier",
                        "Février",
                        "Mars",
                        "Avril",
                        "Mai",
                        "Juin",
                        "Juillet",
                        "Août",
                        "Septembre",
                        "Octobre",
                        "Novembre",
                        "Décembre",
                    ]
                };
                if let Ok(i @ 1..=12) = m.parse::<usize>() {
                    return Cow::Owned(format!("{} {year}", months[i - 1]));
                }
            }
        }
        Cow::Borrowed(key)
    }
}

#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub locales: std::collections::BTreeSet<String>,
    pins: std::collections::BTreeSet<String>,
    order: Vec<String>,
}

impl Preferences {
    pub fn empty(&self) -> bool {
        self.locales.is_empty() && !self.custom()
    }
    pub fn custom(&self) -> bool {
        !self.order.is_empty() || !self.pins.is_empty()
    }
    pub fn pinned(&self, key: &str) -> bool {
        self.pins.contains(key)
    }
    pub fn pin(&mut self, key: String) {
        if !self.pins.remove(&key) {
            self.pins.insert(key);
        }
    }
    pub fn reset_order(&mut self) {
        self.order.clear();
        self.pins.clear();
    }
    pub fn arrange(&self, rows: &mut [Row]) {
        if !self.custom() {
            return;
        }
        let ranks: HashMap<_, _> = self.order.iter().enumerate().map(|(i, k)| (k, i)).collect();
        // Keep the underlying order of all new categories.
        rows.sort_by_cached_key(|r| {
            (
                !self.pinned(&r.key),
                ranks.get(&r.key).copied().unwrap_or(usize::MAX),
            )
        });
    }
    pub fn swap(&mut self, visible: &[Row], a: usize, b: usize) {
        let (Some(a), Some(b)) = (visible.get(a), visible.get(b)) else {
            return;
        };
        if self.pinned(&a.key) != self.pinned(&b.key) || a.key == b.key {
            return;
        }
        // Keep the slots of hidden categories during searches and feed refreshes.
        let previous: std::collections::HashSet<_> = self.order.iter().collect();
        let new: Vec<_> = visible
            .iter()
            .filter(|r| !previous.contains(&r.key))
            .map(|r| r.key.clone())
            .collect();
        self.order.extend(new);
        if let (Some(i), Some(j)) = (
            self.order.iter().position(|k| k == &a.key),
            self.order.iter().position(|k| k == &b.key),
        ) {
            self.order.swap(i, j);
        }
    }
}

pub struct Row {
    pub key: String,
    pub count: usize,
    pub label: String,
}

impl Row {
    pub fn matches(&self, query: &str) -> bool {
        query.is_empty() || self.label.to_lowercase().contains(query)
    }
}

// One pass over eligible titles. Only distinct groups need owned labels.
#[derive(Default)]
pub struct Groups<'a>(HashMap<Cow<'a, str>, (usize, usize, &'a str)>);
impl<'a> Groups<'a> {
    pub fn include(&mut self, by: By, it: &'a Item, selected: &str) -> bool {
        let key = by.key(it);
        let include = selected.is_empty() || selected == key;
        if !key.is_empty() {
            let ordinal = self.0.len();
            let spelling = if by == Genre {
                first_genre(it).unwrap_or("")
            } else {
                ""
            };
            let row = self.0.entry(key).or_insert((0, ordinal, spelling));
            row.0 += 1;
            let rank = |s: &str| {
                (
                    s.chars().any(char::is_lowercase),
                    s.starts_with(char::is_uppercase),
                )
            };
            if by == Genre
                && (rank(spelling) > rank(row.2)
                    || rank(spelling) == rank(row.2) && spelling < row.2)
            {
                row.2 = spelling
            }
        }
        include
    }
    pub fn finish(self, by: By, source_order: bool, en: bool) -> Vec<Row> {
        let mut rows: Vec<_> = self.0.into_iter().collect();
        if by == Provider && source_order {
            rows.sort_by_key(|r| (r.1).1)
        } else if by == Provider || by == Genre {
            rows.sort_by_cached_key(|r| (by == Genre && r.0 == "?", fold(&r.0), r.0.to_string()))
        } else {
            rows.sort_by(|a, b| {
                let rank = |key: &str| match key {
                    "?" => 3,
                    "#" => 2,
                    "0–9" => 1,
                    _ => 0,
                };
                rank(&a.0).cmp(&rank(&b.0)).then_with(|| {
                    if by == Letter {
                        a.0.cmp(&b.0)
                    } else {
                        b.0.cmp(&a.0)
                    }
                })
            });
        }
        rows.into_iter()
            .map(|(key, (count, _, spelling))| {
                let label = if spelling.is_empty() {
                    by.label(&key, en).into_owned()
                } else {
                    spelling.to_owned()
                };
                Row {
                    key: key.into_owned(),
                    count,
                    label,
                }
            })
            .collect()
    }
}
pub fn choices(ui: &mut egui::Ui, h: &mut Home, gathers: bool, settings: bool) -> bool {
    let en = h.english;
    let mut change = false;
    if gathers {
        ui.label(if en { "Group by" } else { "Regroupement" });
        ui.horizontal_wrapped(|ui| {
            for (g, fr, eng) in [
                (Provider, "Catégories du fournisseur", "Provider categories"),
                (Letter, "Première lettre", "First letter"),
                (Year, "Année de sortie", "Release year"),
                (Genre, "Genre", "Genre"),
                (Rating, "Note", "Rating"),
                (Added, "Date d’ajout", "Date added"),
            ] {
                change |= ui
                    .selectable_value(&mut h.grouping, g, if en { eng } else { fr })
                    .changed();
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(if en { "Card size" } else { "Taille des cartes" });
            change |= ui
                .selectable_value(
                    &mut h.compact,
                    false,
                    if en { "Big screen" } else { "Grand écran" },
                )
                .changed();
            change |= ui
                .selectable_value(
                    &mut h.compact,
                    true,
                    if en { "Compact" } else { "Compacte" },
                )
                .changed();
        });
    }
    if !gathers || settings || h.grouping == Provider {
        ui.horizontal_wrapped(|ui| {
            ui.label(if en {
                "Category order"
            } else {
                "Ordre des catégories"
            });
            change |= ui
                .selectable_value(
                    &mut h.source_order,
                    false,
                    if en { "A to Z" } else { "A à Z" },
                )
                .changed();
            change |= ui
                .selectable_value(
                    &mut h.source_order,
                    true,
                    if en {
                        "List order"
                    } else {
                        "Ordre de la liste"
                    },
                )
                .changed();
        });
    }
    change
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Dock, Kind};
    fn film(name: &str, genre: &str) -> Item {
        Item {
            title: name.into(),
            kind: Kind::Movie,
            genre: (!genre.is_empty()).then(|| genre.into()),
            ..Default::default()
        }
    }
    #[test]
    fn article_prefix_non_latin_and_digits() {
        for (name, key) in [
            ("FR - L’Été (1996)", "E"),
            ("The Office", "O"),
            ("Une année", "A"),
            ("Le 5e élément", "0–9"),
            ("Les", "L"),
            ("Дом", "#"),
            ("…", "?"),
        ] {
            assert_eq!(Letter.key(&film(name, "")), key, "{name}");
        }
    }
    #[test]
    fn dated_shelves_use_the_provider_epoch_and_rounded_scores() {
        let mut f = film("Film (2001)", "");
        assert_eq!(Year.key(&f), "2001");
        f.year = Some(2018);
        assert_eq!(Year.key(&f), "2018");
        assert_eq!(Added.key(&f), "?");
        for (day, month) in [
            (0, "2000-01"),
            (59, "2000-02"),
            (60, "2000-03"),
            (366, "2001-01"),
        ] {
            f.added_on = Some(day);
            assert_eq!(Added.key(&f), month);
        }
        assert_eq!(Added.label("2026-12", false), "Décembre 2026");
        assert_eq!(Added.label("2026-12", true), "December 2026");
        for (milli, key) in [
            (0, "?"),
            (3999, "★ 0 – 5"),
            (7949, "★ 7 – 8"),
            (7950, "★ 8 – 9"),
            (10000, "★ 9 – 10"),
        ] {
            f.rating_milli = Some(milli);
            assert_eq!(Rating.key(&f), key);
        }
    }
    #[test]
    fn genre_sidebar_filters_but_keeps_title_order_and_all_counts() {
        let mut d = Dock::default();
        d.catalog.items = vec![
            film("Z", "ACTION, Comédie"),
            film("C", ""),
            film("A", "Action / Drame"),
            film("B", "romance"),
        ];
        d.desk.home.grouping = Genre;
        d.go(2);
        d.group = "action".into();
        d.filter();
        assert_eq!(d.results, [0, 2]);
        let rows = &d.desk.filtered_groups;
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].label, "Action");
        assert_eq!(rows[0].count, 2);
        assert_eq!(rows[2].label, "Genre inconnu");
        d.sort = true;
        d.filter();
        assert_eq!(d.results, [2, 0]);
        d.go(6);
        d.desk.home.grouping = Year;
        d.go(2);
        assert!(d.group.is_empty());
        assert_eq!(d.results.len(), 4);
    }
    #[test]
    fn category_order_does_not_change_live_grouping_or_old_settings() {
        let mut d = Dock::default();
        d.catalog.items = ["Z", "A", "Z"]
            .map(|group| Item {
                group: group.into(),
                ..Default::default()
            })
            .to_vec();
        d.desk.home.grouping = Year;
        d.go(1);
        assert_eq!(d.desk.filtered_groups[0].key, "A");
        d.desk.home.source_order = true;
        d.filter();
        assert_eq!(d.desk.filtered_groups[0].key, "Z");
        let old: Home = serde_json::from_str("{}").unwrap();
        assert_eq!(old.grouping, Provider);
        let saved: Home =
            serde_json::from_slice(&serde_json::to_vec(&d.desk.home).unwrap()).unwrap();
        assert_eq!(saved.grouping, Year);
        assert!(saved.source_order);
    }
}
