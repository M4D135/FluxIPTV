//! The Mac presents seasons above a horizontal strip of episode stills.
use super::*;
use crate::browse::{clock, season, visible_items};

impl UI<'_> {
    pub(super) fn episodes(&self, series: &Item) -> String {
        let b = self.browser;
        let Some(it) = b.current() else {
            return self.catalog();
        };
        let cursor = b.matches[b.selected];
        let mut seasons: Vec<(String, usize, usize)> = Vec::new();
        let mut current = 0;
        for (index, episode) in b.catalog.items.iter().enumerate() {
            let name = season(episode);
            if seasons.last().is_none_or(|(s, _, _)| *s != name) {
                seasons.push((name, index, 0));
            }
            seasons.last_mut().unwrap().2 += 1;
            if index == cursor {
                current = seasons.len() - 1;
            }
        }
        let hidden = |ep: &Item| self.member.settings.spoilers && !self.member.completed(&ep.id);
        let title = |label: &str| {
            if let Some(value) = label.strip_prefix("Saison ") {
                format!(
                    "{} {}",
                    self.t("Saison"),
                    value
                        .parse::<u32>()
                        .map_or_else(|_| escape(value), |v| v.to_string())
                )
            } else {
                escape(label)
            }
        };
        let (name, first, count) = &seasons[current];
        let number = cursor - first + 1;
        let at = self.member.resume(&it.id);
        let label = if at == 0 {
            self.t("Lire").to_owned()
        } else {
            format!(
                "{} {}",
                self.t("Reprendre à"),
                clock(at.min(i32::MAX as u64) as i32)
            )
        };
        let mut panel = String::from("<div id='details' data-layout='episodes'>");
        if !hidden(it) && self.member.settings.visuals {
            if let Some(url) = self
                .art
                .get(&it.id)
                .filter(|s| !s.is_empty())
                .map(String::as_str)
                .or_else(|| image(&it.logo))
            {
                let _ = write!(
                    panel,
                    "<img class='detail-bg' alt='' src='{}'>",
                    escape_url(url)
                );
            }
        }
        let _=write!(panel,"<div class='detail-top'><button class='sign-key' aria-label='{}'>{}</button><span class='show-label'>{} {}</span></div><aside class='detail-poster'><strong>{}</strong>{}</aside>",
        self.t("Retour"),icon("back"), icon("series"),self.t("Série"),self.title(series),self.cover(series,false,""));
        let _ = write!(
            panel,
            "<section class='episode-copy'><h1>{}</h1><div class='tags'>",
            self.title(series)
        );
        if let Some(book) = self
            .member
            .library
            .history
            .get(&it.id)
            .filter(|book| book.length > 0 && !self.member.settings.private)
        {
            let _ = write!(
                panel,
                "<span class='badge'>{} min</span>",
                book.length.div_ceil(60000)
            );
        }
        for value in crate::film::detail_tags(series, None)
            .split('·')
            .map(str::trim)
            .filter(|v| !v.is_empty())
        {
            let _ = write!(panel, "<span class='badge'>{}</span>", escape(value));
        }
        let _=write!(panel,"</div><div class='inline'><button class='sign-key accent'>{}</button><strong>OK　{label}</strong><button class='sign-key'>{}</button></div><h2>{} · {} {number}</h2><strong>{}</strong><p>{}</p><small>{}</small></section>",
        icon("play"),icon("ellipsis"),title(name),self.t("Épisode"),
        if hidden(it){String::new()}else{self.title(it)},
        if hidden(it){self.t("Synopsis masqué").to_owned()}else{escape(&it.description)},
        self.t("← → Épisodes · ↑ ↓ Saisons · OK maintenu pour les options"));
        panel.push_str("<div class='episode-tabs'>");
        for i in visible_items(current, seasons.len(), 10) {
            let (season_name, _, size) = &seasons[i];
            let total = if i == current {
                format!("{number}/{count}")
            } else {
                size.to_string()
            };
            let _ = write!(
                panel,
                "<button aria-pressed='{}'><strong>{}</strong><span>{total}</span></button>",
                i == current,
                title(season_name)
            );
        }
        panel.push_str("</div><div class='episode-shelf'>");
        for index in b.episode_range() {
            let ep = &b.catalog.items[index];
            let selected = index == cursor;
            let number = index - first + 1;
            let _ = write!(
                panel,
                "<button aria-current='{selected}' class='{}'>",
                if selected { "tv-focus" } else { "" }
            );
            if hidden(ep) {
                let _ = write!(
                    panel,
                    "<span class='sleeve covered'>{}</span>",
                    icon("lock")
                );
            } else {
                panel.push_str(&self.cover(ep, false, ""));
            }
            if let Some(book) = self
                .member
                .library
                .history
                .get(&ep.id)
                .filter(|b| b.length > 0 && !self.member.settings.private)
            {
                let _ = write!(
                    panel,
                    "<progress max='{}' value='{}'></progress>",
                    book.length, book.at
                );
            }
            let _ = write!(
                panel,
                "<strong>{} {number}</strong><small>{}</small></button>",
                self.t("Épisode"),
                if hidden(ep) {
                    String::new()
                } else {
                    self.title(ep)
                }
            );
        }
        panel.push_str("</div></div>");
        panel
    }
}
