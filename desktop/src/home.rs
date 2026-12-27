//! HomePicks uses a daily stride across the whole catalogue. The catalogue
//! itself keeps provider order. Remote and pointer navigate the same rows.
use super::*;
use dock_core::discovery::{comparable, title};
use std::collections::HashSet;
pub const SECTIONS: [(&str, &str, &str); 7] = [
    ("continue", "À reprendre", "Continue watching"),
    ("followed", "Séries suivies", "Followed series"),
    ("favorites", "Favoris", "Favorites"),
    ("recent", "À découvrir", "Discover"),
    ("live", "En direct", "Live TV"),
    ("collections", "Collections", "Collections"),
    ("smart", "Listes intelligentes", "Smart lists"),
];
pub fn defaults() -> Vec<String> {
    SECTIONS.iter().map(|(key, _, _)| (*key).into()).collect()
}
fn adult(category: &str) -> bool {
    let key = category.to_lowercase();
    ["18+", "+18", "+ 18", "x-rated"]
        .iter()
        .any(|m| key.contains(m))
        || comparable(&key).split_whitespace().any(|word| {
            matches!(
                word,
                "xxx"
                    | "adult"
                    | "adults"
                    | "adulte"
                    | "adultes"
                    | "adulto"
                    | "adultos"
                    | "adulti"
                    | "porn"
                    | "porno"
                    | "hentai"
                    | "erotic"
                    | "erotica"
                    | "erotico"
                    | "erotik"
                    | "erotique"
                    | "erotiques"
                    | "onlyfans"
                    | "18plus"
                    | "xrated"
            )
        })
}
fn separator(name: &str) -> bool {
    let mut chars = name.trim().chars();
    chars
        .next()
        .is_some_and(|c| !c.is_alphanumeric() && chars.next() == Some(c))
}
fn daily(c: &Catalog, indices: &[usize], day: u64) -> Vec<usize> {
    const LIMIT: usize = 16;
    let n = indices.len();
    if n == 0 {
        return vec![];
    }
    let offset = (day as usize % n) * 7 % n;
    let step = (n / (LIMIT * 6)).max(1);
    let mut best = vec![];
    for pictures in [true, false] {
        let mut seen = HashSet::new();
        let mut row = vec![];
        for j in 0..n.min(LIMIT * 6) {
            let i = indices[(offset + j * step) % n];
            let item = &c.items[i];
            if (pictures && item.logo.is_empty()) || adult(&item.group) {
                continue;
            }
            let name = title(&item.title)
                .map_or_else(|| comparable(&item.title), |(text, _)| comparable(&text));
            if seen.insert(if name.is_empty() {
                item.id.clone()
            } else {
                name
            }) {
                row.push(i);
                if row.len() == LIMIT {
                    break;
                }
            }
        }
        if row.len() > best.len() {
            best = row
        }
        if best.len() >= 6 {
            break;
        }
    }
    best
}
pub fn duration(item: &Item, l: &Library) -> Option<u64> {
    if let Some(b) = l.history.get(&item.id).filter(|b| b.length > 0) {
        return Some(b.length);
    }
    if item.id.starts_with("demo-movie-") {
        return Some(108 * 60000);
    }
    None
}
impl desk::Desk {
    pub fn home_index(&mut self, c: &Catalog) {
        self.counts = [0; 4];
        self.home_rows = Default::default();
        for (i, item) in c.items.iter().enumerate() {
            if !self.person.permits(item) {
                continue;
            }
            let n = match item.kind {
                Kind::Live => 1,
                Kind::Movie => 2,
                _ => 3,
            };
            self.counts[n] += 1;
            if n != 1 || !separator(&item.title) {
                self.home_rows[n].push(i)
            }
        }
        self.home_rows[1].sort_by_key(|&i| &c.items[i].group);
    }
}
impl Dock {
    pub(crate) fn home_selections(&mut self) {
        let d = &mut self.desk;
        let p = &d.person;
        let c = &self.catalog;
        let day = d
            .preview_path
            .as_ref()
            .and_then(|_| std::env::var("DOCK_PREVIEW_DAY").ok()?.parse().ok())
            .unwrap_or_else(|| now() / 86400);
        let mut rows: [Vec<usize>; 6] = Default::default();
        let mut headings = [""; 6];
        let history = history::History::from(&self.lib);
        let fits = |i: usize| {
            let it = &c.items[i];
            if it.kind == Kind::Live || p.available_minutes == 0 {
                return true;
            }
            let max = u64::from(p.available_minutes) * 60000;
            if let Some(key) = history.progress(&it.id) {
                let b = &self.lib.history[key];
                b.length.saturating_sub(b.at) <= max
            } else {
                duration(it, &self.lib).is_some_and(|v| v <= max)
            }
        };

        for (dest, all) in d.home_rows.iter().enumerate().skip(1) {
            let mut append = |i: usize, key: &str| {
                if rows[dest].len() >= 24 || rows[dest].contains(&i) {
                    return;
                }
                let item = &c.items[i];
                let kind = match item.kind {
                    Kind::Live => 1,
                    Kind::Movie => 2,
                    _ => 3,
                };
                if dest != kind || !p.permits(item) || !fits(i) || adult(&item.group) {
                    return;
                }
                if rows[dest].is_empty() {
                    headings[dest] = SECTIONS.iter().find(|r| r.0 == key).map_or("", |r| {
                        if d.home.english {
                            r.2
                        } else {
                            r.1
                        }
                    });
                }
                rows[dest].push(i);
            };
            for key in p.sections() {
                match key.as_str() {
                    "continue" => {
                        for &i in &d.recent {
                            if history.progress(&c.items[i].id).is_some() || dest == 1 {
                                append(i, if dest == 1 { "live" } else { key })
                            }
                        }
                    }
                    "followed" if dest == 3 => {
                        for id in p.followed.keys() {
                            if let Some(&i) = d.by_id.get(id) {
                                append(i, key)
                            }
                        }
                    }
                    "favorites" => {
                        for id in &self.lib.favorites {
                            if let Some(&i) = d.by_id.get(id) {
                                append(i, key)
                            }
                        }
                    }
                    "recent" if dest != 1 => {
                        let available;
                        let candidates = if p.available_minutes > 0 {
                            available =
                                all.iter().copied().filter(|&i| fits(i)).collect::<Vec<_>>();
                            &available
                        } else {
                            all
                        };
                        for i in daily(c, candidates, day) {
                            append(i, key)
                        }
                    }
                    "live" if dest == 1 => {
                        for &i in all.iter().take(240) {
                            append(i, key)
                        }
                    }
                    "collections" | "smart" => {
                        for s in p
                            .shelves
                            .iter()
                            .filter(|s| {
                                s.available(&p.active_source) && s.smart() == (key == "smart")
                            })
                            .take(8)
                        {
                            if s.smart() {
                                for &i in all
                                    .iter()
                                    .filter(|&&i| {
                                        s.language(d.codes.get(i).copied())
                                            && s.accepts(&c.items[i], &self.lib)
                                    })
                                    .take(8)
                                {
                                    append(i, key)
                                }
                            } else {
                                for id in &s.items {
                                    if let Some(&i) = d.by_id.get(id) {
                                        append(i, key)
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        for (dest, ids) in [
            (4, d.recent.clone()),
            (
                5,
                self.lib
                    .favorites
                    .iter()
                    .filter_map(|id| d.by_id.get(id).copied())
                    .collect(),
            ),
        ] {
            rows[dest] = ids
                .into_iter()
                .filter(|&i| p.permits(&c.items[i]) && fits(i))
                .take(90)
                .collect();
        }
        headings[4] = "Historique";
        headings[5] = "Favoris";
        d.featured = rows;
        d.featured_labels = headings;
    }
}
impl personal::Person {
    pub fn sections(&self) -> &[String] {
        static DEFAULT: std::sync::LazyLock<Vec<String>> = std::sync::LazyLock::new(defaults);
        self.home_sections.as_deref().unwrap_or(&DEFAULT)
    }
    pub fn edit_home(&mut self, ui: &mut Ui, en: bool) -> bool {
        let mut changed = false;
        ui.collapsing(
            if en {
                "Home screen"
            } else {
                "Écran d’accueil"
            },
            |ui| {
                changed |= ui
                    .add(
                        egui::Slider::new(&mut self.available_minutes, 0..=1440).text(if en {
                            "Minutes available · 0 for all"
                        } else {
                            "Minutes disponibles · 0 pour tout afficher"
                        }),
                    )
                    .changed();
                ui.label(if en {
                    "A time limit requires a known duration."
                } else {
                    "La limite de temps s’applique aux durées connues et au temps restant."
                });
                let mut order = self.sections().to_vec();
                for key in order
                    .clone()
                    .iter()
                    .chain(defaults().iter().filter(|s| !self.sections().contains(s)))
                {
                    let Some(&(_, fr, english)) = SECTIONS.iter().find(|r| r.0 == key) else {
                        continue;
                    };
                    ui.push_id(key, |ui| {
                        ui.horizontal(|ui| {
                            let index = order.iter().position(|k| k == key);
                            let mut visible = index.is_some();
                            if ui
                                .checkbox(&mut visible, if en { english } else { fr })
                                .changed()
                            {
                                if visible {
                                    order.push(key.clone())
                                } else {
                                    order.retain(|v| v != key)
                                }
                            } else if let Some(i) = index {
                                if i > 0 && ui.button("↑").clicked() {
                                    order.swap(i - 1, i)
                                }
                                if i + 1 < order.len() && ui.button("↓").clicked() {
                                    order.swap(i, i + 1)
                                }
                            }
                        })
                    });
                }
                if ui
                    .button(if en {
                        "Restore defaults"
                    } else {
                        "Rétablir l’ordre d’origine"
                    })
                    .clicked()
                {
                    order = defaults()
                }
                if order != self.sections() {
                    self.home_sections = Some(order);
                    changed = true
                }
            },
        );
        changed
    }
}
#[cfg(test)]
#[path = "../tests/unit/home.rs"]
mod tests;
