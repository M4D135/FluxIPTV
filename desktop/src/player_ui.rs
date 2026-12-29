//! Player chrome. The cursor in a filtered list is independent of the
//! channel currently playing, even while the user is still typing.
use super::*;
use egui::{vec2, Align2, FontId, Rect, Sense, Stroke, StrokeKind, ViewportCommand as Cmd};

#[derive(Default)]
pub struct Channels {
    rows: Vec<usize>,
    category: usize,
    groups: Vec<String>,
    search: String,
    cursor: usize,
    scroll: bool,
    built: bool,
}
impl Channels {
    fn refresh(&mut self, group: &[usize], cat: &Catalog, playing: usize) {
        let needle = self.search.trim().to_lowercase();
        let wanted = self.groups.get(self.category).filter(|s| !s.is_empty());
        self.rows = group
            .iter()
            .enumerate()
            .filter_map(|(pos, &id)| {
                let it = cat.items.get(id)?;
                (wanted.is_none_or(|name| name == &it.group)
                    && (needle.is_empty()
                        || shown_number(it, pos).to_string() == needle
                        || it.title.to_lowercase().contains(&needle)
                        || it.group.to_lowercase().contains(&needle)))
                .then_some(pos)
            })
            .collect();
        self.cursor = self
            .rows
            .iter()
            .position(|&i| i == playing)
            .unwrap_or_default();
        self.scroll = true;
    }
    fn next(&mut self, delta: isize) {
        if !self.rows.is_empty() {
            self.cursor =
                (self.cursor as isize + delta).rem_euclid(self.rows.len() as isize) as usize;
            self.scroll = true;
        }
    }
    fn selected(&self, group: &[usize]) -> Option<usize> {
        group.get(*self.rows.get(self.cursor)?).copied()
    }
    fn change(&mut self, step: isize, group: &[usize], cat: &Catalog, playing: usize) {
        self.category =
            (self.category as isize + step).rem_euclid(self.groups.len() as isize) as usize;
        self.refresh(group, cat, playing);
    }
}
pub fn channels(
    ctx: &Context,
    desk: &mut desk::Desk,
    cat: &Catalog,
    lib: &Library,
    delta: isize,
    opened: bool,
) -> Option<usize> {
    let group = &desk.playing_group;
    let c = &mut desk.channels;
    let playing = desk.zap_cursor;
    let en = desk.home.english;
    if !c.built {
        c.groups = vec![String::new()];
        let groups: BTreeSet<_> = group
            .iter()
            .filter_map(|&n| cat.items.get(n))
            .map(|it| it.group.as_str())
            .filter(|s| !s.is_empty())
            .collect();
        c.groups.extend(groups.into_iter().map(str::to_owned));
        c.built = true;
        c.refresh(group, cat, playing);
    }
    if opened {
        c.scroll = true
    }
    if delta != 0 {
        c.next(delta)
    }
    if !ctx.wants_keyboard_input() && !opened {
        let shift = ctx.input(|i| {
            i.key_pressed(Key::ArrowRight) as isize - i.key_pressed(Key::ArrowLeft) as isize
        });
        if shift != 0 {
            c.change(shift, group, cat, playing)
        }
    }
    let mut launch = None;
    let u = chrome::unit(ctx.screen_rect().size());
    let screen = ctx.screen_rect();
    let width = (588. * u).min(screen.width() - 34. * u);
    let margin = (78. * u).min((screen.width() - width) * 0.5);
    let top = 80. * u;
    let drawer = Rect::from_min_size(
        screen.min + vec2(margin, top),
        vec2(width, screen.height() - 2. * top),
    );
    // Keep the search keyboard shortcut without permanently consuming a row of the drawer.
    let key = egui::Id::new("zap-query");
    let requested = ctx.input_mut(|i| {
        i.consume_key(egui::Modifiers::COMMAND, Key::F)
            || i.consume_key(egui::Modifiers::NONE, Key::Slash)
    });
    let search = requested || !c.search.is_empty() || ctx.memory(|m| m.has_focus(key));
    egui::Area::new(egui::Id::new("live-zap"))
        .order(egui::Order::Foreground)
        .fixed_pos(drawer.min)
        .movable(false)
        .show(ctx, |ui| {
            ui.set_min_size(drawer.size());
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let (header, _) = ui.allocate_exact_size(vec2(width, 45. * u), Sense::hover());
            for (x, id, label, step) in [
                (
                    0.,
                    7,
                    if en {
                        "Previous category"
                    } else {
                        "Catégorie précédente"
                    },
                    -1,
                ),
                (
                    width - 95. * u,
                    10,
                    if en {
                        "Next category"
                    } else {
                        "Catégorie suivante"
                    },
                    1,
                ),
                (width - 43. * u, 69, if en { "Close" } else { "Fermer" }, 0),
            ] {
                let r = Rect::from_center_size(
                    header.left_center() + vec2(x + 21.5 * u, 0.),
                    Vec2::splat(43. * u),
                );
                if ui
                    .put(r, |ui: &mut Ui| {
                        chrome::control(&mut desk.art, ui, id, label, r.width(), false)
                    })
                    .clicked()
                {
                    if step == 0 {
                        desk.channel_bar = false
                    } else {
                        c.change(step, group, cat, playing)
                    }
                }
            }
            let title = if c.category > 0 {
                &c.groups[c.category]
            } else if en {
                "All channels"
            } else {
                "Toutes les chaînes"
            };
            let center = header.center() - vec2(26. * u, 0.);
            let p = ui.painter().with_clip_rect(Rect::from_center_size(
                center,
                vec2(width - 158. * u, 52. * u),
            ));
            p.text(
                center - vec2(0., 13. * u),
                Align2::CENTER_CENTER,
                title,
                chrome::bold(23. * u),
                Color::WHITE,
            );
            let one = c.rows.len() == 1;
            let unit = match (en, one) {
                (true, true) => "channel",
                (true, false) => "channels",
                (false, true) => "chaîne",
                _ => "chaînes",
            };
            p.text(
                center + vec2(0., 15. * u),
                Align2::CENTER_CENTER,
                format!("{} {}", c.rows.len(), unit),
                FontId::proportional(19. * u),
                Color::WHITE.gamma_multiply(0.78),
            );
            if ui
                .interact(p.clip_rect(), key.with("header"), Sense::click())
                .on_hover_text(if en {
                    "Search channels (/)"
                } else {
                    "Rechercher une chaîne (/)"
                })
                .clicked()
            {
                ui.memory_mut(|m| m.request_focus(key));
            }
            ui.add_space(23. * u);
            if search {
                let edit = ui.add(
                    egui::TextEdit::singleline(&mut c.search)
                        .id(key)
                        .hint_text(if en {
                            "Search channels"
                        } else {
                            "Rechercher une chaîne"
                        })
                        .desired_width(width - 10.)
                        .font(FontId::proportional(19. * u)),
                );
                if requested {
                    edit.request_focus()
                }
                if edit.changed() {
                    c.refresh(group, cat, playing)
                }
                ui.add_space(8. * u);
            }
            if ctx.input(|i| i.key_pressed(Key::Enter)) && !opened {
                launch = c.selected(group)
            }
            let row = 83.2 * u;
            let pitch = row + 8.1 * u;
            let room = drawer.bottom() - ui.cursor().min.y - 54. * u;
            let shown = ((room / pitch).floor() as usize).max(1);
            // Snap the viewport to whole rows; 10 at the original 1440 × 900.
            let mut list = egui::ScrollArea::vertical()
                .id_salt("channel-list")
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .max_height(shown as f32 * pitch)
                .auto_shrink([false, false]);
            if std::mem::take(&mut c.scroll) {
                let first = c
                    .cursor
                    .saturating_sub(shown / 2)
                    .min(c.rows.len().saturating_sub(shown));
                list = list.vertical_scroll_offset(first as f32 * pitch);
            }
            list.show_rows(ui, pitch, c.rows.len(), |ui, range| {
                for n in range {
                    let pos = c.rows[n];
                    let index = group[pos];
                    let it = &cat.items[index];
                    let (r, response) = ui.allocate_exact_size(vec2(width, pitch), Sense::click());
                    if response.clicked() {
                        launch = Some(index);
                        c.cursor = n;
                    }
                    if response.hovered() && ctx.input(|i| i.pointer.delta() != Vec2::ZERO) {
                        c.cursor = n;
                    }
                    let active = pos == playing;
                    let focused = n == c.cursor;
                    let k = if focused { 1.045 * u } else { u };
                    let face = Rect::from_center_size(r.center(), vec2(width / u - 48.6, 83.2) * k);
                    let p = ui.painter();
                    let ink = Color::from_rgb(0, 218, 250);
                    p.rect(
                        face,
                        20.8 * k,
                        if focused {
                            ink.gamma_multiply(0.26)
                        } else {
                            Color::from_black_alpha(71)
                        },
                        if focused {
                            Stroke::new(3.8 * u, chrome::selection(desk.home.selection))
                        } else {
                            Stroke::new(0.8, Color::WHITE.gamma_multiply(0.10))
                        },
                        StrokeKind::Inside,
                    );
                    let logo = Rect::from_center_size(
                        face.left_center() + vec2(45.5 * k, 0.),
                        Vec2::splat(59.8 * k),
                    );
                    p.rect_filled(logo, 14. * k, Color::WHITE.gamma_multiply(0.09));
                    if let Some(t) = desk.art.get(ctx, &it.logo) {
                        art::paint(p, logo.shrink(6.5 * k), t, false)
                    }
                    let right = face.right_center() - vec2(15.6 * k, 0.);
                    let number = p.text(
                        right,
                        Align2::RIGHT_CENTER,
                        shown_number(it, pos).to_string(),
                        chrome::bold(18. * k),
                        Color::WHITE.gamma_multiply(if focused { 0.9 } else { 0.68 }),
                    );
                    let mut edge = number.left() - 16. * k;
                    if active {
                        let spot = egui::pos2(edge - 15. * k, face.center().y);
                        p.circle_filled(spot, 15. * k, Color::from_black_alpha(140));
                        p.add(egui::Shape::convex_polygon(
                            [(-4., -7.), (8., 0.), (-4., 7.)]
                                .map(|(x, y)| spot + vec2(x, y) * k)
                                .to_vec(),
                            ink,
                            Stroke::NONE,
                        ));
                        edge -= 43. * k;
                    }
                    if lib.favorites.contains(&it.id) {
                        edge = p
                            .text(
                                egui::pos2(edge, face.center().y),
                                Align2::RIGHT_CENTER,
                                "★",
                                chrome::bold(17. * k),
                                Color::GOLD,
                            )
                            .left()
                            - 10. * k;
                    }
                    if let Some(replay) = &it.catchup {
                        edge = p
                            .text(
                                egui::pos2(edge, face.center().y),
                                Align2::RIGHT_CENTER,
                                format!("↺ {}{}", replay.days, if en { "d" } else { "j" }),
                                chrome::bold(16. * k),
                                Color::WHITE,
                            )
                            .left()
                            - 10. * k;
                    }
                    let left = face.left() + 91. * k;
                    let label = p.with_clip_rect(
                        p.clip_rect()
                            .intersect(Rect::from_x_y_ranges(left..=edge, face.y_range())),
                    );
                    let font = chrome::bold(22.1 * k);
                    let w = label
                        .layout_no_wrap(it.title.clone(), font, Color::WHITE)
                        .size()
                        .x
                        .max(1.);
                    label.text(
                        egui::pos2(left, face.center().y - 12. * k),
                        Align2::LEFT_CENTER,
                        &it.title,
                        chrome::bold(22.1 * k * ((edge - left) / w).clamp(0.78, 1.)),
                        Color::WHITE,
                    );
                    label.text(
                        egui::pos2(left, face.center().y + 14. * k),
                        Align2::LEFT_CENTER,
                        &it.group,
                        FontId::proportional(18. * k),
                        Color::WHITE.gamma_multiply(0.72),
                    );
                }
            });
            if c.rows.is_empty() {
                ui.painter().text(
                    drawer.center(),
                    Align2::CENTER_CENTER,
                    if en {
                        "No channel found"
                    } else {
                        "Aucune chaîne trouvée"
                    },
                    FontId::proportional(20. * u),
                    Color::WHITE,
                );
            }
            ui.painter().text(
                drawer.center_bottom(),
                Align2::CENTER_CENTER,
                if en {
                    "↑ ↓ choose  ·  Enter play  ·  ← → category  ·  Esc close"
                } else {
                    "↑ ↓ choisir  ·  Entrée regarder  ·  ← → catégorie  ·  Échap fermer"
                },
                FontId::proportional(18. * u),
                Color::WHITE.gamma_multiply(0.60),
            );
        });
    launch
}

