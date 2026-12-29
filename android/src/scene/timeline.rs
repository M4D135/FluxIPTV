use super::*;
use crate::epg::grid::{cells, Focus, Grid};
impl UI<'_> {
    pub(super) fn timeline(&self, grid: &Grid, label: fn(i64) -> (String, String)) -> String {
        let Some((guide, now)) = self.guide else {
            return self.catalog();
        };
        // Preserve the actual live page beneath the guide. When launched
        // from a mixed list, only the visible page of eligible channels may
        // appear here. No alternate selection or second Browser is needed.
        let page = (self.browser.filter != 1).then_some(grid);
        let mut html = format!(
            "<div class='guide-underlay' aria-hidden='true'>{}</div>",
            self.catalog_page(page)
        );
        html.push_str(
            "<div class='guide-dimmer'></div><dialog open class='sheet desktop-guide' aria-label='",
        );
        let title = self.t("Guide TV");
        let _ = write!(html, "{title}'><header>");
        let focus = |v| if v == grid.focus { "tv-focus" } else { "" };
        for (n, (name, glyph)) in [
            ("Retour", "back"),
            ("Heure précédente", "back"),
            ("Maintenant", "clock"),
            ("Heure suivante", "next"),
        ]
        .into_iter()
        .enumerate()
        {
            let _ = write!(
                html,
                "<button class='sign-key {1}' data-sign='{glyph}' aria-label='{0}' title='{0}'{3}>{2}</button>",
                self.t(name),focus(Focus::Header(n)),icon(glyph),if grid.enabled(n){""}else{" disabled"}
            );
            if n == 0 {
                let _ = write!(html, "<h2>{title}</h2>");
            }
        }
        html.push_str("</header><div class='guide-days'>");
        for (i, &day) in grid.days.iter().take(7).enumerate() {
            let date = label(day).0;
            let name = match i {
                0 => self.t("Aujourd’hui"),
                1 => self.t("Demain"),
                _ => date.split_whitespace().next().unwrap_or(&date),
            };
            let _ = write!(
                html,
                "<button class='{}' aria-pressed='{}'>{}</button>",
                focus(Focus::Day(i)),
                i == grid.day(),
                escape(name)
            );
        }
        let _ = write!(
            html,
            "</div><div class='guide-hours'><strong>{}</strong>",
            self.t("Chaînes")
        );
        for step in 0..4 {
            let _ = write!(html, "<span>{}</span>", label(grid.start + step * 1800).1);
        }
        html.push_str("</div><div class='guide-rows'>");
        let mut short_caption = None;
        for slot in grid.first()..grid.last() {
            let Some(it) = grid.item(self.browser, slot) else {
                continue;
            };
            let row_focus = |i| {
                if slot == grid.slot {
                    focus(Focus::Row(i))
                } else {
                    ""
                }
            };
            let _=write!(html,"<div class='guide-row'><button class='{}' aria-current='{}'><span class='guide-logo'>{}",row_focus(0),grid.channels[slot]==self.browser.selected,slot+1);
            // The guide reuses the visible channel artwork from the catalogue.
            // No provider fetch, no playback request and no remote URL in HTML.
            if self.member.settings.visuals {
                if let Some(src) = self
                    .art
                    .get(&it.id)
                    .map(String::as_str)
                    .or_else(|| image(&it.logo))
                    .map(escape_url)
                    .filter(|s| !s.is_empty())
                {
                    let _ = write!(html, "<img src='{src}' alt=''>");
                }
            }
            let _ = write!(html, "</span><strong>{}</strong>", self.title(it));
            if self.member.library.favorites.contains(&it.id) {
                html.push_str("<span class='guide-star'>★</span>");
            }
            html.push_str("</button><div class='guide-track'>");
            let list = guide.rows(it, now, false);
            let mut shown = false;
            for (i, c) in cells(list.unwrap_or_default(), grid.start).enumerate() {
                shown = true;
                let time = label(c.row.start).1;
                let name = escape(&c.row.title);
                let detail = if c.row.description.trim().is_empty() {
                    String::new()
                } else {
                    format!("&#10;{}", escape(&c.row.description))
                };
                let live = if c.row.start <= now && now < c.row.end {
                    "on-air"
                } else {
                    ""
                };
                let focus = row_focus(i + 1);
                let compact = if c.width < 2.5 {
                    " short-programme tiny-programme"
                } else if c.width < 5. {
                    " short-programme"
                } else {
                    ""
                };
                if !focus.is_empty() && c.width < 12. {
                    short_caption = Some(format!(
                        "<span class='short-caption'>{time} – {} · {name}</span>",
                        label(c.row.end).1
                    ));
                }
                let _=write!(html,"<button class='{live} {focus}{compact}' style='left:{:.4}%;width:{:.4}%' title='{time} · {name}{detail}' aria-label='{time} · {name}'><small>{time}</small><span>{name}</span></button>",c.left,c.width);
            }
            if !shown {
                let msg = if list.is_none() && !grid.failed.contains(&slot) {
                    "Chargement…"
                } else {
                    "Programme non communiqué"
                };
                let _ = write!(html, "<span>{}</span>", self.t(msg));
            }
            html.push_str("</div></div>");
        }
        let short_caption = short_caption.unwrap_or_default();
        let _=write!(html,"</div><footer><button class='sign-key {0}' {1} data-sign='back' aria-label='{3}' title='{3}'>{2}</button>{short_caption}<span>{4} – {5} / {6}</span><button class='sign-key {7}' {8} data-sign='next' aria-label='{10}' title='{10}'>{9}</button></footer></dialog>",focus(Focus::Footer(false)),if grid.first()==0{"disabled"}else{""},icon("back"),self.t("Précédente"),grid.first()+1,grid.last(),grid.channels.len(),focus(Focus::Footer(true)),if grid.last()==grid.channels.len(){"disabled"}else{""},icon("next"),self.t("Suivante"));
        html
    }
}
