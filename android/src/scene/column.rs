use super::*;

impl UI<'_> {
    pub(super) fn sidebar(&self, idx: usize, side: &str, matches: usize, live: bool) -> String {
        let b = self.browser;
        let p = self.member;
        let side = if idx == 0 { "Télévision" } else { side };
        let side = self.t(side);
        let guide = if idx == 0 { "guide-column" } else { "" };
        let mut out=format!("<section class='workbench catalog'><aside class='sidebar glass {guide}'><div class='side-title'><div class='screen-navigation'><button class='sign-key'>{}</button><button class='sign-key'>{}</button></div><h2 class='eyebrow'>{side}</h2><button class='sign-key'>{}</button></div>",icon("back"),icon("home"),icon("layout"));
        if idx == 0 {
            let _ = write!(
                out,
                "<button class='open-guide'>{}Guide TV</button><div class='guide-scopes'>",
                icon("guide")
            );
        } else {
            out.push_str("<div>");
        }
        out.push_str("<input type='search' placeholder='Filtrer les catégories'>");
        if crate::locale::english(p.settings.language) {
            out = crate::locale::static_labels(&out);
        }
        let key = (
            self.scope.to_owned(),
            p.name.clone(),
            self.group.to_owned(),
            self.folder,
            idx,
            if live { 1 } else { b.filter },
            matches,
            p.child,
        );
        let mut slot = b.sidebar.borrow_mut();
        if let Some(side) = slot.as_ref().filter(|v| v.key == key) {
            out.push_str(&side.html);
        } else {
            let cache_start = out.len();
            let all = match if live { 1 } else { b.filter } {
                1 => "Toutes les chaînes",
                2 => "Tous les films",
                3 => "Toutes les séries",
                _ => "Tout",
            };
            let room = if live { 1 } else { b.filter };
            let crate::house::sidebar::Groups { rows, total, stars } =
                b.sidebar_groups(p, self.scope, room, self.folder.is_some() && !live);
            let order = p.category_order(self.scope, room);
            let all = if b.episodes {
                "Tous les épisodes"
            } else {
                all
            };
            let region = if !b.region_label.is_empty() && (!live || b.filter == 1) {
                escape(&b.region_label)
            } else if idx == 0 {
                "Tous les pays".into()
            } else {
                "Toutes les langues".into()
            };
            let _=write!(out,"<button class='region'>{}{region}</button><button class='side-row {} function'>{}{all}<small>{total}</small>{}</button><button class='side-row function starred'>{}Favoris<small>{stars}</small></button>",icon("globe"),if self.group.is_empty(){"selected"}else{""},icon("grid"),icon("check"),icon("star"));
            if matches!(idx, 1 | 2) {
                let _ = write!(
                    out,
                    "<button class='side-row function'>{}À reprendre</button>",
                    icon("clock")
                );
            }
            if matches!(room, 2 | 3) && !b.episodes {
                out.push_str("<div class='dp-groups'><h3 class='eyebrow'>Classement</h3>");
                for (glyph, label) in [
                    ("grid", "Genres"),
                    ("stack", "Collections"),
                    ("clock", "Années"),
                    ("globe", "Langues"),
                ] {
                    let _ = write!(
                        out,
                        "<button class='side-row'>{}<span>{}</span>{}</button>",
                        icon(glyph),
                        escape(self.t(label)),
                        icon("next")
                    );
                }
                out.push_str("<h3 class='eyebrow'>Emplacements</h3>");
                for root in p
                    .locations
                    .iter()
                    .filter(|root| {
                        !p.child
                            && matches!(
                                (room, root.class),
                                (2, crate::storage::Class::Movies)
                                    | (3, crate::storage::Class::Series)
                            )
                    })
                    .take(2)
                {
                    let _ = write!(
                        out,
                        "<button class='side-row'>{}<span>{}</span></button>",
                        icon("folder"),
                        escape(&root.title)
                    );
                }
                let _ = write!(
                    out,
                    "<button class='side-row'>{}{}</button></div>",
                    icon("folder"),
                    self.t("Dossiers")
                );
            }
            let lists = (room == 4 || self.folder.is_some() && !live)
                .then(|| p.lists())
                .unwrap_or_default();
            if !lists.is_empty() {
                out.push_str("<h3 class='eyebrow'>Mes listes</h3>");
            }
            if crate::locale::english(p.settings.language) {
                let t = crate::locale::static_labels(&out[cache_start..]);
                out.truncate(cache_start);
                out.push_str(&t);
            }
            let at = lists
                .iter()
                .position(|(id, _)| Some(*id) == self.folder)
                .unwrap_or_default();
            for (id, f) in lists.into_iter().skip(at.saturating_sub(2)).take(8) {
                let active = if self.folder == Some(id) {
                    "selected"
                } else {
                    ""
                };
                let pin = if p.dock.has_folder(id, f.section) {
                    "★"
                } else {
                    ""
                };
                let _ = write!(out, "<button class='side-row tv-list {active}'>{}<span>{}</span><small>{pin} •••</small></button>", icon("folder"),escape(&f.name));
            }
            let organize = if matches!(room, 1..=3)
                && !self.scope.is_empty()
                && (!rows.is_empty() || order.is_some())
            {
                format!("<span>{}</span>", self.t("Organiser"))
            } else {
                String::new()
            };
            let _ = write!(
                out,
                "<div class='tv-heading'><h3 class='eyebrow'>{}</h3>{organize}</div><div>",
                self.t("Catégories")
            );
            let at = rows
                .iter()
                .position(|(g, _)| *g == self.group)
                .unwrap_or_default();
            for (g, count) in rows.into_iter().skip(at.saturating_sub(2)).take(15) {
                let active = if g == self.group { "selected" } else { "" };
                let pinned = order.is_some_and(|o| o.pinned(g));
                let symbol = if pinned {
                    "<span class='tv-star'>★</span>".into()
                } else {
                    icon("folder")
                };
                let _=write!(out, "<button class='side-row tv-list {active}'>{symbol}<span>{}</span><small>{count}</small></button>", escape(g));
            }
            *slot = Some(Sidebar {
                key,
                html: out[cache_start..].to_string(),
            });
        }
        drop(slot);
        out.push_str("</div></div>");
        out
    }
}

