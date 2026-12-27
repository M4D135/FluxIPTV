//! Season rail, episode details and the in-player list share the same episode order.
use super::*;
pub fn new_episode_count(n: usize) -> String {
    format!(
        "{n} {}",
        tr(if n == 1 {
            "nouvel épisode"
        } else {
            "nouveaux épisodes"
        })
    )
}
fn season_label(group: &str) -> &str {
    match group.rsplit_once(" · ").map(|p| p.1) {
        Some("Saison 0") => "Spéciaux",
        Some(s) => s,
        None => "Épisodes",
    }
}
impl App {
    fn seasons(&self) -> Vec<(usize, usize)> {
        let mut groups = Vec::<(usize, usize)>::new();
        let mut indices = HashMap::new();
        for (i, e) in self.episodes.iter().enumerate() {
            let n = *indices.entry(&e.group).or_insert_with(|| {
                groups.push((i, 0));
                groups.len() - 1
            });
            groups[n].1 += 1
        }
        groups
    }
    pub fn episode_name(&self, n: usize) -> String {
        let e = &self.episodes[n];
        if self.me().preferences.hide_spoilers || self.demo() {
            let (_, num) = episode_numbers(e);
            format!("{} {}", tr("Épisode"), num.unwrap_or(n as u32 + 1))
        } else {
            e.title.clone()
        }
    }
    pub fn choose_season(&mut self, n: usize) {
        if let Some(e) = self.episodes.get(n) {
            self.season = e.group.clone();
            self.active_episode = n;
            self.draw_detail();
            let _ = element(&format!("episode-{n}")).focus();
        }
    }
    fn episode_row(&self, root: &Element, n: usize, playing: Option<usize>, panel: bool) {
        let item = &self.episodes[n];
        let key = reference(self.alias(), item);
        let title = self.episode_name(n);
        let history = self.me().entry(&key);
        let watched = history.is_some_and(|h| h.completed);
        let id = if panel {
            format!("pick-{n}")
        } else {
            format!("episode-{n}")
        };
        let b = button(root, &id, "");
        if Some(n) == playing {
            attr(&b, "aria-current", "true")
        }
        let label = styled(&b, "span", "episode-name", "");
        let (_, number) = episode_numbers(item);
        append(
            &label,
            "small",
            &format!("{} {}", tr("Épisode"), number.unwrap_or(n as u32 + 1)),
        );
        append(&label, "strong", &title);
        if !panel {
            if self.demo() {
                styled(&b, "small", "episode-duration", "42 min");
            } else if let Some(duration) = minutes(&item.description) {
                styled(&b, "small", "episode-duration", &format!("{duration} min"));
            }
        }
        let marker = styled(&b, "span", "watch-marker", "");
        marker.set_hidden(true);
        if let Some(r) = history {
            if watched || r.resume() > 0. {
                marker.set_text_content(Some(&if watched {
                    "✓".into()
                } else {
                    elapsed(r.seconds)
                }));
                marker.set_hidden(false)
            }
        }
        if panel {
            if let Some(h) = history.filter(|h| !h.completed && h.resume() > 0. && h.duration > 0.)
            {
                attr(
                    &append(&label, "progress", ""),
                    "value",
                    &(h.seconds / h.duration).to_string(),
                );
            }
            let mark = sign(
                root,
                &format!("seen-{n}"),
                "check",
                if watched {
                    "Retirer la marque Vu"
                } else {
                    "Marquer comme vu"
                },
            );
            mark.set_class_name("episode-panel-mark");
            toggle_class(&mark, "is-watched", watched)
        }
    }
    pub fn episode_detail(&self, i: usize, panel: &HtmlElement) {
        attr(panel, "data-layout", "episodes");
        let rail = styled(panel, "aside", "series-rail", "");
        sign(&rail, "dismiss", "back", "Retour");
        sign(&rail, "more-title", "ellipsis", "Options du titre");
        self.face(&rail, i, "series-cover", None);
        let seasons = styled(&rail, "div", "series-seasons", "");
        attr(&seasons, "aria-label", &tr("Saisons"));
        let mut total = 0;
        for (n, count) in self.seasons() {
            let group = &self.episodes[n].group;
            let b = button(
                &seasons,
                &format!("season-{n}"),
                &tr(season_label(group)).replace("Saison", &tr("Saison")),
            );
            let number = episode_numbers(&self.episodes[n]).0.unwrap_or_default();
            attr(&b, "data-season", &number.to_string());
            append(&b, "small", &count.to_string());
            pressed(&b.id(), group == &self.season);
            if group == &self.season {
                total = count
            }
        }
        let content = styled(panel, "section", "series-episodes", "");
        styled(&content, "span", "badge kind-series", &tr("Série"));
        append(&content, "h1", self.title(i));
        let trailers = styled(&content, "div", "film-action-slot series-trailer", "");
        self.clip_button(&trailers, i, true);
        let season = self.episodes.get(self.active_episode).and_then(|e| {
            self.extras
                .get(&i)?
                .seasons
                .get(&episode_numbers(e).0.unwrap_or(1))
        });
        let line = styled(&content, "div", "series-count", "");
        let mut label = tr(season_label(&self.season)).replace("Saison", &tr("Saison"));
        if let Some(s) = season {
            for tag in [&s.name, &s.released].into_iter().filter(|v| !v.is_empty()) {
                label.push_str(" · ");
                label.push_str(tag)
            }
        }
        append(&line, "strong", &label);
        append(
            &line,
            "span",
            &format!(
                "{total} {}",
                tr(if total == 1 { "épisode" } else { "épisodes" })
            ),
        );
        let fresh = self
            .me()
            .followed_series
            .iter()
            .find(|f| f.id == self.ids[i])
            .map_or(0, |f| f.new.len());
        styled(
            &content,
            "p",
            "series-season-note",
            &if fresh > 0 {
                new_episode_count(fresh)
            } else if let Some(s) = season.filter(|_| !self.me().preferences.hide_spoilers) {
                s.summary.clone()
            } else {
                String::new()
            },
        );
        let list = styled(&content, "div", "episode-list", "");
        for (n, item) in self.episodes.iter().enumerate() {
            if item.group == self.season {
                self.episode_row(&list, n, Some(self.active_episode), false)
            }
        }
        styled(panel, "aside", "series-preview", "").set_id("series-preview");
        self.preview_episode(self.active_episode);
    }
    pub fn preview_episode(&self, n: usize) {
        let (Some(item), Some(i), Some(aside)) = (
            self.episodes.get(n),
            self.selected,
            doc().get_element_by_id("series-preview"),
        ) else {
            return;
        };
        if let Some(previous) = doc()
            .query_selector(".episode-list [aria-current]")
            .ok()
            .flatten()
        {
            let _ = previous.remove_attribute("aria-current");
        }
        if let Some(current) = doc().get_element_by_id(&format!("episode-{n}")) {
            attr(&current, "aria-current", "true")
        }
        aside.set_text_content(None);
        let key = reference(self.alias(), item);
        let p = self.me();
        let (season, number) = episode_numbers(item);
        let code = format!(
            "S{} · E{}",
            season.unwrap_or(1),
            number.unwrap_or(n as u32 + 1)
        );
        let still = styled(&aside, "div", "series-still", "");
        let art = if provider::remote(&item.logo) {
            &item.logo
        } else if let Some(x) = self.extras.get(&i) {
            x.seasons
                .get(&season.unwrap_or(1))
                .map(|s| &s.image)
                .filter(|s| !s.is_empty())
                .unwrap_or(&x.backdrop)
        } else {
            &item.logo
        };
        if !p.preferences.hide_spoilers && self.pref().logos && provider::remote(art) {
            let img = append(&still, "img", "");
            attr(&img, "alt", "");
            attr(&img, "referrerpolicy", "no-referrer");
            attr(&img, "src", art);
        }
        styled(&still, "span", "badge", &code);
        append(&aside, "h2", &self.episode_name(n));
        let tags = styled(&aside, "div", "tags", "");
        if self.demo() {
            for tag in ["42 min", "2014", "Drame"] {
                styled(&tags, "span", "badge", &tr(tag));
            }
        }
        if p.resume(&key) > 0. {
            styled(
                &tags,
                "span",
                "badge",
                &format!("↺ {}", elapsed(p.resume(&key))),
            );
        }
        let line = styled(&aside, "div", "inline", "");
        let primary = styled(&line, "div", "detail-primary-actions", "");
        let keycap = styled(&primary, "span", "captioned-key", "");
        let b = sign(
            &keycap,
            &format!("view-episode-{n}"),
            "play",
            &format!("{} {code}", tr("Regarder")),
        );
        toggle_class(&b, "accent", true);
        styled(&keycap, "span", "key-caption", &code);
        let star = sign(&primary, "star", "star", "Favoris");
        toggle_class(&star, "favorite-control", true);
        pressed("star", p.fav(&self.ids[i]));
        let seen = p.entry(&key).is_some_and(|h| h.completed);
        let b = sign(
            &line,
            &format!("watched-{n}"),
            if seen { "checkedfull" } else { "checked" },
            if seen {
                "Retirer la marque Vu"
            } else {
                "Marquer comme vu"
            },
        );
        toggle_class(&b, "episode-watch-toggle", true);
        sign(&line, "show-episode", "list", "Description complète");
        if !p.preferences.hide_spoilers {
            append(&aside, "p", &item.description);
        }
    }
    fn episode_panel(&self, move_by: i32, marked: Option<usize>) {
        let Some(current) = self.playing_episode() else {
            return;
        };
        let seasons = self.seasons();
        if seasons.is_empty() {
            return;
        }
        let root = element("episode-panel");
        root.set_text_content(None);
        let base = if let Some(marked) = marked {
            marked
        } else if move_by == 0 {
            current
        } else {
            root.get_attribute("data-first")
                .and_then(|v| v.parse().ok())
                .unwrap_or(current)
        };
        let index = seasons
            .iter()
            .position(|&(i, _)| self.episodes[i].group == self.episodes[base].group)
            .unwrap_or_default();
        let chosen = (index as i32 + move_by).rem_euclid(seasons.len() as i32) as usize;
        let first = seasons[chosen].0;
        let group = &self.episodes[first].group;
        attr(&root, "data-first", &first.to_string());
        let head = styled(&root, "div", "episode-panel-head", "");
        let prev = sign(&head, "previous-season", "back", "Saison précédente");
        prev.set_hidden(seasons.len() == 1);
        prev.set_class_name("");
        append(
            &head,
            "strong",
            &tr(season_label(group)).replace("Saison", &tr("Saison")),
        );
        let next = sign(&head, "next-season", "next", "Saison suivante");
        next.set_hidden(seasons.len() == 1);
        next.set_class_name("");
        sign(
            &head,
            "hide-episodes",
            "close",
            "Fermer la liste des épisodes",
        );
        let list = styled(&root, "div", "episode-panel-list", "");
        for (n, item) in self.episodes.iter().enumerate() {
            if item.group == *group {
                let line = styled(&list, "div", "episode-panel-row", "");
                self.episode_row(&line, n, Some(current), true)
            }
        }
        show("episode-panel", true);
        let start = if self.episodes[current].group == *group {
            current
        } else {
            first
        };
        let focus = marked.map_or_else(|| format!("pick-{start}"), |n| format!("seen-{n}"));
        let _ = element(&focus).focus();
    }
    pub fn episode_click(&mut self, id: &str) -> bool {
        if id == "show-episode" {
            if let Some(e) = self.episodes.get(self.active_episode) {
                let root = dialog(&self.episode_name(self.active_episode));
                append(&root, "p", &e.description);
            }
            return true;
        }
        if id == "episode-menu" {
            if element("episode-panel").hidden() {
                self.episode_panel(0, None)
            } else {
                show("episode-panel", false)
            }
            return true;
        }
        if id == "hide-episodes" {
            show("episode-panel", false);
            let _ = element("episode-menu").focus();
            return true;
        }
        if id == "previous-season" || id == "next-season" {
            self.episode_panel(if id == "next-season" { 1 } else { -1 }, None);
            return true;
        }
        let Some((action, n)) = id.rsplit_once('-') else {
            return false;
        };
        let Ok(n) = n.parse::<usize>() else {
            return false;
        };
        if n >= self.episodes.len() {
            return false;
        }
        match action {
            "season" => self.choose_season(n),
            "view-episode" | "pick" => self.episode(n, false),
            "seen" => {
                let key = reference(self.alias(), &self.episodes[n]);
                self.family.me_mut().mark(&key, now());
                self.save();
                self.episode_panel(0, Some(n))
            }
            _ => return false,
        }
        true
    }
}
