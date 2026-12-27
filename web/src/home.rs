//! Profile shelves. Curation excludes explicit categories, separators and hidden titles.
use super::*;
pub fn recommendable(group: &str, title: &str) -> bool {
    let mut chars = title.trim_start().chars();
    let separator = chars
        .next()
        .is_some_and(|c| !c.is_alphanumeric() && chars.next() == Some(c));
    if separator || !title.chars().any(char::is_alphanumeric) {
        return false;
    }
    let group = fold(group);
    !group.contains("18+")
        && !group.contains("+18")
        && !group.contains("+ 18")
        && !group.contains("x-rated")
        && !group.split(|c: char| !c.is_alphanumeric()).any(|s| {
            matches!(
                s,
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
// Fill the top line from left to right, then the lower line, as on the original shelf.
fn columns<T>(items: &[T], double: bool) -> impl Iterator<Item = impl Iterator<Item = &T>> {
    let width = items.len().div_ceil(if double { 2 } else { 1 });
    (0..width).map(move |x| items[x..].iter().step_by(width))
}

fn daily_indices(count: usize, day: usize) -> impl Iterator<Item = usize> {
    let stride = (count / 96).max(1);
    let offset = day % count.max(1) * 7;
    (0..count.min(96)).map(move |turn| (offset + turn * stride) % count)
}

/// Keep the newest 96 candidates before deduplicating the 16 titles. Equal
/// dates retain provider order, and a missing date never counts as "new".
fn newest(media: &[usize], items: &[Item], accepts: impl Fn(usize) -> bool) -> Vec<usize> {
    let mut latest = Vec::<usize>::new();
    for &i in media {
        let Some(day) = items[i].added_on else {
            continue;
        };
        if latest.len() == 96 && items[latest[95]].added_on >= Some(day) || !accepts(i) {
            continue;
        }
        let at = latest.partition_point(|&row| items[row].added_on >= Some(day));
        latest.insert(at, i);
        latest.truncate(96);
    }
    latest
}

pub fn by_date(indices: &mut [usize], items: &[Item]) {
    indices.sort_by_key(|&i| std::cmp::Reverse(items[i].added_on));
}

fn plates(root: &Element, label: &str, items: Vec<(String, String, &str)>) {
    if items.is_empty() {
        return;
    }
    let group = styled(root, "section", "home-group plate", "");
    append(&group, "h2", &tr(label));
    let grid = styled(&group, "div", "home-columns", "");
    for entries in columns(&items, true) {
        let col = styled(&grid, "div", "home-column", "");
        for (id, title, art) in entries {
            let b = button(&col, id, "");
            b.set_class_name("home-tile plate");
            icon(&b, art);
            append(&b, "strong", title);
            attr(&b, "aria-label", title);
        }
    }
}
impl App {
    pub fn episode_badge(&self, i: usize) {
        let Some(badge) = doc().get_element_by_id(&format!("episodes-new-{i}")) else {
            return;
        };
        let count = self
            .me()
            .followed_series
            .iter()
            .find(|f| f.id == self.ids[i])
            .map_or(0, |f| f.new.len());
        let _ = badge.toggle_attribute_with_force("hidden", count == 0);
        badge.set_text_content(
            (count > 0)
                .then(|| episodes::new_episode_count(count))
                .as_deref(),
        );
    }
    pub fn home_group(
        &self,
        root: &Element,
        shape: &str,
        name: &str,
        items: &[usize],
        double: bool,
    ) {
        if items.is_empty() {
            return;
        }
        let group = styled(root, "section", &format!("home-group {shape}"), "");
        append(&group, "h2", &tr(name));
        let grid = styled(&group, "div", "home-columns", "");
        let screen = shape == "screen";
        let order = root.child_element_count();
        for chunk in columns(items, screen && double) {
            let col = styled(&grid, "div", "home-column", "");
            for &i in chunk {
                let b = button(&col, &format!("tile-{order}-{i}"), "");
                b.set_class_name(&format!("home-tile {shape}"));
                attr(&b, "data-tile", &self.list.items[i].id);
                attr(&b, "aria-label", self.title(i));
                self.face(
                    &b,
                    i,
                    if screen { "screen-face" } else { "cover-face" },
                    None,
                );
                if name == "Séries suivies" {
                    if let Some(cover) = b.first_element_child() {
                        with_id(&cover, "span", &format!("episodes-new-{i}"), "")
                            .set_class_name("episode-count");
                        self.episode_badge(i);
                    }
                }
                if screen {
                    append(&b, "strong", self.title(i));
                    append(&b, "small", &self.group_label(&self.list.items[i].group));
                }
            }
        }
    }
    pub fn home_groups(&self, root: &Element, room: &str, rows: &[usize], double: bool) {
        if room == "settings" {
            if self.me().is_child {
                plates(
                    root,
                    "Toutes les pages",
                    vec![("home-page-9".into(), tr("Profils"), "folder")],
                );
                return;
            }
            plates(
                root,
                "Toutes les pages",
                [
                    ("Sources", "server"),
                    ("Apparence", "eye"),
                    ("Graphismes", "grid"),
                    ("Dock", "layout"),
                    ("Télécommande", "keyboard"),
                    ("Vidéo", "movie"),
                    ("Réseau", "globe"),
                    ("Audio et sous-titres", "audio"),
                    ("Bibliothèque", "folder"),
                    ("Profils", "folder"),
                    ("Diagnostic", "list"),
                ]
                .into_iter()
                .enumerate()
                .map(|(n, (title, icon))| (format!("home-page-{n}"), tr(title), icon))
                .collect(),
            );
            return;
        }
        let p = self.me();
        let enabled = |section: &str| p.preferences.home_sections.iter().any(|s| s == section);
        let selected = |i: usize| recommendable(&self.list.items[i].group, self.title(i));
        let by_name =
            |indices: &mut Vec<usize>| indices.sort_by_cached_key(|&i| natural_key(self.title(i)));
        let allowed = |room: &str| {
            let key = format!("{}:{room}:{room}", self.alias());
            self.family
                .options
                .get(&p.id)
                .and_then(|o| o.regions.get(&key))
                .map(|s| {
                    s.split(',')
                        .filter(|s| !s.is_empty())
                        .collect::<HashSet<_>>()
                })
                .unwrap_or_default()
        };
        let discover = |kind, room: &str| {
            let regions = allowed(room);
            let media: Vec<_> = rows
                .iter()
                .copied()
                .filter(|&i| self.list.items[i].kind == kind)
                .collect();
            let mut best = (Vec::new(), false);
            for narrow in [true, false] {
                if narrow && regions.is_empty() {
                    continue;
                }
                for pictures in [true, false] {
                    let accepts = |i: usize| {
                        (!pictures || !self.list.items[i].logo.is_empty())
                            && (!narrow || regions.contains(self.locales[i]))
                            && selected(i)
                    };
                    for dated in [true, false] {
                        let candidates = if dated {
                            newest(&media, &self.list.items, accepts)
                        } else {
                            daily_indices(media.len(), (now() / 86_400_000) as usize)
                                .map(|index| media[index])
                                .filter(|&i| accepts(i))
                                .collect()
                        };
                        let mut seen = HashSet::new();
                        let picks = candidates
                            .into_iter()
                            .filter(|&i| seen.insert(fold(self.title(i))))
                            .take(16)
                            .collect::<Vec<_>>();
                        if picks.len() >= 6 {
                            return (picks, dated);
                        }
                        if picks.len() > best.0.len() {
                            best = (picks, dated);
                        }
                    }
                }
            }
            best
        };
        if room == "all" {
            plates(
                root,
                "Recherches récentes",
                self.pref()
                    .searches
                    .into_iter()
                    .take(6)
                    .enumerate()
                    .map(|(i, term)| (format!("search-again-{i}"), term, "search"))
                    .collect(),
            );
            let mut picks = discover(Kind::Movie, "films").0;
            if picks.is_empty() {
                picks = discover(Kind::Series, "series").0;
            }
            self.home_group(root, "cover", "À découvrir", &picks, false);
            return;
        }
        let indexed = std::cell::OnceCell::new();
        let lookup = |id: &str| {
            let map = indexed.get_or_init(|| {
                rows.iter()
                    .map(|&i| (self.ids[i].as_str(), i))
                    .collect::<HashMap<_, _>>()
            });
            map.get(id).copied().filter(|&i| selected(i))
        };
        let mut shown = HashSet::new();
        let mut display = |name: &str, live: bool, mut items: Vec<usize>| {
            items.retain(|i| shown.insert(*i));
            self.home_group(
                root,
                if live { "screen" } else { "cover" },
                name,
                &items,
                double,
            )
        };
        if room == "stars" {
            if !enabled("favorites") {
                return;
            }
            let mut groups = 0;
            for list in &p.portable_state.favorite_lists {
                for (category, label) in [
                    ("live", "Chaînes"),
                    ("films", "Films"),
                    ("series", "Séries"),
                ] {
                    let mut indices: Vec<_> = list
                        .ids
                        .iter()
                        .filter_map(|id| lookup(id))
                        .filter(|&i| render::test_mode(category, &self.list.items[i]))
                        .collect();
                    if indices.is_empty() {
                        continue;
                    }
                    by_name(&mut indices);
                    indices.truncate(8);
                    let name = if list.is_default == Some(true) {
                        tr(label)
                    } else {
                        format!("{} · {}", list.name, tr(label))
                    };
                    display(&name, category == "live", indices);
                    groups += 1;
                    if groups == 8 {
                        return;
                    }
                }
            }
            return;
        }

        let minutes = p.preferences.available_minutes;
        let fits =
            |i: usize| minutes == 0 || model::minutes(&self.terms[i]).is_none_or(|m| m <= minutes);
        let recent = |unfinished: bool, limit: usize| {
            let mut seen = HashSet::new();
            p.portable_state
                .history
                .iter()
                .rev()
                .take(128)
                .filter(|h| !unfinished || h.resume() > 0.)
                .filter_map(|h| lookup(h.series_id.as_deref().unwrap_or(&h.id)))
                .filter(|&i| (!unfinished || fits(i)) && seen.insert(i))
                .take(limit)
                .collect::<Vec<_>>()
        };
        if room == "live" {
            let history = if enabled("live") {
                recent(false, 12)
            } else {
                Vec::new()
            };
            let mut favorites = Vec::new();
            if enabled("favorites") {
                favorites.extend(
                    rows.iter()
                        .copied()
                        .filter(|&i| p.fav(&self.ids[i]) && selected(i)),
                );
                by_name(&mut favorites);
            }
            let known = !history.is_empty() || !favorites.is_empty();
            let mut grouped = BTreeMap::<_, Vec<_>>::new();
            if enabled("live") {
                for &i in rows.iter().filter(|&&i| selected(i)) {
                    let group = grouped.entry(&self.list.items[i].group).or_default();
                    if group.len() < 12 {
                        group.push(i);
                    }
                }
            }
            let regions = allowed("live");
            let mut picked = Vec::new();
            let mut name = None;
            for (group, channels) in grouped.into_iter().take(200) {
                if picked.len() >= 8 {
                    break;
                }
                if !regions.is_empty() && !regions.contains(self.locales[channels[0]]) {
                    continue;
                }
                name = if picked.is_empty() { Some(group) } else { None };
                picked.extend(channels.into_iter().take(12 - picked.len()))
            }
            let mut distinct = HashSet::new();
            let mut rows = history
                .iter()
                .take(6)
                .chain(&favorites)
                .chain(&history)
                .chain(&picked)
                .copied()
                .filter(|&i| distinct.insert(i))
                .take(12)
                .collect::<Vec<_>>();
            if rows.len() > 1 && rows.len() % 2 == 1 {
                rows.pop();
            }
            let title = if known {
                tr("Vos chaînes")
            } else {
                name.filter(|s| !s.is_empty())
                    .map_or_else(|| tr("En direct"), |s| self.group_label(s))
            };
            display(&title, true, rows);
            return;
        }

        for section in &p.preferences.home_sections {
            match section.as_str() {
                "continue" => display("À reprendre", false, recent(true, 5)),
                "recent" => {
                    let media = if room == "films" {
                        Kind::Movie
                    } else {
                        Kind::Series
                    };
                    let (mut picks, dated) = discover(media, room);
                    picks.retain(|&i| fits(i));
                    display(
                        if dated {
                            "Derniers ajouts"
                        } else {
                            "À découvrir"
                        },
                        false,
                        picks,
                    );
                }
                "followed" if room == "series" => display(
                    "Séries suivies",
                    false,
                    p.followed_series
                        .iter()
                        .filter_map(|f| lookup(&f.id))
                        .filter(|&i| fits(i))
                        .take(16)
                        .collect(),
                ),
                "collections" => {
                    for list in &p.collections {
                        let items = list
                            .ids
                            .iter()
                            .filter_map(|id| lookup(id))
                            .filter(|&i| fits(i))
                            .take(16)
                            .collect();
                        display(&list.name, false, items);
                    }
                }
                "smart" if !p.smart_shelves.is_empty() => {
                    let mut history = HashMap::new();
                    for entry in &p.portable_state.history {
                        history.insert(&entry.id, entry);
                        if let Some(id) = &entry.series_id {
                            history.insert(id, entry);
                        }
                    }
                    for shelf in p.smart_shelves.iter().filter(|s| {
                        s.enabled != Some(false)
                            && s.source.as_deref().is_none_or(|v| v == self.alias())
                    }) {
                        let query = shelf.query.clone().normalized();
                        let mut items: Vec<_> = rows
                            .iter()
                            .copied()
                            .filter(|&i| {
                                kind(self.list.items[i].kind) == shelf.kind
                                    && shelf.language_codes.as_ref().is_none_or(|v| {
                                        v.is_empty() || v.iter().any(|c| c == self.locales[i])
                                    })
                                    && selected(i)
                                    && fits(i)
                                    && query
                                        .accepts(&self.terms[i], history.get(&self.ids[i]).copied())
                            })
                            .collect();
                        if shelf.order == "name" {
                            by_name(&mut items);
                        } else if shelf.order == "recent" {
                            by_date(&mut items, &self.list.items);
                        }
                        items.truncate(16);
                        display(&shelf.name, false, items);
                    }
                }
                _ => (),
            }
        }
    }
}

#[test]
fn shelf_order_and_daily_sampling_match_the_original() {
    let positions = |n: usize, double| {
        columns(&(0..n).collect::<Vec<_>>(), double)
            .flatten()
            .copied()
            .collect::<Vec<_>>()
    };
    assert_eq!(positions(5, true), [0, 3, 1, 4, 2]);
    assert_eq!(positions(4, true), [0, 2, 1, 3]);
    assert_eq!(positions(4, false), [0, 1, 2, 3]);
    assert_eq!(daily_indices(0, 20).count(), 0);
    assert_eq!(daily_indices(5, 2).collect::<Vec<_>>(), [4, 0, 1, 2, 3]);
    assert_eq!(daily_indices(10_000, 1).count(), 96);
    for (group, title) in [
        ("Sports", "##### Sport #####"),
        ("X-rated", "ABC"),
        ("+ 18", "ABC"),
    ] {
        assert!(!recommendable(group, title))
    }
}

#[test]
fn latest_prefers_dates_then_provider_order_without_inventing_missing_dates() {
    let items = [None, Some(4), Some(4), Some(12), None, Some(6)].map(|added_on| Item {
        added_on,
        ..Default::default()
    });
    let mut ids = [0, 1, 2, 3, 4, 5];
    assert_eq!(newest(&ids, &items, |i| i != 3), [5, 1, 2]);
    assert!(newest(&[0, 4], &items, |_| true).is_empty());
    by_date(&mut ids, &items);
    assert_eq!(ids, [3, 5, 1, 2, 0, 4]);

    let items = vec![
        Item {
            added_on: Some(5),
            ..Default::default()
        };
        105
    ];
    let ids = (0..105).collect::<Vec<_>>();
    assert_eq!(newest(&ids, &items, |_| true), ids[..96]);
}