pub struct Window {
    size: Vec2,
    origin: Option<egui::Pos2>,
    full: bool,
    maximized: bool,
}
impl Window {
    pub fn restore(self, ctx: &Context) -> bool {
        ctx.send_viewport_cmd(Cmd::WindowLevel(egui::WindowLevel::Normal));
        ctx.send_viewport_cmd(Cmd::MinInnerSize(vec2(720., 510.)));
        ctx.send_viewport_cmd(Cmd::InnerSize(self.size));
        if let Some(pos) = self.origin {
            ctx.send_viewport_cmd(Cmd::OuterPosition(pos));
        }
        if self.maximized {
            ctx.send_viewport_cmd(Cmd::Maximized(true))
        }
        if self.full {
            ctx.send_viewport_cmd(Cmd::Fullscreen(true))
        }
        self.full
    }
    pub fn shrink(ctx: &Context, full: bool) -> Self {
        let window = ctx.input(|i| Self {
            size: i
                .viewport()
                .inner_rect
                .map_or(i.screen_rect().size(), |r| r.size()),
            origin: i.viewport().outer_rect.map(|r| r.min),
            full,
            maximized: i.viewport().maximized.unwrap_or(false),
        });
        if full {
            ctx.send_viewport_cmd(Cmd::Fullscreen(false));
        }
        if window.maximized {
            ctx.send_viewport_cmd(Cmd::Maximized(false))
        }
        ctx.send_viewport_cmd(Cmd::WindowLevel(egui::WindowLevel::AlwaysOnTop));
        ctx.send_viewport_cmd(Cmd::MinInnerSize(vec2(360., 203.)));
        ctx.send_viewport_cmd(Cmd::InnerSize(vec2(544., 306.)));
        window
    }
}