/// The D-pad and native fallback share these labels. Render only the current
/// window and keep the Done command in the header when scrolling.
pub struct Column<'a> {
    pub title: &'a str,
    pub rows: &'a [&'a str],
    pub selected: usize,
    pub hint: &'a str,
    pub editing: bool,
}
impl Column<'_> {
    pub(super) fn render(&self) -> String {
        let mut out = format!("<section class='workbench catalog tv-column'><aside class='sidebar glass'><div class='side-title'>{}<h2>{}</h2>", icon("back"), escape(self.title));
        let focus = |i| if i == self.selected { "tv-focus" } else { "" };
        let first = if let Some(done) = self.rows.first().filter(|_| self.editing) {
            let _ = write!(
                out,
                "<button class='tv-done {}'>{}</button>",
                focus(0),
                escape(done)
            );
            1
        } else {
            let _ = write!(
                out,
                "<small>{} / {}</small>",
                self.selected + 1,
                self.rows.len()
            );
            0
        };
        out.push_str("</div>");
        let start = self
            .selected
            .saturating_sub(4)
            .min(self.rows.len().saturating_sub(9))
            .max(first);
        let star = |row: &str| {
            if row.starts_with("★  ") {
                Some("★")
            } else if row.starts_with("☆  ") {
                Some("☆")
            } else {
                None
            }
        };
        for (i, &row) in self.rows.iter().enumerate().skip(start).take(9) {
            let focus = focus(i);
            let check = row
                .strip_prefix("☑  ")
                .map(|s| (s, true))
                .or_else(|| row.strip_prefix("☐  ").map(|s| (s, false)));
            if let Some((label, checked)) = check {
                let mark = if checked { "✓" } else { "" };
                let _ = write!(out,"<button class='side-row tv-list {focus}' role='checkbox' aria-checked='{checked}'><i>{mark}</i><span>{}</span></button>",escape(label));
                continue;
            }
            let action = if self.editing && star(row).is_none() {
                "tv-reset"
            } else {
                ""
            };
            let _ = write!(out, "<button class='side-row tv-list {focus} {action}'>");
            if let Some(symbol) = star(row) {
                let _ = write!(
                    out,
                    "<span class='tv-star'>{symbol}</span><span>{}</span>",
                    escape(&row[symbol.len() + 2..])
                );
                if self.editing {
                    for (step, glyph) in [(-1, "↑"), (1, "↓")] {
                        let enabled = i
                            .checked_add_signed(step)
                            .and_then(|n| self.rows.get(n))
                            .is_some_and(|row| star(row) == Some(symbol));
                        let _ = write!(out, "<b aria-disabled='{}'>{glyph}</b>", !enabled);
                    }
                }
            } else {
                let _ = write!(out, "<span>{}</span>", escape(row));
            }
            out.push_str("</button>");
        }
        let hint = escape(self.hint);
        if self.editing {
            let _ = write!(
                out,
                "<p>{}</p>",
                hint.replacen("    ", "<br>", 1).replace("    ", "　")
            );
        } else {
            let _ = write!(out, "<p>{hint}</p>");
        }
        out
    }
}
