use super::*;
use chrono::{DateTime, Local, TimeZone, Timelike};
use egui::{vec2, Align2, Rect, Stroke, StrokeKind};
pub(super) const SPAN: i64 = 7200;
pub(super) fn clock(t: i64) -> String {
    DateTime::from_timestamp(t, 0)
        .map(|v| v.with_timezone(&Local).format("%H:%M").to_string())
        .unwrap_or_default()
}
fn slot(t: i64) -> i64 {
    let Some(local) = DateTime::from_timestamp(t, 0).map(|v| v.with_timezone(&Local)) else {
        return t;
    };
    t - i64::from(local.minute() % 30) * 60 - i64::from(local.second())
}
pub(super) fn calendar_day<T: TimeZone>(zone: &T, start: i64, offset: i64) -> Option<i64> {
    let local = zone.timestamp_opt(start, 0).single()?.naive_local();
    let dest = local.checked_add_signed(chrono::Duration::days(offset))?;
    // A spring-forward day can skip the requested half hour.
    (0..=4)
        .find_map(|step| {
            zone.from_local_datetime(
                &dest.checked_add_signed(chrono::Duration::minutes(step * 30))?,
            )
            .earliest()
        })
        .map(|d| d.timestamp())
}
// Calendar boundaries are local. Archive retention is measured backwards
// from the actual instant and belongs only to the selected stream.
fn archive_days<T: TimeZone>(
    zone: &T,
    now: i64,
    channel: &Item,
    rows: &[Programme],
) -> BTreeSet<i64> {
    let mut offsets = BTreeSet::new();
    let Some(days) = channel
        .catchup
        .as_ref()
        .map(|c| i64::from(c.days.min(90)))
        .filter(|d| *d > 0)
    else {
        return offsets;
    };
    let Some(current) = zone.timestamp_opt(now, 0).single() else {
        return offsets;
    };
    let last = current.date_naive();
    let earliest = now.saturating_sub(days * 86400);
    let from = rows.partition_point(|p| p.start < earliest);
    for row in rows[from..].iter().take_while(|r| r.start < now) {
        if !(1..=86400).contains(&row.end.saturating_sub(row.start)) {
            continue;
        }
        for stamp in [row.start, row.end - 1] {
            if let Some(t) = zone.timestamp_opt(stamp, 0).single() {
                let d = (t.date_naive() - last).num_days();
                if (-days..0).contains(&d) {
                    offsets.insert(d);
                }
            }
        }
    }
    offsets
}

fn day_window(now: i64, day: i64, selected: i64, start: i64) -> Option<i64> {
    if day == 0 {
        return None;
    }
    calendar_day(&Local, start, day - selected).or(Some(slot(now)))
}

pub(super) fn matches(p: &Programme, q: &str) -> bool {
    q.is_empty()
        || [&p.title, &p.description, &p.category]
            .into_iter()
            .any(|v| dock_core::discovery::fold(v).contains(q))
}
pub(super) fn segment(p: &Programme, start: i64) -> Option<(f32, f32)> {
    let end = start + SPAN;
    if p.start >= end || p.end <= start || p.end <= p.start {
        return None;
    }
    Some((
        (p.start.max(start) - start) as f32 / SPAN as f32,
        (p.end.min(end) - start) as f32 / SPAN as f32,
    ))
}

// Each visible interval has its own identity. The same programme can resume
// after a short bulletin, so a programme start alone cannot identify a cell.
type Cell = (usize, i64, i64);
fn cells(rows: &[Programme], title: &str, query: &str, start: i64) -> Vec<Cell> {
    let mut cells = dock_core::programme_spans(rows, start, SPAN);
    if !query.is_empty() && !dock_core::discovery::fold(title).contains(query) {
        cells.retain(|&(n, _, _)| matches(&rows[n], query));
    }
    cells
}

fn nearest(cells: &[Cell], at: i64) -> Option<i64> {
    let next = cells.partition_point(|&(_, _, end)| end <= at);
    cells.get(next).or_else(|| cells.last()).map(|c| c.1)
}