// VLC appends the detected language in brackets even when a track has its own title.
fn track_title(name: &str) -> &str {
    name.rsplit_once(" - [")
        .filter(|(title, lang)| !title.is_empty() && lang.ends_with(']'))
        .map_or(name, |(title, _)| title)
}

pub fn tracks(ctx: &Context, s: &mut Session, desk: &mut desk::Desk) {
    let screen = ctx.screen_rect();
    let u = chrome::unit(screen.size());
    let en = desk.home.english;
    let mut lists = [s.player.tracks(false), s.player.tracks(true)];
    lists[0].retain(|(id, _, _)| *id >= 0);
    if !lists[1].iter().any(|(id, _, _)| *id >= 0) {
        lists[1].clear();
    }
    let width = (896. * u).min(screen.width() - 32. * u);
    let column = (width - 19. * u) * 0.5;
    let shown = lists.iter().map(Vec::len).max().unwrap_or(0).clamp(1, 5);
    let pitch = 63.45 * u;
    let height = (95. + shown as f32 * 63.45) * u;
    let panel = Rect::from_min_size(
        screen.center_bottom() - vec2(width * 0.5, height + 78. * u),
        vec2(width, height),
    );
    let key = egui::Id::new("tracks-focus");
    let mut focus = ctx.data_mut(|d| d.get_temp::<(usize, usize)>(key));
    let (dx, dy, enter) = ctx.input(|i| {
        (
            i.key_pressed(Key::ArrowRight) as isize - i.key_pressed(Key::ArrowLeft) as isize,
            i.key_pressed(Key::ArrowDown) as isize - i.key_pressed(Key::ArrowUp) as isize,
            i.key_pressed(Key::Enter) || i.key_pressed(Key::Space),
        )
    });
    let moved = dx != 0 || dy != 0;
    let active = if lists[0].is_empty() { 1 } else { 0 };
    let (mut side, mut row) = focus.unwrap_or((
        active,
        if lists[active].is_empty() {
            0
        } else {
            lists[active].iter().position(|v| v.2).unwrap_or(0) + 1
        },
    ));
    if moved || enter {
        if dx != 0 && row > 0 && !lists[1 - side].is_empty() {
            side = 1 - side;
        }
        row = row.saturating_add_signed(dy).min(lists[side].len());
        focus = Some((side, row));
        ctx.data_mut(|d| d.insert_temp(key, (side, row)));
        if enter && row == 0 {
            desk.flyout = 0;
        }
    }
    egui::Area::new(egui::Id::new("player-tracks"))
        .order(egui::Order::Foreground)
        .fixed_pos(panel.min)
        .movable(false)
        .show(ctx, |ui| {
            ui.set_min_size(panel.size());
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let (head, _) = ui.allocate_exact_size(vec2(width, 46. * u), Sense::hover());
            if let Some(tex) = desk.art.symbol(ctx, 90) {
                art::paint(
                    ui.painter(),
                    Rect::from_center_size(
                        head.left_center() + vec2(15. * u, 0.),
                        Vec2::splat(26. * u),
                    ),
                    tex,
                    false,
                );
            }
            ui.painter().text(
                head.left_center() + vec2(43. * u, 0.),
                Align2::LEFT_CENTER,
                if en {
                    "Audio and subtitles"
                } else {
                    "Audio et sous-titres"
                },
                chrome::bold(23. * u),
                Color::WHITE,
            );
            let close = Rect::from_center_size(
                head.right_center() - vec2(23. * u, 0.),
                Vec2::splat(46. * u),
            );
            if ui
                .put(close, |ui: &mut Ui| {
                    chrome::control(
                        &mut desk.art,
                        ui,
                        69,
                        if en { "Close" } else { "Fermer" },
                        46. * u,
                        false,
                    )
                })
                .clicked()
            {
                desk.flyout = 0;
            }
            if focus.is_some() && row == 0 {
                ui.painter().circle_stroke(
                    close.center(),
                    close.width() * 0.5,
                    Stroke::new(3. * u, chrome::selection(desk.home.selection)),
                );
            }
            for (n, list) in lists.iter().enumerate() {
                let sub = n == 1;
                let origin = panel.min + vec2(n as f32 * (column + 19. * u), 0.);
                let mut job = egui::text::LayoutJob::simple_singleline(
                    if !sub {
                        "AUDIO"
                    } else if en {
                        "SUBTITLES"
                    } else {
                        "SOUS-TITRES"
                    }
                    .into(),
                    chrome::bold(16.5 * u),
                    Color::WHITE.gamma_multiply(0.55),
                );
                job.sections[0].format.extra_letter_spacing = 1.6;
                let title = ui.painter().layout_job(job);
                ui.painter()
                    .galley(origin + vec2(0., 62. * u), title, Color::WHITE);
                let r = Rect::from_min_size(
                    origin + vec2(0., 95. * u),
                    vec2(column, pitch * shown as f32),
                );
                if list.is_empty() {
                    let msg = match (sub, en) {
                        (true, false) => "Ce flux n’annonce aucun sous-titre.",
                        (false, false) => "Ce flux n’annonce pas ses pistes audio.",
                        (true, true) => "This stream has no subtitles.",
                        _ => "This stream has no audio tracks.",
                    };
                    ui.painter().text(
                        r.left_top() + vec2(0., pitch * 0.5),
                        Align2::LEFT_CENTER,
                        msg,
                        FontId::proportional(19. * u),
                        Color::LIGHT_GRAY,
                    );
                    continue;
                }
                let mut col = ui.new_child(egui::UiBuilder::new().id_salt(n).max_rect(r));
                let mut scroll = egui::ScrollArea::vertical()
                    .max_height(r.height())
                    .id_salt("tracks");
                if moved && n == side && row > 0 {
                    scroll =
                        scroll.vertical_scroll_offset(row.saturating_sub(shown) as f32 * pitch);
                }
                scroll.show_rows(&mut col, pitch, list.len(), |ui, range| {
                    for idx in range {
                        let (id, name, on) = &list[idx];
                        let title = if *id < 0 {
                            if en {
                                "Off"
                            } else {
                                "Désactivés"
                            }
                        } else {
                            track_title(name)
                        };
                        let (rect, response) = ui
                            .allocate_exact_size(vec2(ui.available_width(), pitch), Sense::click());
                        let focused = focus == Some((n, idx + 1));
                        let lit = focused || response.hovered();
                        let face = rect.shrink2(vec2(0., 3.375 * u));
                        let p = ui.painter();
                        p.rect(
                            face,
                            16.2 * u,
                            Color::WHITE.gamma_multiply(if *on { 0.14 } else { 0.06 }),
                            if lit {
                                Stroke::new(3. * u, chrome::selection(desk.home.selection))
                            } else {
                                Stroke::new(1., Color::WHITE.gamma_multiply(0.18))
                            },
                            StrokeKind::Inside,
                        );
                        let pt = face.left_center() + vec2(29. * u, 0.);
                        if *on {
                            p.circle_filled(pt, 11. * u, Color::from_rgb(0, 218, 250));
                            p.add(egui::Shape::line(
                                [(-5., -1.), (-1., 4.), (5., -5.)]
                                    .map(|(x, y)| pt + vec2(x, y) * u)
                                    .to_vec(),
                                Stroke::new(2.2 * u, INK),
                            ));
                        } else {
                            p.circle_stroke(
                                pt,
                                10.5 * u,
                                Stroke::new(1.7 * u, Color::WHITE.gamma_multiply(0.7)),
                            );
                        }
                        p.with_clip_rect(p.clip_rect().intersect(face)).text(
                            face.left_center() + vec2(57. * u, 0.),
                            Align2::LEFT_CENTER,
                            title,
                            if *on {
                                chrome::bold(22.5 * u)
                            } else {
                                FontId::proportional(22.5 * u)
                            },
                            Color::WHITE,
                        );
                        if response.on_hover_text(title).clicked() || (focused && enter) {
                            let sound = lists[0].iter().find(|t| t.2).map_or("", |t| t.1.as_str());
                            desk.changed |= s.choose_track(&mut desk.person, sub, *id, name, sound);
                        }
                    }
                });
            }
        });
}

