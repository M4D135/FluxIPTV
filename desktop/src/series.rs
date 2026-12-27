//! Navigation by episode identity, including specials and provider renumbering.
use super::*;
use egui::{pos2, vec2, Align2, FontId, Rect, Sense, Stroke, StrokeKind};
use std::ops::Range;

#[derive(Default)]
pub(super) struct Browser {
    pub target: Option<(String, bool)>,
    groups: Vec<Range<usize>>,
    current: usize,
    season: usize,
    row: bool,
    search: Option<String>,
    options: bool,
    synopsis: bool,
}
fn finished_episode(l: &Library, id: &str) -> bool {
    l.history
        .get(id)
        .is_some_and(|b| b.length > 0 && b.at >= b.length - b.length / 50)
}
impl Browser {
    fn build(&mut self, episodes: &[Item], last: Option<&String>, lib: &Library) {
        let mut start = 0;
        for i in 1..=episodes.len() {
            if i == episodes.len() || episodes[i].group != episodes[start].group {
                self.groups.push(start..i);
                start = i;
            }
        }
        let remembered = last.and_then(|id| episodes.iter().position(|e| &e.id == id));
        let recent = episodes
            .iter()
            .enumerate()
            .filter_map(|(i, e)| lib.history.get(&e.id).map(|p| (i, p.seen)))
            .max_by_key(|(_, t)| *t)
            .map(|(i, _)| i);
        if let Some(i) = remembered.or(recent) {
            self.set(
                if finished_episode(lib, &episodes[i].id)
                    && i + 1 < episodes.len()
                    && !lib.history.contains_key(&episodes[i + 1].id)
                {
                    i + 1
                } else {
                    i
                },
            )
        }
    }
    fn set(&mut self, index: usize) {
        if let Some(n) = self.groups.iter().position(|g| g.contains(&index)) {
            self.current = index;
            self.season = n;
        }
    }
    fn step(&mut self, d: isize) {
        if self.row {
            let range = &self.groups[self.season];
            self.current = self
                .current
                .saturating_add_signed(d)
                .clamp(range.start, range.end - 1);
        } else {
            let n = self
                .season
                .saturating_add_signed(d)
                .min(self.groups.len() - 1);
            if n != self.season {
                self.set(self.groups[n].start);
            }
        }
    }
}
const LILAC: Color = Color::from_rgb(196, 172, 255);
fn season_name(e: &Item) -> &str {
    e.group.rsplit(" · ").next().unwrap_or(&e.group)
}
fn episode_name(e: &Item, number: usize, hide: bool) -> String {
    if hide || e.title.is_empty() {
        format!("Épisode {number}")
    } else {
        e.title.clone()
    }
}
fn toggle_watched(l: &mut Library, id: &str) {
    if finished_episode(l, id) {
        l.history.remove(id);
    } else {
        let len = l.history.get(id).map_or(2_520_000, |b| b.length.max(2000));
        l.record(id, len, len, now());
    }
}
fn progress(p: &egui::Painter, r: Rect, t: f32, color: Color) {
    p.rect_filled(r, 5., Color::from_white_alpha(3));
    if t > 0. {
        p.rect_filled(
            Rect::from_min_size(r.min, vec2(r.width() * t.min(1.), r.height())),
            5.,
            color,
        );
    }
}
impl Dock {
    pub(super) fn episode(&mut self, ctx: &Context, n: usize) {
        let Some(i) = self.selected else { return };
        if !self.desk.person.permits(&self.catalog.items[i]) {
            return;
        }
        let Some(ep) = self.episodes.get(n) else {
            return;
        };
        self.series.set(n);
        if let Some(range) = self.series.groups.get(self.series.season) {
            let label = season_name(ep).strip_prefix("Saison ").unwrap_or("0");
            self.desk
                .person
                .episode_labels
                .entry(ep.id.clone())
                .or_insert_with(|| format!("S{label}·E{}", n - range.start + 1));
        }
        self.desk
            .person
            .last_episode
            .insert(self.catalog.items[i].id.clone(), ep.id.clone());
        self.desk.changed = true;
        self.playing_episode = Some(n);
        self.play(ctx, ep.clone());
    }
    pub(super) fn series_page(&mut self, ui: &mut Ui, i: usize) {
        let ctx = ui.ctx().clone();
        let screen = ctx.screen_rect();
        let (w, h) = (screen.width(), screen.height());
        let k = (w / 1440.).min(h / 900.);
        let at = |x: f32, y: f32| pos2(x * k, y * k);
        let rect =
            |x: f32, y: f32, b: f32, a: f32| Rect::from_min_size(at(x, y), vec2(b * k, a * k));
        let p = ctx.layer_painter(egui::LayerId::background());
        let text = |x, y, s: &str, size, c| {
            p.text(at(x, y), Align2::LEFT_CENTER, s, chrome::bold(size * k), c);
        };
        let item = &self.catalog.items[i];
        let demo = item.id == "demo-series";
        let caption = self.desk.person.caption(item).to_owned();
        let title = caption.as_str();
        let hide = self.desk.person.spoiler;
        let browser = &mut self.series;
        if browser.groups.is_empty() {
            browser.build(
                &self.episodes,
                self.desk.person.last_episode.get(&item.id),
                &self.lib,
            )
        }
        if let Some((id, resume)) = browser.target.take() {
            if let Some(n) = self.episodes.iter().position(|e| e.id == id) {
                browser.set(n);
                browser.row = true;
                if resume && self.lib.resume(&id) > 0 {
                    self.playing_episode = Some(n);
                    self.watch(&ctx, self.episodes[n].clone(), self.lib.resume(&id));
                    return;
                }
            } else {
                self.notice = "Cet épisode n’est plus disponible.".into();
            }
        }
        let initial = browser.current;
        let available = self.desk.manage.is_none()
            && self.resume.is_none()
            && !browser.options
            && browser.search.is_none()
            && !browser.synopsis;
        let key =
            |key| available && !ctx.wants_keyboard_input() && ctx.input(|s| s.key_pressed(key));
        let mut leave = key(Key::Escape);
        let mut play = key(Key::Space) || key(Key::Enter);
        let mut mark = key(Key::V);
        let mut favorite = key(Key::F);
        if key(Key::Slash) || key(Key::S) {
            browser.search = Some(String::new())
        }
        if key(Key::ArrowUp) {
            browser.row = false;
        }
        if key(Key::ArrowDown) {
            browser.row = true;
        }
        if key(Key::ArrowRight) {
            browser.step(1);
        }
        if key(Key::ArrowLeft) {
            browser.step(-1);
        }
        if key(Key::Home) {
            browser.step(isize::MIN);
        }
        if key(Key::End) {
            browser.step(isize::MAX);
        }
        if available {
            let (pointer, delta) = ctx.input(|s| (s.pointer.hover_pos(), s.raw_scroll_delta));
            if let Some(pos) = pointer.filter(|pos| pos.y >= h - 291. * k) {
                let amount = if delta.x.abs() > delta.y.abs() {
                    delta.x
                } else {
                    delta.y
                };
                if amount.abs() > 2. {
                    browser.row = pos.y > h - 236. * k;
                    browser.step(if amount < 0. { 1 } else { -1 });
                }
            }
        }
        chrome::shade(&p, screen, false, &[(0., 213), (0.082, 176), (0.141, 0)]);
        chrome::shade(
            &p,
            screen,
            true,
            &[(0., 250), (0.38, 204), (0.72, 59), (1., 8)],
        );
        chrome::shade(&p, screen, false, &[(0.4, 0), (0.72, 227), (1., 255)]);
        let body = Rect::from_min_size(pos2(w * 0.741 - 202. * k, 34. * k), vec2(404., 565.) * k);
        if available {
            self.desk
                .sleeve
                .interact_in(ui, self.desk.person.still, body);
        }
        self.desk.sleeve.paint_in(
            &p,
            case::Artwork {
                format: self.desk.home.case_format,
                collector: self.desk.home.collector,
                motion: None,
                title,
                summary: if hide { "" } else { &item.description },
                release: if demo { "2014" } else { title },
                image: self.desk.art.get(&ctx, &item.logo),
            },
            body,
        );
        let button = |ui: &mut Ui, x, y, label: &str, tip: &str, selected: bool, color: Color| {
            let r = rect(x, y, if label == "▶" { 49. } else { 36. }, 49.);
            let b = ui
                .interact(r, ui.id().with(tip), Sense::click())
                .on_hover_text(tip)
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let red = label == "▶";
            p.rect(
                r,
                11. * k,
                if red {
                    Color::from_rgb(196, 10, 26)
                } else {
                    Color::from_white_alpha(if b.hovered() || selected { 16 } else { 0 })
                },
                Stroke::new(
                    if red { 2. } else { 1. },
                    if red {
                        Color::LIGHT_RED
                    } else {
                        Color::from_white_alpha(8)
                    },
                ),
                StrokeKind::Inside,
            );
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                label,
                FontId::proportional(23. * k),
                color,
            );
            b.clicked() && available
        };
        leave |= button(ui, 26., 34., "‹", "Retour", false, Color::WHITE);
        if let Some(icon) = self.desk.art.symbol(&ctx, 3) {
            art::paint(&p, rect(77., 50., 17., 17.), icon, false)
        }
        text(104., 58., "S É R I E", 14., Color::LIGHT_GRAY);
        let font = chrome::bold(38. * k);
        let name = p.layout_no_wrap(title.into(), font.clone(), Color::WHITE);
        p.with_clip_rect(rect(24., 88., 735., 56.)).text(
            at(26., 118.),
            Align2::LEFT_CENTER,
            title,
            chrome::bold(font.size * (735. * k / name.size().x).clamp(0.65, 1.)),
            Color::WHITE,
        );
        let mut xpos = 26.;
        for label in if demo {
            vec!["2014", "42 min", "Drame"]
        } else {
            vec![item.group.as_str()]
        } {
            let label = label.chars().take(65).collect::<String>();
            let g = p.layout_no_wrap(label, chrome::bold(16. * k), Color::WHITE);
            let width = g.size().x / k + 28.;
            p.rect_filled(
                rect(xpos, 150., width, 30.),
                15. * k,
                Color::from_white_alpha(3),
            );
            p.galley(
                at(xpos + 14., 165.) - vec2(0., g.size().y / 2.),
                g,
                Color::WHITE,
            );
            xpos += width + 10.;
        }
        let current = browser.current;
        let group = &browser.groups[browser.season];
        let number = current - group.start + 1;
        let ep = &self.episodes[current];
        let season = season_name(ep);
        let season_num = season.strip_prefix("Saison ").unwrap_or(season);
        let progress_fraction = |id: &str| {
            self.lib
                .history
                .get(id)
                .map_or(0., |b| b.at as f32 / b.length.max(1) as f32)
        };
        let percent = progress_fraction(&ep.id);
        let watched = finished_episode(&self.lib, &ep.id);
        play |= button(ui, 26., 189., "▶", "Lire cet épisode", false, Color::WHITE);
        text(
            84.,
            214.,
            &format!("S{season_num} · E{number}"),
            15.,
            Color::LIGHT_GRAY,
        );
        let x =
            141. + (season_num.len().saturating_sub(1) + number.to_string().len() - 1) as f32 * 9.;
        let fav = self.lib.favorites.contains(&item.id);
        favorite |= button(
            ui,
            x,
            189.,
            if fav { "★" } else { "☆" },
            "Série favorite · F",
            fav,
            Color::GOLD,
        );
        mark |= button(
            ui,
            x + 45.,
            189.,
            "✓",
            "Vu ou non vu · V",
            watched,
            if watched { MINT } else { Color::WHITE },
        );
        if button(
            ui,
            x + 90.,
            189.,
            "☰",
            "Synopsis et épisodes",
            false,
            Color::WHITE,
        ) {
            browser.synopsis = true
        }
        if button(
            ui,
            x + 135.,
            189.,
            "⚙",
            "Options de série",
            false,
            Color::WHITE,
        ) {
            browser.options = true
        }
        progress(&p, rect(26., 251., 223., 8.), percent, Color::LIGHT_GRAY);
        let state = if watched {
            "Vu".into()
        } else if percent > 0. {
            format!("À reprendre · {:.0} %", percent * 100.)
        } else {
            "Non vu".into()
        };
        text(259., 255., &state, 14., Color::LIGHT_GRAY);
        p.rect_filled(rect(26., 272., 675., 1.), 0., Color::from_white_alpha(70));
        text(
            26.,
            291.,
            &format!("{}  ·  ÉPISODE {number}", season.to_uppercase()),
            15.,
            Color::LIGHT_GRAY,
        );
        let desc = if hide {
            "Résumé masqué"
        } else if ep.description.is_empty() {
            &item.description
        } else {
            &ep.description
        };
        let summary = if demo || hide {
            desc.to_string()
        } else {
            format!("{}\n{}", ep.title, desc)
        };
        let galley = p.layout(
            summary.clone(),
            FontId::proportional(18. * k),
            Color::WHITE,
            666. * k,
        );
        p.with_clip_rect(rect(26., 306., 675., 256.))
            .galley(at(26., 306.), galley, Color::WHITE);
        if ui
            .interact(
                rect(26., 306., 675., 256.),
                ui.id().with("summary"),
                Sense::click(),
            )
            .clicked()
            && available
        {
            browser.synopsis = true
        }
        if !self.notice.is_empty() {
            text(26., 582., &self.notice, 16., Color::LIGHT_RED)
        }
        let y = h / k - 277.;
        let mut jump = None;
        let capacity = (((w / k - 26.) / 144.).floor() as usize).max(1);
        let start = browser.season.saturating_sub(capacity - 1);
        let mut x = 26.;
        for (n, range) in browser.groups.iter().enumerate().skip(start) {
            if x * k > w {
                break;
            }
            let active = n == browser.season;
            let name = season_name(&self.episodes[range.start]);
            let complete = range
                .clone()
                .filter(|&j| finished_episode(&self.lib, &self.episodes[j].id))
                .count();
            let count = if complete > 0 {
                format!("{complete}/{}", range.len())
            } else {
                range.len().to_string()
            };
            let width = if complete > 0 { 144. } else { 132. };
            let r = rect(x, y, width, 34.);
            let resp = ui.interact(r, ui.id().with(("season", n)), Sense::click());
            p.rect(
                r,
                17. * k,
                if active {
                    Color::from_rgb(64, 55, 82)
                } else {
                    Color::from_white_alpha(if resp.hovered() { 20 } else { 3 })
                },
                Stroke::new((active && !browser.row) as u8 as f32, LILAC),
                StrokeKind::Inside,
            );
            text(
                x + 13.,
                y + 17.,
                name,
                17.,
                if active {
                    Color::WHITE
                } else {
                    Color::LIGHT_GRAY
                },
            );
            let pill = rect(
                x + width - if complete > 0 { 53. } else { 38. },
                y + 6.,
                if complete > 0 { 46. } else { 31. },
                22.,
            );
            p.rect_filled(pill, 11. * k, Color::from_white_alpha(5));
            p.text(
                pill.center(),
                Align2::CENTER_CENTER,
                count,
                chrome::bold(13. * k),
                Color::LIGHT_GRAY,
            );
            if resp.clicked() && available {
                jump = Some((range.start, false, false))
            }
            x += width + 9.;
        }
        let y = y + 52.;
        let shown = (((w / k - 26.) / 265.).floor() as usize).max(1);
        let start = group.start.max((current + 1).saturating_sub(shown));
        for (col, j) in (start..group.end).enumerate() {
            let x = 26. + 265. * col as f32;
            if x * k >= w {
                break;
            }
            let r = rect(x, y, 252., 142.);
            let e = &self.episodes[j];
            let seen = finished_episode(&self.lib, &e.id);
            let selected = browser.row && j == current;
            let resp = ui
                .interact(
                    rect(x, y, 252., 207.),
                    ui.id().with(("episode", j)),
                    Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            p.rect_filled(r, 12. * k, TILE);
            let logo = if hide && !seen { &item.logo } else { &e.logo };
            if let Some((id, size)) = self.desk.art.get(&ctx, logo) {
                let crop = egui::Image::from_texture((id, size)).corner_radius(12. * k);
                let ratio = (size.x / size.y) / (r.width() / r.height());
                let uv = Rect::from_center_size(
                    pos2(0.5, 0.5),
                    vec2((1. / ratio).min(1.), ratio.min(1.)),
                );
                crop.uv(uv).paint_at(ui, r);
            }
            let ratio = progress_fraction(&e.id);
            let mut duration = if demo {
                "42 min".into()
            } else {
                self.lib
                    .history
                    .get(&e.id)
                    .map_or(String::new(), |b| time(b.length))
            };
            if seen || ratio > 0. {
                let badge = at(x + if seen { 233. } else { 18. }, y + 19.);
                let painter = ui.painter();
                painter.circle_filled(
                    badge,
                    10. * k,
                    if seen {
                        Color::from_rgb(28, 154, 81)
                    } else {
                        Color::from_black_alpha(205)
                    },
                );
                painter.text(
                    badge,
                    Align2::CENTER_CENTER,
                    if seen { "✓" } else { "▶" },
                    FontId::proportional(13. * k),
                    Color::WHITE,
                );
                if !duration.is_empty() {
                    duration.push_str("  ·  ")
                }
                if seen {
                    duration.push_str("Vu")
                } else {
                    duration.push_str(&format!("{:.0} %", ratio * 100.));
                    progress(painter, rect(x + 3., y + 137., 246., 5.), ratio, LILAC);
                }
            }
            if selected || resp.hovered() {
                ui.painter().rect_stroke(
                    r.expand(3. * k),
                    13. * k,
                    Stroke::new(3. * k, LILAC),
                    StrokeKind::Outside,
                );
            }
            p.with_clip_rect(rect(x, y + 143., 250., 28.)).text(
                at(x + 7., y + 157.),
                Align2::LEFT_CENTER,
                episode_name(e, j - group.start + 1, hide),
                chrome::bold(17. * k),
                Color::WHITE,
            );
            text(x + 7., y + 182., &duration, 14., Color::LIGHT_GRAY);
            if resp.clicked() && available {
                jump = Some((j, true, true))
            }
        }
        if mark {
            toggle_watched(&mut self.lib, &ep.id);
            self.desk.changed = true
        }
        if favorite {
            self.lib.favorite(&item.id);
            self.desk.changed = true
        }
        if browser.synopsis {
            let answer = egui::Modal::new(egui::Id::new("synopsis")).show(&ctx, |ui| {
                ui.set_width((560. * k).min(w - 46.));
                ui.heading(title);
                egui::ScrollArea::vertical()
                    .max_height(h * 0.6)
                    .show(ui, |ui| {
                        if !hide {
                            ui.label(&item.description);
                            ui.separator();
                        }
                        ui.strong(format!("{season} · Épisode {number}"));
                        ui.label(summary);
                    });
                ui.button("Fermer").clicked()
            });
            if answer.inner || answer.should_close() {
                browser.synopsis = false
            }
        } else if browser.options {
            let answer = egui::Modal::new(egui::Id::new("series-options")).show(&ctx, |ui| {
                ui.heading(title);
                self.desk.changed |= ui
                    .checkbox(&mut self.desk.person.autoplay, "Enchaîner les épisodes")
                    .changed();
                self.desk.changed |= ui
                    .checkbox(&mut self.desk.person.spoiler, "Masquer les révélations")
                    .changed();
                for (id, badge, label) in [
                    (
                        &self.episodes[group.start].id,
                        format!("S{season_num}"),
                        "Garder cette saison dans le dock",
                    ),
                    (
                        &ep.id,
                        format!("S{season_num}·E{number}"),
                        "Garder cet épisode dans le dock",
                    ),
                ] {
                    let mut pinned = self.desk.person.pinned.contains(id)
                        && self.desk.person.episode_labels.get(id) == Some(&badge);
                    if ui.checkbox(&mut pinned, label).changed() {
                        self.desk.person.pinned.retain(|v| v != id);
                        self.desk.person.episode_labels.remove(id);
                        if pinned {
                            self.desk.person.pinned.push(id.clone());
                            self.desk.person.episode_labels.insert(id.clone(), badge);
                        }
                        self.desk.changed = true;
                    }
                }
                let mut follow = self.desk.person.followed.contains_key(&item.id);
                if ui.checkbox(&mut follow, "Suivre cette série").changed() {
                    if follow {
                        self.desk.person.followed.insert(
                            item.id.clone(),
                            self.episodes.iter().map(|e| e.id.clone()).collect(),
                        );
                    } else {
                        self.desk.person.followed.remove(&item.id);
                    }
                    self.desk.person.acknowledge(&item.id);
                    self.desk.changed = true;
                }
                if self.desk.person.fresh.contains(&item.id)
                    && ui.button("Nouveautés consultées").clicked()
                {
                    self.desk.person.acknowledge(&item.id);
                    self.desk.changed = true
                }
                if ui.button("Gérer le titre et les dossiers").clicked() {
                    self.desk.manage = Some(i);
                    self.desk.edit_title = title.into();
                    return true;
                }
                if ui.button("Chercher dans toutes les saisons").clicked() {
                    browser.search = Some(String::new());
                    return true;
                }
                ui.label("↑ ↓  Saisons ou épisodes     ← →  Choisir");
                ui.label("Entrée  Lire      V  Vu      F  Favori      R  Retourner");
                ui.button("Fermer").clicked()
            });
            if answer.inner || answer.should_close() {
                browser.options = false
            }
        } else if let Some(query) = &mut browser.search {
            let answer = egui::Modal::new(egui::Id::new("episode-search")).show(&ctx, |ui| {
                ui.set_width(w.min(530.) - 30.);
                ui.heading("Toutes les saisons");
                let input = ui.text_edit_singleline(query);
                if !input.has_focus() && !input.lost_focus() {
                    input.request_focus()
                }
                let needle = query.to_lowercase();
                egui::ScrollArea::vertical()
                    .max_height(h * 0.55)
                    .show(ui, |ui| {
                        let mut found = false;
                        for range in &browser.groups {
                            for j in range.clone() {
                                let e = &self.episodes[j];
                                let label = format!(
                                    "{} · {}",
                                    season_name(e),
                                    episode_name(e, j - range.start + 1, hide)
                                );
                                if label.to_lowercase().contains(&needle) {
                                    if ui.selectable_label(current == j, label).clicked()
                                        || (!found && ui.input(|s| s.key_pressed(Key::Enter)))
                                    {
                                        jump = Some((j, true, false));
                                    }
                                    found = true;
                                }
                            }
                        }
                        if !found {
                            ui.weak("Aucun épisode trouvé");
                        }
                    });
                ui.button("Fermer").clicked()
            });
            if answer.inner || answer.should_close() || jump.is_some() {
                browser.search = None
            }
        }
        if let Some((index, row, start)) = jump {
            browser.set(index);
            browser.row = row;
            play = start
        }
        if initial != browser.current {
            self.desk
                .person
                .last_episode
                .insert(item.id.clone(), self.episodes[browser.current].id.clone());
            self.desk.changed = true;
            ctx.request_repaint();
        }
        let index = browser.current;
        if leave {
            self.dismiss_details()
        } else if play {
            self.episode(&ctx, index)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn episodes() -> Vec<Item> {
        (0..24)
            .map(|i| Item {
                id: format!("show:episode:{i}"),
                title: format!("Secret {i}"),
                group: format!("Spécial · Saison {}", i / 8),
                kind: Kind::Episode,
                ..Default::default()
            })
            .collect()
    }
    #[test]
    fn cursor_survives_provider_insertions_and_specials() {
        let mut episodes = episodes();
        episodes.remove(2);
        let mut b = Browser::default();
        b.build(
            &episodes,
            Some(&"show:episode:10".into()),
            &Library::default(),
        );
        assert_eq!((b.current, b.season), (9, 1));
        b.step(-1);
        assert_eq!(b.current, 0);
        b.row = true;
        b.step(100);
        assert_eq!(b.current, 6);
        b.step(isize::MIN);
        assert_eq!(b.current, 0);
        assert_eq!(season_name(&episodes[0]), "Saison 0");
        assert_eq!(episode_name(&episodes[0], 1, true), "Épisode 1");
    }
    #[test]
    fn watched_advances_and_unwatched_deletes_only_current() {
        let eps = episodes();
        let mut lib = Library::default();
        lib.record(&eps[0].id, 7_000, 20_000, 1);
        toggle_watched(&mut lib, &eps[7].id);
        let mut b = Browser::default();
        b.build(&eps, None, &lib);
        assert_eq!(b.current, 8);
        toggle_watched(&mut lib, &eps[7].id);
        assert_eq!(lib.history.len(), 1);
        assert_eq!(lib.resume(&eps[0].id), 7000);
    }
}