// The channel column is a valid stop to the left of the first programme.
// Advance the two-hour window only once there are no more visible cells.
fn horizontal(cells: &[Cell], left: Option<i64>, dx: i64, now: i64) -> (i64, Option<i64>) {
    if let Some(i) = left.and_then(|t| cells.iter().position(|c| c.1 == t)) {
        if dx < 0 && i == 0 {
            return (0, None);
        }
        if let Some(cell) = cells.get(i.saturating_add_signed(dx as isize)) {
            return (0, Some(cell.1));
        }
    } else if dx > 0 && !cells.is_empty() {
        return (0, nearest(cells, now));
    }
    (SPAN * dx, None)
}

impl Schedules {
    pub(crate) fn open_search(&mut self) {
        self.find_show(self.start.unwrap_or_else(|| slot(now() as i64)), "");
    }
}
impl Dock {
    pub(crate) fn preview_listing(&mut self, mode: &str) {
        let start = self.epg.preview_time.unwrap_or_else(|| slot(now() as i64));
        if mode == "guide-search" {
            self.epg.find_show(start, "phare");
        } else if mode == "guide-detail" {
            if let Some(&i) = self.results.get(1) {
                let it = &self.catalog.items[i];
                if let Some(p) = self.epg.current(self.guide.as_ref(), it, start) {
                    let card = listing::Listing::new(i, it, p, start);
                    self.desk.cursor = 1;
                    self.epg.selected = Some((i, start));
                    self.epg.panel = Some(listing::Panel::Detail(card, 0));
                }
            }
        }
    }

    pub(crate) fn timeline(&mut self, ui: &mut Ui, u: f32) {
        let ctx = ui.ctx().clone();
        let (play, replay, see) = self.draw_schedule(ui, u, false);
        if let Some(i) = play {
            self.show_title(&ctx, i);
        } else if let Some(item) = replay {
            self.play(&ctx, item);
        } else if let Some(i) = see {
            self.select(&ctx, i);
        }
    }

    /// Browsing the guide during playback must not tune the channel until
    /// the viewer makes a choice, or move the underlying catalogue cursor.
    pub(crate) fn player_guide(&mut self, ctx: &Context) {
        let u = chrome::unit(ctx.screen_rect().size());
        let size = ctx.screen_rect().size() * vec2(0.90, 0.79);
        let mut choice = None;
        let saved = (self.desk.cursor, self.desk.jump);
        self.desk.cursor = self.epg.player_cursor.unwrap_or(self.desk.zap_cursor);
        self.desk.jump = self.epg.player_cursor.is_none();
        if self.desk.jump {
            self.epg.selected = None;
            self.epg.start = None;
            self.epg.search = false;
            self.desk.guide_search.clear();
        }
        let title = if self.desk.home.english {
            "TV guide"
        } else {
            "Guide TV"
        };
        egui::Window::new(title)
            .id(egui::Id::new("live-guide"))
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(size)
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .frame(
                egui::Frame::NONE
                    .inner_margin((16. * u) as i8)
                    .fill(Color::from_rgba_unmultiplied(12, 21, 34, 237))
                    .stroke(Stroke::new(1., Color::from_white_alpha(49)))
                    .corner_radius(30. * u),
            )
            .show(ctx, |ui| {
                ui.set_min_size(size);
                let (live, replay, _) = self.draw_schedule(ui, u, true);
                choice = replay.or_else(|| live.and_then(|i| self.catalog.items.get(i).cloned()));
            });
        self.epg.player_cursor = Some(self.desk.cursor);
        (self.desk.cursor, self.desk.jump) = saved;
        if let Some(item) = choice {
            self.desk.flyout = 0;
            if self.session.as_ref().is_some_and(|s| s.item.id == item.id) {
                return;
            }
            if let Some(old) = self.session.take() {
                old.record(&mut self.lib);
            }
            self.watch(ctx, item, 0);
        }
    }