#[cfg(test)]
#[test]
fn language_names_keep_the_original_title() {
    assert_eq!(
        track_title("Anglais (version originale) - [English]"),
        "Anglais (version originale)"
    );
    assert_eq!(
        track_title("Français (malentendants)"),
        "Français (malentendants)"
    );
    assert_eq!(
        track_title("Piste - [VO] commentaire"),
        "Piste - [VO] commentaire"
    );
}

pub fn title_line(s: &Session, info: Option<&MovieInfo>, channel: usize) -> String {
    let it = &s.item;
    if s.live() {
        let n = format!("N° {}", shown_number(&s.item, channel));
        return if it.group.is_empty() {
            n
        } else {
            format!("{n}  ·  {}", it.group)
        };
    }
    if let Some(n) = it
        .id
        .strip_prefix("demo-movie-")
        .and_then(|v| v.parse::<usize>().ok())
    {
        return format!(
            "{}  ·  1 h 48  ·  Aventure · Drame",
            if n % 4 == 1 { "1994" } else { "2011" }
        );
    }
    let duration = time(s.duration);
    let catalog_year = catalog_ui::release_year(it).map(|v| v.to_string());
    let year = info
        .and_then(|m| {
            m.release_date
                .split(|ch: char| !ch.is_ascii_digit())
                .find(|s| s.len() == 4)
        })
        .or(catalog_year.as_deref())
        .unwrap_or_default();
    let length = info
        .map(|m| m.duration.trim())
        .filter(|v| !v.is_empty())
        .unwrap_or(if s.duration > 0 { &duration } else { "" });
    let genre = info
        .map(|m| m.genre.trim())
        .filter(|v| !v.is_empty())
        .unwrap_or(&it.group);
    [year, length, genre]
        .into_iter()
        .filter(|v| !v.is_empty() && *v != "0")
        .collect::<Vec<_>>()
        .join("  ·  ")
}

