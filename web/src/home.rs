//! Profile shelves. Curation excludes explicit categories, separators and hidden titles.
use super::*;
pub fn recommendable(group: &str, title: &str) -> bool {
    if !title.chars().any(char::is_alphanumeric) {
        return false;
    }
    let group = fold(group);
    !group.contains("18+")
        && !group.contains("+18")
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
fn plates(root: &Element, label: &str, items: Vec<(String, String, &str)>) {
    if items.is_empty() {
        return;
    }
    let group = styled(root, "section", "home-group plate", "");
    append(&group, "h2", &tr(label));
    let columns = styled(&group, "div", "home-columns", "");
    for entries in items.chunks(2) {
        let col = styled(&columns, "div", "home-column", "");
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
        let columns = styled(&group, "div", "home-columns", "");
        let screen = shape == "screen";
        let order = root.child_element_count();
        for chunk in items.chunks(if screen && double { 2 } else { 1 }) {
            let col = styled(&columns, "div", "home-column", "");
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
                    "Réglages",
                    vec![("home-page-9".into(), tr("Profils"), "folder")],
                );
                return;
            }
            plates(
                root,
                "Réglages",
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
        let live = room == "live";
        let shape = if live { "screen" } else { "cover" };
        let selected =
            |i: usize| self.visible(i) && recommendable(&self.list.items[i].group, self.title(i));
        let find = |id: &str| {
            self.ids
                .iter()
                .position(|v| v == id)
                .filter(|&i| selected(i) && render::test_mode(room, &self.list.items[i]))
        };
        let recent = |unfinished: bool, limit: usize| {
            let mut seen = HashSet::new();
            p.portable_state
                .history
                .iter()
                .rev()
                .take(128)
                .filter(|h| !unfinished || h.resume() > 0.)
                .filter_map(|h| find(h.series_id.as_deref().unwrap_or(&h.id)))
                .filter(|i| seen.insert(*i))
                .take(limit)
                .collect::<Vec<_>>()
        };
        let mut shown = false;
        for section in &p.preferences.home_sections {
            match section.as_str() {
                "continue" if !live => {
                    self.home_group(root, shape, "À reprendre", &recent(true, 5), double)
                }
                "recent" => self.home_group(root, shape, "Historique", &recent(false, 12), double),
                "favorites" => {
                    let favorites = rows
                        .iter()
                        .copied()
                        .filter(|&i| p.fav(&self.ids[i]) && selected(i))
                        .take(8)
                        .collect::<Vec<_>>();
                    self.home_group(root, shape, "Favoris", &favorites, double)
                }
                "followed" if !live => {
                    let followed = p
                        .followed_series
                        .iter()
                        .filter_map(|f| find(&f.id))
                        .take(12)
                        .collect::<Vec<_>>();
                    self.home_group(root, shape, "Séries suivies", &followed, double)
                }
                "live" if live => {
                    let mut picked = Vec::new();
                    let mut groups = BTreeMap::<_, Vec<_>>::new();
                    for &i in rows.iter().filter(|&&i| selected(i)) {
                        let group = groups.entry(&self.list.items[i].group).or_default();
                        if group.len() < 12 {
                            group.push(i)
                        }
                    }
                    for list in groups.values() {
                        if picked.len() >= 8 {
                            break;
                        }
                        picked.extend(list.iter().copied().take(12 - picked.len()))
                    }
                    if double {
                        let mut merged = Vec::with_capacity(picked.len());
                        let mid = picked.len().div_ceil(2);
                        for k in 0..mid {
                            merged.push(picked[k]);
                            if let Some(&v) = picked.get(k + mid) {
                                merged.push(v)
                            }
                        }
                        picked = merged;
                    }
                    self.home_group(root, "screen", "En direct", &picked, double);
                    shown = true
                }
                "collections" => {
                    let items = p
                        .collections
                        .iter()
                        .enumerate()
                        .take(8)
                        .map(|(i, l)| (format!("open-c-{i}"), l.name.clone(), "folder"))
                        .collect();
                    plates(root, "Collections", items);
                }
                "smart" => {
                    let items = p
                        .smart_shelves
                        .iter()
                        .enumerate()
                        .filter(|(_, r)| {
                            r.enabled != Some(false)
                                && r.source.as_deref().is_none_or(|v| v == self.alias())
                        })
                        .take(8)
                        .map(|(i, l)| (format!("open-s-{i}"), l.name.clone(), "search"))
                        .collect();
                    plates(root, "Dossiers automatiques", items)
                }
                _ => (),
            }
        }
        if !shown && !live && room != "stars" {
            let minutes = p.preferences.available_minutes;
            let mut picks = rows
                .iter()
                .copied()
                .filter(|&i| {
                    selected(i)
                        && (minutes == 0
                            || model::minutes(&self.terms[i]).is_none_or(|m| m <= minutes))
                })
                .take(16)
                .collect::<Vec<_>>();
            if !picks.is_empty() {
                let shift = (now() / 86400000) as usize % picks.len();
                picks.rotate_left(shift)
            }
            self.home_group(root, "cover", "Sélection du jour", &picks, false);
        }
    }
}
