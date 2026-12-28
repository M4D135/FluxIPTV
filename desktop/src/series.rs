//! Navigation by episode identity, including specials and provider renumbering.
use super::*;
use egui::{pos2, vec2, Align2, FontId, Rect, Sense, Stroke, StrokeKind};
use std::ops::Range;
pub(super) mod banner;

#[derive(Default)]
pub(super) struct Browser {
    pub target: Option<(String, bool)>,
    groups: Vec<Range<usize>>,
    current: usize,
    season: usize,
    row: bool,
    action: Option<usize>,
    moved: bool,
    pointer: Option<egui::Pos2>,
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
    fn move_focus(&mut self, direction: Key) {
        self.moved = true;
        match (self.action, direction) {
            (Some(0), Key::ArrowDown | Key::ArrowRight) => self.action = Some(1),
            (Some(_), Key::ArrowUp) => self.action = Some(0),
            (Some(_), Key::ArrowDown) => self.action = None,
            (Some(n), Key::ArrowLeft) if n > 1 => self.action = Some(n - 1),
            (Some(n), Key::ArrowRight) if n < 6 => self.action = Some(n + 1),
            (None, Key::ArrowUp) if self.row => self.row = false,
            (None, Key::ArrowUp) => self.action = Some(1),
            (None, Key::ArrowDown) => self.row = true,
            (None, Key::ArrowLeft) => self.step(-1),
            (None, Key::ArrowRight) => self.step(1),
            _ => {}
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
const LILAC: Color = Color::from_rgb(199, 179, 255);
fn season_name(e: &Item) -> &str {
    e.group.rsplit(" · ").next().unwrap_or(&e.group)
}
fn episode_name(e: &Item, number: usize, hide: bool) -> String {
    if hide || e.title.is_empty() {
        format!("Épisode {number}")
    } else {
        e.title
            .strip_prefix(&format!("E{number} · "))
            .unwrap_or(&e.title)
            .trim()
            .to_owned()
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
        if let Some(item) = self.choose_episode(n) {
            self.play(ctx, item);
        }
    }
    pub(super) fn choose_episode(&mut self, n: usize) -> Option<Item> {
        let show = self.catalog.items.get(self.selected?)?;
        if show.kind != Kind::Series || !self.desk.person.permits(show) {
            return None;
        }
        let ep = self.episodes.get(n)?;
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
            .insert(show.id.clone(), ep.id.clone());
        self.desk.changed = true;
        self.playing_episode = Some(n);
        Some(ep.clone())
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
        let mut play = key(Key::Space);
        let mut play_clip = None;
        let mut trailer_key = false;
        let mut mark = key(Key::V);
        let mut favorite = key(Key::F);
        if key(Key::Slash) || key(Key::S) {
            browser.search = Some(String::new())
        }
        for direction in [
            Key::ArrowUp,
            Key::ArrowDown,
            Key::ArrowLeft,
            Key::ArrowRight,
        ] {
            if key(direction) {
                browser.move_focus(direction);
            }
        }
        if key(Key::Enter) {
            ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::Enter));
            match browser.action {
                Some(0) => leave = true,
                Some(2) => favorite = true,
                Some(3) => mark = true,
                Some(4) => browser.synopsis = true,
                Some(5) => browser.options = true,
                Some(6) => trailer_key = true,
                None if !browser.row && browser.moved => browser.row = true,
                _ => play = true,
            }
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
                    browser.moved = true;
                    browser.action = None;
                    browser.row = pos.y > h - 236. * k;
                    browser.step(if amount < 0. { 1 } else { -1 });
                }
            }
        }
        // Swift leaves the selection banner under the series information.
        if !self.desk.person.contrast && !self.desk.home.hide_artwork {
            let key = if demo {
                "demo-landscape-2"
            } else if !self.trailer.extra.backdrop.is_empty() {
                &self.trailer.extra.backdrop
            } else {
                item.logo.as_str()
            };
            if self.desk.art.get(&ctx, key).is_some() {
                if let Some(texture) = self.desk.art.backdrop(&ctx, key, self.desk.home.shade) {
                    art::paint(&p, screen, texture, true)
                }
            }
        }
        chrome::detail_shade(&p, screen);
        let year = catalog_ui::release_year(item).map(|v| v.to_string());
        let release = self
            .metadata
            .as_ref()
            .map(|m| m.release_date.trim())
            .filter(|s| !s.is_empty())
            .or(year.as_deref());
        // A series sleeve stands above the season strip. Its face measures
        // 406 by 567 points in the original 1440 × 900 layout.
        let body = Rect::from_center_size(pos2(w * 0.741, 317. * k), vec2(406., 567.) * k);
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
                release: release.unwrap_or(&item.title),
                image: if self.desk.home.hide_artwork {
                    None
                } else {
                    self.desk.art.get(
                        &ctx,
                        if item.logo.is_empty() {
                            &self.trailer.extra.art
                        } else {
                            &item.logo
                        },
                    )
                },
            },
            body,
        );
        let button = |ui: &mut Ui, art: &mut art::Art, x, y, symbol, hot, tip: &str, tint| {
            let r = rect(x, y, if symbol == 11 { 49. } else { 36. }, 49.);
            let b = ui
                .interact(r, ui.id().with(tip), Sense::click())
                .on_hover_text(tip)
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            chrome::detail_control(&p, art, symbol, r, tint, hot || b.hovered(), true);
            b.clicked() && available
        };
        leave |= button(
            ui,
            &mut self.desk.art,
            26.,
            34.,
            7,
            browser.action == Some(0),
            "Retour au catalogue",
            Color::WHITE,
        );
        if let Some((id, size)) = self.desk.art.symbol(&ctx, 3) {
            let bounds = Rect::from_center_size(at(86., 58.), size * (17. * k / size.max_elem()));
            p.image(
                id,
                bounds,
                Rect::from_min_max(egui::Pos2::ZERO, pos2(1., 1.)),
                LILAC,
            );
        }
        let mut word = egui::text::LayoutJob::simple_singleline(
            self.desk.t("SÉRIE").into(),
            chrome::bold(14. * k),
            Color::WHITE.gamma_multiply(0.88),
        );
        word.sections[0].format.extra_letter_spacing = 1.3 * k;
        let g = p.layout_job(word);
        p.galley(at(104., 58.) - vec2(0., g.size().y * 0.5), g, Color::WHITE);
        let mut job = egui::text::LayoutJob::simple_singleline(
            title.into(),
            chrome::bold(38. * k),
            Color::WHITE,
        );
        job.sections[0].format.extra_letter_spacing = -0.7 * k;
        let name = p.layout_job(job.clone());
        let name = if name.size().x > 675. * k {
            job.sections[0].format.font_id.size *= (675. * k / name.size().x).max(0.60);
            job.wrap.max_width = 675. * k;
            job.wrap.max_rows = 1;
            p.layout_job(job)
        } else {
            name
        };
        p.galley(
            at(26., 119.) - vec2(0., name.size().y * 0.5),
            name,
            Color::WHITE,
        );
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(rect(26., 150., 675., 31.))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 8. * k;
                if demo {
                    for (value, icon) in [("2014", Some(41)), ("42 min", Some(42)), ("Drame", None)]
                    {
                        chrome::fact_chip(ui, &mut self.desk.art, value, icon, 0.75 * k);
                    }
                } else {
                    let episode = &self.episodes[browser.current];
                    if let Some(h) = self
                        .lib
                        .history
                        .get(&episode.id)
                        .filter(|b| b.length >= 60000)
                    {
                        chrome::fact_chip(
                            ui,
                            &mut self.desk.art,
                            &chrome::title_duration(&(h.length / 60000).to_string()),
                            Some(42),
                            0.75 * k,
                        );
                    }
                    if let Some(date) = release {
                        chrome::fact_chip(
                            ui,
                            &mut self.desk.art,
                            &chrome::release_label(date, self.desk.home.english),
                            Some(41),
                            0.75 * k,
                        );
                    }
                    let genre = self
                        .metadata
                        .as_ref()
                        .map(|m| m.genre.as_str())
                        .filter(|s| !s.trim().is_empty())
                        .or(item.genre.as_deref())
                        .unwrap_or(&item.group);
                    chrome::fact_chip(ui, &mut self.desk.art, genre, None, 0.75 * k);
                }
            },
        );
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
        play |= button(
            ui,
            &mut self.desk.art,
            26.,
            189.,
            11,
            browser.action == Some(1),
            "Lire cet épisode",
            Color::WHITE,
        );
        let label = p.text(
            at(84., 214.),
            Align2::LEFT_CENTER,
            format!("S{season_num} · E{number}"),
            chrome::bold(15. * k),
            Color::LIGHT_GRAY,
        );
        let x = label.right() / k + 9.;
        let fav = self.lib.favorites.contains(&item.id);
        favorite |= button(
            ui,
            &mut self.desk.art,
            x,
            189.,
            if fav { 5 } else { 35 },
            browser.action == Some(2),
            "Série favorite · F",
            Color::GOLD,
        );
        mark |= button(
            ui,
            &mut self.desk.art,
            x + 45.,
            189.,
            if watched { 74 } else { 73 },
            browser.action == Some(3),
            if watched {
                "Marquer comme non vu · V"
            } else {
                "Marquer comme vu · V"
            },
            Color::WHITE,
        );
        if button(
            ui,
            &mut self.desk.art,
            x + 90.,
            189.,
            72,
            browser.action == Some(4),
            "Description complète",
            Color::WHITE,
        ) {
            browser.synopsis = true
        }
        if button(
            ui,
            &mut self.desk.art,
            x + 135.,
            189.,
            29,
            browser.action == Some(5),
            "Ma bibliothèque",
            Color::WHITE,
        ) {
            browser.options = true
        }
        // The episode page replaces the generic details view once seasons
        // arrive. Keep its trailer action beside the other series controls.
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(rect(x + 180., 189., (635. - x).max(240.), 49.))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| {
                if !available {
                    ui.disable();
                }
                ui.spacing_mut().item_spacing.x = 8. * k;
                play_clip = self.trailer.control(
                    ui,
                    &mut self.desk,
                    item,
                    self.metadata.as_ref(),
                    &self.lib,
                    (browser.action == Some(6)).then_some(trailer_key),
                );
            },
        );
        if !self.trailer.message.is_empty() {
            let mut job = egui::text::LayoutJob::simple_singleline(
                self.trailer.message.clone(),
                chrome::bold(14. * k),
                Color::WHITE,
            );
            job.wrap.max_width = 445. * k;
            job.wrap.max_rows = 1;
            p.galley(at(230., 50.), p.layout_job(job), Color::WHITE);
        }
        let dy = if watched || self.lib.resume(&ep.id) > 0 {
            progress(
                &p,
                rect(26., 251., 223., 8.),
                percent,
                Color::from_gray(175),
            );
            let state = if watched {
                format!("✓ {}", self.desk.t("Vu"))
            } else {
                format!("{} · {:.0} %", self.desk.t("À reprendre"), percent * 100.)
            };
            text(259., 255., &state, 14., Color::LIGHT_GRAY);
            0.
        } else {
            -21.
        };
        p.rect_filled(
            rect(26., 272. + dy, 675., 1.),
            0.,
            Color::WHITE.gamma_multiply(0.25),
        );
        let mut heading = egui::text::LayoutJob::simple_singleline(
            format!("{} · ÉPISODE {number}", season.to_uppercase()),
            chrome::bold(14. * k),
            Color::LIGHT_GRAY,
        );
        heading.sections[0].format.extra_letter_spacing = 1.3 * k;
        let g = p.layout_job(heading);
        p.galley(
            at(26., 290. + dy) - vec2(0., g.size().y * 0.5),
            g,
            Color::WHITE,
        );
        let desc = if hide {
            "Résumé masqué"
        } else if ep.description.is_empty() {
            &item.description
        } else {
            &ep.description
        };
        let own = episode_name(ep, number, hide);
        let named = !hide
            && !own.is_empty()
            && own != number.to_string()
            && own.to_lowercase() != format!("épisode {number}")
            && own.to_lowercase() != format!("episode {number}");
        let mut top = 305. + dy;
        if named {
            p.with_clip_rect(rect(26., top, 675., 28.)).text(
                at(26., top),
                Align2::LEFT_TOP,
                &own,
                chrome::bold(22. * k),
                Color::WHITE,
            );
            top += 32.;
        }
        let mut job = egui::text::LayoutJob::simple(
            desc.into(),
            FontId::proportional(18.8 * k),
            Color::WHITE.gamma_multiply(0.94),
            675. * k,
        );
        job.sections[0].format.line_height = Some(25. * k);
        job.wrap.max_rows = 6;
        p.galley(at(26., top), p.layout_job(job), Color::WHITE);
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
        let pointer = ctx.input(|state| state.pointer.hover_pos());
        let moved = browser.pointer.is_some() && browser.pointer != pointer;
        browser.pointer = pointer;
        let y = h / k - 276.;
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
                Stroke::new(
                    (active && !browser.row && browser.action.is_none()) as u8 as f32,
                    LILAC,
                ),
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
                let choice = if active {
                    current
                } else {
                    range
                        .clone()
                        .filter_map(|j| {
                            self.lib
                                .history
                                .get(&self.episodes[j].id)
                                .map(|p| (j, p.seen))
                        })
                        .max_by_key(|(_, t)| *t)
                        .map_or(range.start, |(j, _)| j)
                };
                jump = Some((choice, true, false))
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
            if let Some((id, size)) = (!self.desk.home.hide_artwork)
                .then(|| self.desk.art.get(&ctx, logo))
                .flatten()
            {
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
            p.text(
                at(x + 7., y + 182.),
                Align2::LEFT_CENTER,
                &duration,
                FontId::proportional(14. * k),
                Color::LIGHT_GRAY,
            );
            if available && (resp.clicked() || moved && resp.hovered()) {
                jump = Some((j, true, resp.clicked()))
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
            let summary = if hide || desc == item.description || item.description.is_empty() {
                desc.to_string()
            } else {
                format!("{}\n\n{season} · {own}\n{desc}", item.description)
            };
            if chrome::description_screen(
                &ctx,
                &mut self.desk.art,
                title,
                &summary,
                self.desk.home.english,
            ) {
                browser.synopsis = false;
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
                self.trailer.choices(
                    ui,
                    item,
                    self.metadata.as_ref(),
                    &self.desk.home,
                    self.desk.person.child,
                );
                if let Some(url) = &self.trailer.stream {
                    if ui
                        .button(if self.desk.home.english {
                            "Play trailer"
                        } else {
                            "Voir la bande-annonce"
                        })
                        .clicked()
                    {
                        play_clip = Some(Item {
                            kind: Kind::Movie,
                            title: format!("Bande-annonce · {}", item.title),
                            id: format!("trailer-{}", item.id),
                            url: url.clone(),
                            ..Default::default()
                        });
                        return true;
                    }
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
            browser.moved = true;
            browser.action = None;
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
        } else if let Some(clip) = play_clip {
            self.playing_episode = None;
            self.watch(&ctx, clip, 0);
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
    fn clicking_the_current_episode_closes_the_rail_without_restarting_it() {
        let ctx = Context::default();
        let mut d = Dock::new(&ctx);
        d.desk.home.hide_artwork = true;
        d.desk.flyout = banner::ID;
        let episodes = episodes();
        let eps = &episodes[..5];
        let mut picker = Browser::for_playback(eps, 1, &d.lib);
        let mut frame = |events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1024., 576.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    let next = picker.banner(
                        ctx,
                        &mut d.desk,
                        &mut d.lib,
                        eps,
                        &Item::default(),
                        (1, 15000, 30000),
                    );
                    assert_eq!(next, None);
                },
            )
        };
        frame(vec![]);
        let pos = frame(vec![])
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text().contains("Secret 1") => {
                    Some(t.pos + vec2(40., -40.))
                }
                _ => None,
            })
            .expect("playing episode");
        let click = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        frame(vec![egui::Event::PointerMoved(pos), click(true)]);
        frame(vec![click(false)]);
        assert_eq!(d.desk.flyout, 0);
    }

    #[test]
    fn playback_rail_centres_current_episode_and_resumes_other_season() {
        let ctx = Context::default();
        let mut d = Dock::new(&ctx);
        d.desk.flyout = banner::ID;
        d.desk.home.hide_artwork = true;
        d.desk.person.spoiler = true;
        let eps = episodes();
        let show = Item::default();
        d.lib.record(&eps[3].id, 12000, 30000, 1);
        let mut picker = Browser::for_playback(&eps, 15, &d.lib);
        let mut frame = |key: Option<Key>| {
            let mut next = None;
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1024., 576.))),
                    events: key
                        .into_iter()
                        .map(|key| egui::Event::Key {
                            key,
                            physical_key: None,
                            pressed: true,
                            repeat: false,
                            modifiers: Default::default(),
                        })
                        .collect(),
                    ..Default::default()
                },
                |ctx| {
                    next = picker.banner(
                        ctx,
                        &mut d.desk,
                        &mut d.lib,
                        &eps,
                        &show,
                        (15, 15000, 30000),
                    )
                },
            );
            let labels: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Text(t) if s.clip_rect.contains(t.pos) => {
                        Some(t.galley.text().to_owned())
                    }
                    _ => None,
                })
                .collect();
            (next, labels)
        };
        frame(None);
        let (_, playing) = frame(None);
        assert!(
            playing.iter().any(|t| t.contains("Secret 15")),
            "{playing:?}"
        );
        assert!(playing.iter().any(|t| t.contains("En lecture")));
        assert!(!playing.iter().any(|t| t.contains("Secret 14")));
        assert_eq!(frame(Some(Key::ArrowUp)).0, None);
        let (_, season) = frame(Some(Key::ArrowLeft));
        assert!(season.iter().any(|t| t.contains("40 %")), "{season:?}");
        assert_eq!(frame(Some(Key::ArrowDown)).0, None);
        assert_eq!(frame(Some(Key::Enter)).0, Some((3, 12000)));
        assert_eq!(d.desk.flyout, 0);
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
    fn moves_between_back_actions_seasons_and_episodes() {
        let mut b = Browser::default();
        b.build(&episodes(), None, &Library::default());
        b.move_focus(Key::ArrowUp);
        b.move_focus(Key::ArrowRight);
        assert_eq!(b.action, Some(2));
        b.move_focus(Key::ArrowUp);
        assert_eq!(b.action, Some(0));
        b.move_focus(Key::ArrowDown);
        b.move_focus(Key::ArrowDown);
        b.move_focus(Key::ArrowRight);
        b.move_focus(Key::ArrowDown);
        b.move_focus(Key::ArrowRight);
        assert_eq!((b.action, b.season, b.current, b.row), (None, 1, 9, true));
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