fn seek_at(fraction: f32, start: u64, end: u64) -> u64 {
    start
        .saturating_add(
            ((fraction.clamp(0., 1.) as f64) * (end.saturating_sub(start) as f64)).round() as u64,
        )
        .min(end)
}

pub fn timeline(ui: &mut Ui, s: &mut Session, volume: u32, u: f32, en: bool) {
    let live = s.window();
    let (a, b, _) = match live {
        Some(range) => range,
        None if !s.live() && s.player.seekable() => (0, s.duration, 0),
        _ => return,
    };
    if b <= a {
        return;
    }
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30. * u), Sense::hover());
    let pos = s.dragging.unwrap_or(s.position).clamp(a, b);
    let left = if live.is_some() {
        format!("−{}", time(b - a))
    } else {
        time(pos)
    };
    let right = if live.is_some() {
        let text = if en { "Live" } else { "Direct" };
        if b - pos > 2000 {
            format!("−{} · {text}", time(b - pos))
        } else {
            text.into()
        }
    } else {
        time(b)
    };
    let p = ui.painter();
    let l = p.text(
        rect.left_center(),
        Align2::LEFT_CENTER,
        left,
        FontId::proportional(19. * u),
        Color::WHITE,
    );
    let r = p.text(
        rect.right_center(),
        Align2::RIGHT_CENTER,
        right,
        FontId::proportional(19. * u),
        Color::WHITE,
    );
    let bar = Rect::from_min_max(
        l.right_center() + vec2(16. * u, -4. * u),
        r.left_center() - vec2(16. * u, -4. * u),
    );
    if bar.width() < 1. {
        return;
    }
    let thumb = bar.left() + bar.width() * ((pos - a) as f32 / (b - a) as f32);
    p.rect_filled(bar, 4. * u, Color::WHITE.gamma_multiply(0.20));
    p.rect_filled(
        Rect::from_min_max(bar.min, egui::pos2(thumb, bar.bottom())),
        4. * u,
        Color::WHITE.gamma_multiply(0.38),
    );
    p.rect_filled(
        Rect::from_center_size(egui::pos2(thumb, bar.center().y), vec2(26., 20.) * u),
        10. * u,
        Color::WHITE,
    );
    let response = ui
        .interact(
            bar.expand(12. * u),
            ui.id().with("seek"),
            Sense::click_and_drag(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let at = response
        .interact_pointer_pos()
        .map(|pt| seek_at((pt.x - bar.left()) / bar.width(), a, b));
    if response.dragged() {
        s.dragging = at;
        if let Some(at) = at {
            let label = time(at);
            let area =
                Rect::from_center_size(egui::pos2(thumb, bar.top() - 26. * u), vec2(132., 34.) * u);
            p.rect_filled(area, 12. * u, Color::from_black_alpha(180));
            p.text(
                area.center(),
                Align2::CENTER_CENTER,
                label,
                chrome::bold(20. * u),
                Color::WHITE,
            );
        }
    }
    let go_live = live.is_some()
        && ui
            .interact(r, ui.id().with("live"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked();
    if response.drag_stopped() || response.clicked() || go_live {
        let at = if go_live {
            b
        } else {
            at.or(s.dragging).unwrap_or(pos)
        };
        s.dragging = None;
        if live.is_some() {
            s.tune(ui.ctx(), at, volume)
        } else {
            s.jump(at)
        }
    }
}

pub fn programmes(
    ctx: &Context,
    desk: &mut desk::Desk,
    cat: &Catalog,
    guide: Option<&Guide>,
    epg: &mut epg::Schedules,
    source: Option<&Source>,
) {
    let en = desk.home.english;
    let now = now() as i64;
    let width = (ctx.screen_rect().width() * 0.8).min(980.);
    let height = ctx.screen_rect().height() * 0.62;
    let title = if en {
        "Channel schedule"
    } else {
        "Programmes de la chaîne"
    };
    egui::Window::new(title)
        .id(egui::Id::new("programmes"))
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            ui.set_width(width);
            let unavailable = if en {
                "No programme available"
            } else {
                "Aucun programme disponible"
            };
            if let Some(item) = desk
                .playing_group
                .get(desk.zap_cursor)
                .and_then(|i| cat.items.get(*i))
            {
                epg.request(ctx, source, guide, item, &cat.items, &desk.person);
                let schedule = epg.rows(guide, item);
                let upcoming = &schedule[schedule.partition_point(|p| p.end <= now)..];
                if upcoming.is_empty() {
                    ui.label(unavailable);
                }
                egui::ScrollArea::vertical()
                    .max_height(height)
                    .show(ui, |ui| {
                        for p in upcoming {
                            ui.strong(format!(
                                "{} — {}    {}",
                                stamp(p.start),
                                stamp(p.end),
                                p.title
                            ));
                            if !p.description.is_empty() {
                                ui.label(&p.description);
                            }
                            ui.separator();
                        }
                    });
            }
            if ui.button(if en { "Close" } else { "Fermer" }).clicked() {
                desk.flyout = 0;
            }
        });
}

#[cfg(test)]
#[test]
fn timeline_respects_live_window_and_drag_limits() {
    assert_eq!(seek_at(-0.2, 2000, 11000), 2000);
    assert_eq!(seek_at(0.5, 2000, 11000), 6500);
    assert_eq!(seek_at(1.1, 2000, 11000), 11000);
}

pub fn transport_size(keys: &[usize], u: f32, screen: f32) -> (f32, f32) {
    let pitch = keys
        .iter()
        .map(|&id| if id == 0 { 28. } else { 108. })
        .sum::<f32>();
    let fit = u.min((screen - 28.) / pitch);
    (pitch * fit, fit)
}

pub fn next_action(keys: &[usize], current: usize, step: isize) -> Option<usize> {
    let pair = |id| match id {
        11 | 12 => 12,
        5 | 35 => 35,
        14 | 93 => 14,
        _ => id,
    };
    let mut at = keys
        .iter()
        .position(|&id| pair(id) == pair(current))
        .or_else(|| keys.iter().position(|&id| matches!(id, 11 | 12)))?;
    for _ in 0..keys.len() {
        at = (at as isize + step).rem_euclid(keys.len() as isize) as usize;
        if keys[at] != 0 {
            return Some(keys[at]);
        }
    }
    None
}

pub fn transport(
    ui: &mut Ui,
    desk: &mut desk::Desk,
    keys: &[usize],
    k: f32,
    live: bool,
    seek_seconds: u32,
) -> Option<usize> {
    let en = desk.home.english;
    let art = &mut desk.art;
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 78.3 * k), Sense::hover());
    let mut x = row.left();
    let mut chosen = None;
    for &id in keys {
        if id == 0 {
            let center = egui::pos2(x + 14. * k, row.center().y - 12. * k);
            ui.painter().rect_filled(
                Rect::from_center_size(center, vec2(1., 54. * k)),
                0,
                Color::WHITE.gamma_multiply(0.16),
            );
            x += 28. * k;
            continue;
        }
        let (fr, english) = match id {
            9 if !live => ("Épisodes (E)", "Episodes (E)"),
            9 => ("Liste des chaînes", "Channels"),
            91 => ("Guide TV", "TV guide"),
            38 if live => ("Chaîne précédente", "Previous channel"),
            38 => ("Épisode précédent", "Previous episode"),
            37 if live => ("Chaîne suivante", "Next channel"),
            37 => ("Épisode suivant", "Next episode"),
            31 => ("Reculer de 15 secondes", "Back 15 seconds"),
            32 => ("Avancer de 15 secondes", "Forward 15 seconds"),
            27 => ("Revenir au direct", "Return to live"),
            11 => ("Lecture", "Play"),
            12 => ("Pause", "Pause"),
            5 | 35 => ("Favoris", "Favorites"),
            33 => ("Audio et sous-titres", "Audio and subtitles"),
            92 => ("Réglages du lecteur", "Player settings"),
            93 => ("Rétablir le son", "Unmute"),
            _ => ("Couper le son", "Mute"),
        };
        let size = if matches!(id, 11 | 12) {
            78.3 * k
        } else {
            64.8 * k
        };
        let center = egui::pos2(x + 54. * k, row.center().y);
        let r = Rect::from_center_size(center, Vec2::splat(size));
        let response = ui.put(r, |ui: &mut Ui| {
            let label = if en { english } else { fr };
            if matches!(id, 31 | 32) && seek_seconds != 15 {
                let label = label.replace("15", &seek_seconds.to_string());
                let sign = if id == 31 { "−" } else { "+" };
                ui.add_sized(
                    Vec2::splat(size),
                    egui::Button::new(format!("{sign}{seek_seconds}")).corner_radius(size * 0.5),
                )
                .on_hover_text(label)
            } else {
                chrome::control(art, ui, id, label, size, id == 5)
            }
        });
        if desk.transport_focus == Some(id) {
            ui.painter().circle_stroke(
                center,
                size * 0.52,
                egui::Stroke::new(3. * k, Color::from_rgb(255, 73, 55)),
            );
        }
        if response.clicked() {
            chosen = Some(id)
        }
        x += 108. * k;
    }
    chosen
}