    fn draw_schedule(
        &mut self,
        ui: &mut Ui,
        u: f32,
        playing: bool,
    ) -> (Option<usize>, Option<Item>, Option<usize>) {
        let panel_was_open = self.epg.panel_open();
        let channels = if playing {
            self.desk.playing_group.as_slice()
        } else {
            self.results.as_slice()
        };
        let en = self.desk.home.english;
        let t = |fr: &'static str, other: &'static str| if en { other } else { fr };
        let now = self.epg.preview_time.unwrap_or_else(|| now() as i64);
        let mut start = self.epg.start.unwrap_or_else(|| slot(now));
        let current = Local::now().date_naive();
        let day = |s: i64| {
            Local
                .timestamp_opt(s, 0)
                .single()
                .map_or(0, |v| (v.date_naive() - current).num_days())
        };
        let today = day(start);
        let caption = |i: i64| match i {
            0 => t("Aujourd’hui", "Today").into(),
            1 => t("Demain", "Tomorrow").into(),
            -1 => t("Hier", "Yesterday").into(),
            _ => {
                let d = current + chrono::Duration::days(i);
                use chrono::Datelike;
                let names = if en {
                    ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
                } else {
                    ["Lun.", "Mar.", "Mer.", "Jeu.", "Ven.", "Sam.", "Dim."]
                };
                format!(
                    "{} {}",
                    names[d.weekday().num_days_from_monday() as usize],
                    d.day()
                )
            }
        };
        let tint = Color::from_rgb(73, 222, 244);
        let focus = chrome::selection(self.desk.home.selection);
        let (header, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), 66. * u), egui::Sense::hover());
        let p = ui.painter();
        let mut header = header;
        if !playing {
            let r = Rect::from_center_size(
                header.right_center() - vec2(72. * u, 0.),
                Vec2::splat(40. * u),
            );
            let (symbol, label) = if self.epg.expanded {
                ("↙", t("Restaurer la colonne", "Show sidebar"))
            } else {
                ("↗", t("Agrandir le guide", "Expand guide"))
            };
            if ui
                .interact(r, ui.id().with("expand-guide"), egui::Sense::click())
                .on_hover_text(label)
                .clicked()
            {
                self.epg.expanded = !self.epg.expanded;
            }
            p.circle_filled(r.center(), r.width() / 2., Color::from_white_alpha(26));
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                symbol,
                chrome::bold(21. * u),
                Color::WHITE,
            );
        }
        if playing {
            let at = header.left_center() + vec2(23. * u, 0.);
            let button = Rect::from_center_size(at, Vec2::splat(42. * u));
            let back = ui
                .interact(button, ui.id().with("close-guide"), egui::Sense::click())
                .on_hover_text(t("Retour au direct", "Back to live TV"));
            p.circle_filled(
                at,
                19. * u,
                Color::from_white_alpha(if back.hovered() { 58 } else { 26 }),
            );
            let stroke = Stroke::new(2.2 * u, Color::WHITE);
            for y in [-7., 7.] {
                p.line_segment([at + vec2(-4., 0.) * u, at + vec2(3., y) * u], stroke);
            }
            if back.clicked() {
                self.desk.flyout = 0;
            }
            header.min.x += 55. * u;
        }
        p.text(
            header.left_top() + vec2(4., 2.) * u,
            Align2::LEFT_TOP,
            t("Guide TV", "TV guide"),
            chrome::bold(28. * u),
            Color::WHITE,
        );
        let group = if self.group.is_empty() {
            t("Télévision", "Live TV")
        } else {
            &self.group
        };
        p.text(
            header.left_bottom() - vec2(-4., 5.) * u,
            Align2::LEFT_BOTTOM,
            format!(
                "{} · {} · {} {}",
                group,
                caption(today),
                channels.len(),
                t("chaînes", "channels")
            ),
            egui::FontId::proportional(17. * u),
            MUTED,
        );
        let button = Rect::from_center_size(
            header.right_center() - vec2(23. * u, 0.),
            Vec2::splat(35. * u),
        );
        p.circle_filled(
            button.center(),
            button.width() / 2.,
            Color::from_white_alpha(26),
        );
        let lens = button.center() - vec2(2., 2.) * u;
        p.circle_stroke(lens, 7. * u, Stroke::new(2. * u, Color::WHITE));
        p.line_segment(
            [lens + Vec2::splat(5. * u), lens + Vec2::splat(11. * u)],
            Stroke::new(2. * u, Color::WHITE),
        );
        if ui
            .interact(button, ui.id().with("epg-search"), egui::Sense::click())
            .on_hover_text(t(
                "Rechercher un programme · Maj + clic pour filtrer la grille",
                "Search programmes · Shift-click to filter the grid",
            ))
            .clicked()
        {
            if ui.input(|k| k.modifiers.shift) || self.epg.search {
                self.epg.search = !self.epg.search;
                self.desk.guide_search.clear();
            } else {
                self.epg.find_show(start, "");
            }
        }
        let size = ui.available_size();
        let block = Rect::from_min_size(ui.cursor().min, size);
        ui.painter().rect_filled(
            block,
            30. * u,
            if self.epg.expanded || self.desk.theme() == 3 {
                Color::from_black_alpha(80)
            } else {
                Color::from_rgba_unmultiplied(25, 27, 34, 205)
            },
        );
        let mut play = None;
        let mut replay = None;
        let mut see = None;
        let mut selection = self.epg.selected;
        let mut open_card = None;
        let ctx = ui.ctx().clone();
        ctx.request_repaint_after(Duration::from_secs(15));
        let content = block.shrink(17. * u);
        ui.scope_builder(egui::UiBuilder::new().max_rect(content), |ui| {
            ui.set_clip_rect(content.intersect(ui.clip_rect()));
            ui.spacing_mut().item_spacing = Vec2::splat(6. * u);
            let mut days = BTreeSet::from([0, today]);
            if let Some(item) = channels
                .get(self.desk.cursor)
                .or_else(|| channels.first())
                .and_then(|i| self.catalog.items.get(*i))
            {
                days.extend(archive_days(
                    &Local,
                    now,
                    item,
                    self.epg.rows(self.guide.as_ref(), item),
                ));
            }
            let earliest = calendar_day(
                &Local,
                slot(now),
                days.first().copied().unwrap_or(0).min(-7),
            )
            .unwrap_or(slot(now) - 7 * 86400);
            let latest = calendar_day(&Local, slot(now), 7).unwrap_or(slot(now) + 7 * 86400);
            for &i in channels
                .iter()
                .skip(self.desk.cursor.saturating_sub(6))
                .take(20)
            {
                let rows = self.epg.rows(self.guide.as_ref(), &self.catalog.items[i]);
                for prog in rows[rows.partition_point(|p| p.start < now)..]
                    .iter()
                    .take(64)
                {
                    let d = day(prog.start);
                    if (1..=6).contains(&d) {
                        days.insert(d);
                    }
                }
            }
            if !days.iter().any(|d| *d > 0)
                && (self.guide.is_some() || matches!(self.source, Some(Source::Xtream { .. })))
            {
                days.insert(1);
            }
            ui.horizontal(|ui| {
                ui.set_height(38. * u);
                ui.spacing_mut().button_padding = vec2(12., 6.) * u;
                let reserve = if self.epg.search { 375. } else { 147. };
                let room = (ui.available_width() - reserve * u).max(85. * u);
                ui.allocate_ui(vec2(room, 38. * u), |ui| {
                    egui::ScrollArea::horizontal()
                        .id_salt("guide-dates")
                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                        .max_width(room)
                        .max_height(38. * u)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let old = ui.ctx().data(|data| {
                                    data.get_temp::<(i64, i64)>(ui.id().with("active-day"))
                                });
                                let state = (today, days.first().copied().unwrap_or(0));
                                for d in days {
                                    let date = ui.add(
                                        egui::Button::new(
                                            RichText::new(caption(d)).font(chrome::bold(18. * u)),
                                        )
                                        .corner_radius(22. * u)
                                        .selected(today == d),
                                    );
                                    if d == today && old != Some(state) {
                                        date.scroll_to_me(Some(egui::Align::Center));
                                        ui.ctx().data_mut(|data| {
                                            data.insert_temp(ui.id().with("active-day"), state)
                                        });
                                    }
                                    if date.clicked() {
                                        self.epg.start = day_window(now, d, today, start);
                                        start = self.epg.start.unwrap_or_else(|| slot(now));
                                        selection = None;
                                    }
                                }
                            });
                        });
                });
                if self.epg.search {
                    let response = ui.add(
                        egui::TextEdit::singleline(&mut self.desk.guide_search)
                            .desired_width(200. * u)
                            .hint_text(t("Chaîne ou programme…", "Channel or programme…")),
                    );
                    if response.changed() {
                        self.desk.cursor = 0;
                        self.desk.jump = true;
                        selection = None;
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    for (icon, delta, hint) in [
                        ("›", SPAN, t("Plus tard", "Later")),
                        ("‹", -SPAN, t("Plus tôt", "Earlier")),
                        ("", 0, t("Maintenant", "Now")),
                    ] {
                        let response = ui
                            .add_sized(
                                Vec2::splat(35. * u),
                                egui::Button::new(RichText::new(icon).size(24. * u))
                                    .corner_radius(18. * u),
                            )
                            .on_hover_text(hint);
                        if delta == 0 {
                            let c = response.rect.center();
                            let stroke = Stroke::new(1.7 * u, Color::WHITE);
                            ui.painter().circle_stroke(c, 9. * u, stroke);
                            ui.painter().line_segment([c, c - vec2(0., 6. * u)], stroke);
                            ui.painter().line_segment([c, c - vec2(5. * u, 0.)], stroke);
                        }
                        if response.clicked() {
                            self.epg.start = if delta == 0 {
                                None
                            } else {
                                Some((start + delta).clamp(earliest, latest))
                            };
                            start = self.epg.start.unwrap_or_else(|| slot(now));
                            selection = None;
                        }
                    }
                });
            });
            let query = dock_core::discovery::fold(self.desk.guide_search.trim());
            let mut filtered = Vec::new();
            if !query.is_empty() {
                for &i in channels {
                    let channel = &self.catalog.items[i];
                    let rows = self.epg.rows(self.guide.as_ref(), channel);
                    if dock_core::discovery::fold(&channel.title).contains(&query)
                        || rows
                            .iter()
                            .any(|p| segment(p, start).is_some() && matches(p, &query))
                    {
                        filtered.push(i);
                    }
                }
            }
            let list = if query.is_empty() {
                channels
            } else {
                filtered.as_slice()
            };
            let keyboard = !self.epg.panel_open()
                && !ctx.wants_keyboard_input()
                && (playing || (!self.desk.bar && self.desk.zone == 0 && self.selected.is_none()));
            let instant_live = keyboard && ctx.input(|i| i.key_pressed(Key::Space));
            let (dx, dy, enter) = if keyboard {
                ctx.input(|i| {
                    (
                        i.key_pressed(Key::ArrowRight) as i64
                            - i.key_pressed(Key::ArrowLeft) as i64,
                        i.key_pressed(Key::ArrowDown) as isize
                            - i.key_pressed(Key::ArrowUp) as isize,
                        i.key_pressed(Key::Enter) || i.key_pressed(Key::Space),
                    )
                })
            } else {
                (0, 0, false)
            };
            let row = self
                .desk
                .cursor
                .min(list.len().saturating_sub(1))
                .saturating_add_signed(dy)
                .min(list.len().saturating_sub(1));
            self.desk.cursor = row;
            if let Some(&index) = list.get(row) {
                let item = &self.catalog.items[index];
                let rows = self.epg.rows(self.guide.as_ref(), item);
                let visible = cells(rows, &item.title, &query, start);
                let mut left = selection.and_then(|(old, at)| {
                    if dy != 0 {
                        nearest(&visible, at)
                    } else {
                        (index == old && visible.iter().any(|c| c.1 == at)).then_some(at)
                    }
                });
                if dx != 0 {
                    let (delta, next) = horizontal(&visible, left, dx, now);
                    left = next;
                    if delta != 0 {
                        let page = (start + delta).clamp(earliest, latest);
                        if page != start {
                            start = page;
                            let visible = cells(rows, &item.title, &query, start);
                            self.epg.start = Some(start);
                            left = nearest(&visible, if dx > 0 { start } else { start + SPAN - 1 });
                        }
                    }
                }
                selection = left.map(|time| (index, time));
            } else {
                selection = None;
            }
            let col = (content.width() * 0.16).max(145. * u);
            let x0 = content.left() + col;
            let width = (content.right() - x0).max(1.);
            let (times, _) =
                ui.allocate_exact_size(vec2(content.width(), 36. * u), egui::Sense::hover());
            let p = ui.painter();
            let label = egui::FontId::proportional(19. * u);
            p.text(
                times.left_center(),
                Align2::LEFT_CENTER,
                t("Chaînes", "Channels"),
                label.clone(),
                MUTED,
            );
            for k in 0..4 {
                p.text(
                    egui::pos2(x0 + width * k as f32 / 4., times.center().y),
                    Align2::LEFT_CENTER,
                    clock(start + 1800 * k),
                    label.clone(),
                    MUTED,
                );
            }
            let progress = (now - start) as f32 / SPAN as f32;
            if (0.0..1.0).contains(&progress) {
                let origin = egui::pos2(x0, times.bottom() - 3. * u);
                let at = origin + vec2(width * progress, 0.);
                p.line_segment([origin, at], Stroke::new(2. * u, tint));
                p.circle_filled(at, 3.5 * u, tint);
            }
            ui.separator();
            let rows_height = (ui.available_height() - 94. * u).max(66. * u);
            if list.is_empty() {
                ui.label(t(
                    "Aucun programme trouvé dans ce créneau.",
                    "No programmes found in this time slot.",
                ));
            }
            let mut area = egui::ScrollArea::vertical()
                .id_salt("epg-rows")
                .auto_shrink([false, false])
                .max_height(rows_height);
            if dy != 0 || self.desk.jump {
                area = area
                    .vertical_scroll_offset((row as f32 * 69. * u - rows_height * 0.48).max(0.));
                self.desk.jump = false;
            }
            area.show_rows(ui, 63. * u, list.len(), |ui, range| {
                for n in range {
                    let index = list[n];
                    let it = &self.catalog.items[index];
                    self.epg.request(
                        &ctx,
                        self.source.as_ref(),
                        self.guide.as_ref(),
                        it,
                        &self.catalog.items,
                        &self.desk.person,
                    );
                    let (r, _) = ui.allocate_exact_size(
                        vec2(ui.available_width(), 63. * u),
                        egui::Sense::hover(),
                    );
                    let channel = Rect::from_min_max(r.min, egui::pos2(x0 - 10. * u, r.bottom()));
                    let p = ui.painter_at(channel);
                    let on = n == row;
                    p.rect(
                        channel,
                        9. * u,
                        Color::from_black_alpha(85),
                        Stroke::new(
                            if on && selection.is_none() {
                                3. * u
                            } else {
                                1.
                            },
                            if on && selection.is_none() {
                                focus
                            } else {
                                Color::from_white_alpha(25)
                            },
                        ),
                        StrokeKind::Inside,
                    );
                    let mut pos = channel.left_center() + vec2(10. * u, 0.);
                    if let Some(texture) = self.desk.art.get(&ctx, &it.logo) {
                        let logo =
                            Rect::from_center_size(pos + vec2(23. * u, 0.), vec2(45., 34.) * u);
                        art::paint(&p, logo, texture, false);
                        pos.x += 55. * u;
                    }
                    let mut job = egui::text::LayoutJob::simple(
                        it.title.clone(),
                        chrome::bold(19. * u),
                        Color::WHITE,
                        (channel.right() - pos.x - 6. * u).max(1.),
                    );
                    job.wrap.max_rows = 2;
                    let g = p.layout_job(job);
                    p.galley(pos - vec2(0., g.size().y / 2.), g, Color::WHITE);
                    let response = ui.interact(
                        channel,
                        ui.id().with(("channel", index)),
                        egui::Sense::click(),
                    );
                    if response.clicked() || on && (instant_live || enter && selection.is_none()) {
                        play = Some(index);
                    }
                    if !playing && response.secondary_clicked() {
                        see = Some(index);
                    }
                    let rows = self.epg.rows(self.guide.as_ref(), it);
                    let mut found = false;
                    for (id, left, right) in cells(rows, &it.title, &query, start) {
                        let prog = &rows[id];
                        let a = (left - start) as f32 / SPAN as f32;
                        let b = (right - start) as f32 / SPAN as f32;
                        let cell = Rect::from_min_max(
                            egui::pos2(x0 + a * width, r.top()),
                            egui::pos2(
                                x0 + b * width - (2. * u).min((b - a) * width * 0.2),
                                r.bottom(),
                            ),
                        );
                        if cell.width() <= 0. {
                            continue;
                        }
                        found = true;
                        let current = (left..right).contains(&now);
                        let selected = selection == Some((index, left));
                        let p = ui.painter_at(cell);
                        p.rect(
                            cell,
                            9. * u,
                            if current {
                                Color::from_rgba_premultiplied(13, 35, 44, 75)
                            } else {
                                Color::from_rgba_premultiplied(14, 14, 16, 30)
                            },
                            Stroke::new(
                                if selected { 3. * u } else { 1. },
                                if selected {
                                    focus
                                } else {
                                    Color::from_white_alpha(43)
                                },
                            ),
                            StrokeKind::Inside,
                        );
                        if current {
                            p.rect_filled(
                                Rect::from_min_max(
                                    cell.left_bottom() - vec2(0., 2. * u),
                                    egui::pos2(x0 + progress * width, cell.bottom()),
                                ),
                                0,
                                tint,
                            );
                        }
                        if cell.width() > 74. * u {
                            p.text(
                                cell.left_top() + vec2(11., 6.) * u,
                                Align2::LEFT_TOP,
                                clock(prog.start),
                                egui::FontId::proportional(17. * u),
                                if current { tint } else { MUTED },
                            );
                            let mut job = egui::text::LayoutJob::simple(
                                prog.title.clone(),
                                chrome::bold(20. * u),
                                Color::WHITE,
                                cell.width() - 20. * u,
                            );
                            job.wrap.max_rows = 1;
                            p.galley(
                                cell.left_bottom() + vec2(10., -30.) * u,
                                p.layout_job(job),
                                Color::WHITE,
                            );
                        } else if cell.width() >= 26. * u {
                            // Very short programmes still have a target and a readable card.
                            let mut job = egui::text::LayoutJob::simple(
                                prog.title.clone(),
                                chrome::bold(16. * u),
                                Color::WHITE,
                                cell.width() - 8. * u,
                            );
                            job.wrap.max_rows = 2;
                            let g = p.layout_job(job);
                            p.galley(cell.center() - g.size() * 0.5, g, Color::WHITE);
                        } else if cell.width() >= 6. * u {
                            p.circle_filled(
                                cell.center(),
                                2. * u,
                                if current { tint } else { MUTED },
                            );
                        }
                        let r = ui
                            .interact(cell, ui.id().with((index, left)), egui::Sense::click())
                            .on_hover_ui(|ui| {
                                ui.strong(&prog.title);
                                ui.label(format!("{} – {}", clock(prog.start), clock(prog.end)));
                                if !prog.description.is_empty() {
                                    ui.label(&prog.description);
                                }
                            });
                        if r.clicked()
                            || r.hovered() && ctx.input(|i| i.pointer.delta() != Vec2::ZERO)
                        {
                            self.desk.cursor = n;
                            selection = Some((index, left));
                        }
                        if !panel_was_open && (r.clicked() || (enter && !instant_live && selected))
                        {
                            let card = listing::Listing::new(index, it, prog, left);
                            open_card = Some(card);
                        }
                    }
                    if !found {
                        let message = if self.epg.loading(it)
                            || self.schedule.is_some()
                            || self.epg.waiting(self.source.as_ref(), it, now)
                                && self.epg.rows(self.guide.as_ref(), it).is_empty()
                        {
                            t("Chargement…", "Loading…")
                        } else if self.epg.cache.get(&it.id).is_some_and(|s| s.failed)
                            || self.epg.xml_error
                            || self.epg.refusals > 4
                        {
                            t("Guide indisponible", "Guide unavailable")
                        } else {
                            t("Programme non communiqué", "No listing provided")
                        };
                        ui.painter().text(
                            egui::pos2(x0 + 10. * u, r.center().y),
                            Align2::LEFT_CENTER,
                            message,
                            label.clone(),
                            MUTED,
                        );
                    }
                }
            });
            ui.separator();
            if let Some(&i) = list.get(self.desk.cursor) {
                let item = &self.catalog.items[i];
                let prog = selection
                    .filter(|s| s.0 == i)
                    .and_then(|(_, stamp)| self.epg.current(self.guide.as_ref(), item, stamp))
                    .or_else(|| {
                        self.epg.current(
                            self.guide.as_ref(),
                            item,
                            start.max(now).min(start + SPAN - 1),
                        )
                    });
                ui.horizontal(|ui| {
                    if let Some(p) = prog {
                        if let Some(url) = self
                            .source
                            .as_ref()
                            .and_then(|s| dock_core::replay_url(s, item, p, now))
                        {
                            if ui.button(t("Revoir", "Replay")).clicked() {
                                play = None;
                                replay = Some(Item {
                                    title: p.title.clone(),
                                    url,
                                    kind: Kind::Movie,
                                    id: format!("{}-{}", item.id, p.start),
                                    ..item.clone()
                                });
                            }
                        }
                        if ui.button(t("Direct", "Live")).clicked() {
                            play = Some(i);
                        }
                        ui.label(
                            RichText::new(format!(
                                "{} – {}   {}",
                                clock(p.start),
                                clock(p.end),
                                p.title
                            ))
                            .font(chrome::bold(21. * u)),
                        );
                    } else {
                        ui.label(RichText::new(&item.title).font(chrome::bold(21. * u)));
                    }
                });
                if let Some(p) = prog {
                    ui.add(egui::Label::new(&p.description).truncate());
                } else {
                    ui.label(t("Programme non communiqué", "No listing provided"));
                }
            }
        });
        self.epg.selected = selection;
        if let Some(card) = open_card {
            self.epg.panel = Some(listing::Panel::Detail(card, 0));
        }
        if panel_was_open {
            let (live, catchup) = self.listing_panel(&ctx, playing, u);
            return (live, catchup, None);
        }
        if self.epg.panel_open() {
            ctx.request_repaint();
        }
        (play, replay, see)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn archive_days_obey_requested_channel_and_actual_elapsed_time() {
        let zone = chrono::FixedOffset::east_opt(19800).unwrap();
        let now = zone
            .with_ymd_and_hms(2026, 1, 1, 12, 0, 0)
            .unwrap()
            .timestamp();
        let mut channel = Item::default();
        let rows = [-50, -47, -26, -5].map(|h| Programme {
            start: now + h * 3600,
            end: now + h * 3600 + 600,
            ..Default::default()
        });
        assert!(archive_days(&zone, now, &channel, &rows).is_empty());
        channel.catchup = Some(dock_core::Catchup {
            days: 2,
            ..Default::default()
        });
        assert_eq!(
            archive_days(&zone, now, &channel, &rows),
            BTreeSet::from([-2, -1])
        );
        channel.catchup.as_mut().unwrap().days = 1;
        assert!(archive_days(&zone, now, &channel, &rows).is_empty());
        assert_eq!(day_window(now, 0, -1, now - 48000), None);
    }

    #[test]
    fn short_bulletin_does_not_hide_the_rest_of_a_film() {
        let show = |start, end, title: &str| Programme {
            start,
            end,
            title: title.into(),
            ..Default::default()
        };
        let rows = [
            show(0, 3600, "Film"),
            show(600, 660, "Flash"),
            show(4200, 9300, "Journal"),
        ];
        let cells = cells(&rows, "Télé", "", 100);
        assert_eq!(
            cells,
            [
                (0, 100, 600),
                (1, 600, 660),
                (0, 660, 3600),
                (2, 4200, 7300)
            ]
        );
        assert_eq!(horizontal(&cells, None, 1, 350), (0, Some(100)));
        assert_eq!(horizontal(&cells, Some(100), 1, 350), (0, Some(600)));
        assert_eq!(horizontal(&cells, Some(600), 1, 350), (0, Some(660)));
        assert_eq!(horizontal(&cells, Some(660), -1, 350), (0, Some(600)));
        assert_eq!(horizontal(&cells, Some(100), -1, 350), (0, None));
        assert_eq!(horizontal(&cells, Some(4200), 1, 350), (SPAN, None));
        assert_eq!(nearest(&cells, 3760), Some(4200));
        assert_eq!(nearest(&[], 3760), None);
        assert_eq!(super::cells(&rows, "Télé", "flash", 100), [(1, 600, 660)]);
    }
}