#[test]
fn transport_keys_match_group_widths_and_stay_in_view() {
    let film = [31, 12, 32, 0, 35, 33, 92, 14];
    let direct = [9, 91, 0, 38, 12, 37, 0, 35, 33, 92, 14];
    let delayed = [9, 91, 0, 38, 31, 12, 27, 37, 0, 35, 33, 92, 14];
    for keys in [&film[..], &direct[..], &delayed[..]] {
        for width in [360., 720., 1440., 1920.] {
            let u = chrome::unit(vec2(width, width * 0.625));
            let (w, k) = transport_size(keys, u, width);
            assert!(w <= width - 27.99);
            assert!(k > 0. && k <= u);
        }
    }
    assert_eq!(transport_size(&film, 1., 1920.).0, 784.);
    assert_eq!(transport_size(&direct, 1., 1920.).0, 1028.);
}

#[test]
fn channel_drawer_filters_only_on_request_and_accepts_enter() {
    let ctx = Context::default();
    let mut dock = Dock::default();
    for i in 0..24 {
        dock.catalog.items.push(Item {
            id: i.to_string(),
            title: format!("Station {i}"),
            ..Default::default()
        });
        dock.desk.playing_group.push(i);
    }
    let mut frame = |delta, pressed: Option<Key>| {
        let mut raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1440., 900.))),
            ..Default::default()
        };
        if let Some(key) = pressed {
            raw.events.push(egui::Event::Key {
                key,
                physical_key: Some(key),
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            });
        }
        let mut chosen = None;
        let output = ctx.run(raw, |ctx| {
            chosen = channels(ctx, &mut dock.desk, &dock.catalog, &dock.lib, delta, false);
        });
        (chosen, output)
    };
    frame(0, None);
    let (_, out) = frame(1, None);
    let mut titles = Vec::new();
    for shape in &out.shapes {
        if let egui::Shape::Text(t) = &shape.shape {
            let label = t.galley.text();
            assert_ne!(label, "Rechercher une chaîne");
            if label.starts_with("Station ")
                && shape.clip_rect.contains(t.pos + t.galley.size() * 0.5)
            {
                titles.push(label);
            }
        }
    }
    assert_eq!(titles.len(), 10);
    assert_eq!(frame(0, Some(Key::Enter)).0, Some(1));
}

fn shown_number(it: &Item, pos: usize) -> usize {
    it.channel_number.map_or(pos + 1, |n| n as usize)
}

#[derive(Default)]
pub struct Dial {
    digits: String,
    deadline: Option<Instant>,
}

impl Dial {
    // Resolve only within the playing, already permission-filtered list.
    // Prefer a real provider number to a positional fallback with the same label.
    fn resolve(&mut self, group: &[usize], cat: &Catalog) -> Option<usize> {
        self.deadline = None;
        let number = std::mem::take(&mut self.digits).parse::<u32>().ok()?;
        group
            .iter()
            .copied()
            .find(|&i| {
                cat.items
                    .get(i)
                    .is_some_and(|it| it.channel_number == Some(number))
            })
            .or_else(|| {
                let &id = group.get(number.checked_sub(1)? as usize)?;
                cat.items.get(id)?.channel_number.is_none().then_some(id)
            })
    }

    pub fn input(&mut self, ctx: &Context, group: &[usize], cat: &Catalog) -> Option<usize> {
        let now = Instant::now();
        ctx.input_mut(|input| {
            for event in &input.events {
                if let egui::Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    modifiers,
                    ..
                } = event
                {
                    if modifiers.command || modifiers.alt || modifiers.ctrl {
                        continue;
                    }
                    if let Some(ch) = key
                        .name()
                        .chars()
                        .next()
                        .filter(|c| c.is_ascii_digit() && key.name().len() == 1)
                    {
                        if self.digits.len() == 5 {
                            self.digits.clear();
                        }
                        self.digits.push(ch);
                        self.deadline = Some(now + Duration::from_millis(1200));
                    }
                }
            }
            if self.deadline.is_some() {
                if input.consume_key(egui::Modifiers::NONE, Key::Escape) {
                    *self = Self::default();
                } else if input.consume_key(egui::Modifiers::NONE, Key::Enter) {
                    self.deadline = Some(now);
                } else if input.consume_key(egui::Modifiers::NONE, Key::Backspace) {
                    self.digits.pop();
                    if self.digits.is_empty() {
                        self.deadline = None;
                    }
                }
            }
        });
        let until = self.deadline?;
        if now >= until {
            return self.resolve(group, cat);
        }
        ctx.request_repaint_after(until - now);
        egui::Area::new(egui::Id::new("live-channel-number"))
            .anchor(Align2::RIGHT_TOP, vec2(-32., 30.))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.label(RichText::new(&self.digits).size(32.).monospace().strong());
                });
            });
        None
    }
}

#[cfg(test)]
#[path = "../tests/unit/player_ui.rs"]
mod tests;

/// Compact status on a channel change. The full controls are still available
/// immediately on input. Long programme names never displace the clock.
pub fn channel_banner(
    ctx: &Context,
    desk: &mut desk::Desk,
    item: &Item,
    programme: Option<&Programme>,
) {
    let screen = ctx.screen_rect();
    let k = chrome::unit(screen.size()).min(screen.width() / 980.);
    let p = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("channel-banner"),
    ));
    let origin = screen.center_bottom() - vec2(458., 142.) * k;
    let at = |x, y| origin + vec2(x, y) * k;
    let line = |size: f32, weight| type_line::Line {
        size: size * k,
        weight,
        tracking: 0.,
    };
    let white = Color::WHITE;
    line(62., 0.62).paint(
        &p,
        at(80., 0.),
        Align2::RIGHT_CENTER,
        &(desk.zap_cursor + 1).to_string(),
        Color::from_rgb(73, 222, 244),
        105. * k,
    );
    if let Some(pic) = desk.art.get(ctx, &item.logo) {
        art::paint(
            &p,
            Rect::from_center_size(at(146., 0.), vec2(95., 69.) * k),
            pic,
            false,
        );
    }
    line(33., 0.55).paint(
        &p,
        at(214., -18.),
        Align2::LEFT_CENTER,
        &item.title,
        white,
        540. * k,
    );
    let subtitle = programme.map_or(item.group.as_str(), |v| v.title.as_str());
    line(20., 0.1).paint(
        &p,
        at(214., 22.),
        Align2::LEFT_CENTER,
        subtitle,
        white,
        540. * k,
    );
    let clock = if desk.preview_path.is_some() {
        "08:42".into()
    } else {
        chrono::Local::now().format("%H:%M").to_string()
    };
    line(32., 0.45).paint(
        &p,
        at(916., -18.),
        Align2::RIGHT_CENTER,
        &clock,
        white,
        144. * k,
    );
    line(17., 0.25).paint(
        &p,
        at(916., 22.),
        Align2::RIGHT_CENTER,
        if desk.home.english { "LIVE" } else { "DIRECT" },
        white,
        144. * k,
    );
}
