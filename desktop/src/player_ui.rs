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
    let width = (555. * u).min(ctx.screen_rect().width() - 60.);
    let height = ctx.screen_rect().height() * 0.88;
    let ink = Color::from_rgb(89, 224, 237);
    egui::Area::new(egui::Id::new("live-zap"))
        .order(egui::Order::Foreground)
        .anchor(Align2::LEFT_CENTER, [65. * u, 0.])
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(Color::from_black_alpha(173))
                .inner_margin((16. * u) as i8)
                .corner_radius(22. * u)
                .show(ui, |ui| {
                    ui.set_width(width);
                    ui.horizontal(|ui| {
                        if chrome::action(&mut desk.art, ui, 7, "‹", 44. * u, false) {
                            c.change(-1, group, cat, playing)
                        }
                        let title = if c.category > 0 {
                            c.groups[c.category].as_str()
                        } else if en {
                            "All channels"
                        } else {
                            "Toutes les chaînes"
                        };
                        ui.vertical(|ui| {
                            ui.set_width((width - 145. * u - 30.).max(60.));
                            ui.add(
                                egui::Label::new(
                                    RichText::new(title)
                                        .font(chrome::bold(25. * u))
                                        .color(Color::WHITE),
                                )
                                .truncate(),
                            );
                            ui.label(format!(
                                "{} {}",
                                c.rows.len(),
                                if en { "channels" } else { "chaînes" }
                            ));
                        });
                        if chrome::action(&mut desk.art, ui, 10, "›", 44. * u, false) {
                            c.change(1, group, cat, playing)
                        }
                        if chrome::action(
                            &mut desk.art,
                            ui,
                            69,
                            if en { "Close" } else { "Fermer" },
                            44. * u,
                            false,
                        ) {
                            desk.channel_bar = false
                        }
                    });
                    let search = ui.add(
                        egui::TextEdit::singleline(&mut c.search)
                            .hint_text(if en {
                                "Search channels"
                            } else {
                                "Rechercher une chaîne"
                            })
                            .desired_width(width),
                    );
                    if search.changed() {
                        c.refresh(group, cat, playing)
                    }
                    if ctx.input(|i| i.key_pressed(Key::Enter))
                        && !opened
                        && !search.has_focus()
                        && !search.lost_focus()
                    {
                        launch = c.selected(group);
                    }
                    if search.lost_focus() && ctx.input(|i| i.key_pressed(Key::Enter)) {
                        launch = c.selected(group)
                    }
                    ui.add_space(5. * u);
                    let row = 82. * u;
                    let mut list = egui::ScrollArea::vertical()
                        .id_salt("channel-list")
                        .max_height((height - 153. * u).max(row));
                    if std::mem::take(&mut c.scroll) {
                        list = list.vertical_scroll_offset(
                            (c.cursor as f32 * (row + ui.spacing().item_spacing.y) - height * 0.36)
                                .max(0.),
                        );
                    }
                    list.show_rows(ui, row, c.rows.len(), |ui, range| {
                        for n in range {
                            let pos = c.rows[n];
                            let index = group[pos];
                            let it = &cat.items[index];
                            let (r, response) = ui.allocate_exact_size(
                                vec2(ui.available_width(), row),
                                Sense::click(),
                            );
                            if response.clicked() {
                                launch = Some(index);
                                c.cursor = n;
                            }
                            let active = pos == playing;
                            let focused = n == c.cursor || response.hovered();
                            let p = ui.painter();
                            let face = r.shrink(2. * u);
                            p.rect(
                                face,
                                16. * u,
                                if active {
                                    Color::from_rgba_unmultiplied(15, 124, 138, 150)
                                } else {
                                    Color::from_white_alpha(if focused { 24 } else { 6 })
                                },
                                Stroke::new(
                                    if focused { 4. * u } else { 1. },
                                    if focused {
                                        Color::from_rgb(255, 57, 72)
                                    } else {
                                        Color::from_white_alpha(26)
                                    },
                                ),
                                StrokeKind::Inside,
                            );
                            let logo = Rect::from_center_size(
                                face.left_center() + vec2(48. * u, 0.),
                                vec2(63., 54.) * u,
                            );
                            if let Some(t) = desk.art.get(ctx, &it.logo) {
                                art::paint(p, logo, t, false)
                            }
                            let label = p.with_clip_rect(p.clip_rect().intersect(
                                Rect::from_min_max(face.min, face.max - vec2(90. * u, 0.)),
                            ));
                            label.text(
                                face.left_center() + vec2(91., -11.) * u,
                                Align2::LEFT_CENTER,
                                &it.title,
                                chrome::bold(22. * u),
                                Color::WHITE,
                            );
                            label.text(
                                face.left_center() + vec2(91., 14.) * u,
                                Align2::LEFT_CENTER,
                                &it.group,
                                FontId::proportional(17. * u),
                                Color::LIGHT_GRAY,
                            );
                            p.text(
                                face.right_center() - vec2(16. * u, 0.),
                                Align2::RIGHT_CENTER,
                                format!("{}{}", if active { "▶   " } else { "" }, pos + 1),
                                chrome::bold(17. * u),
                                if active { ink } else { Color::LIGHT_GRAY },
                            );
                        }
                    });
                    if c.rows.is_empty() {
                        ui.label(if en {
                            "No channel found"
                        } else {
                            "Aucune chaîne trouvée"
                        });
                    }
                    ui.add_space(6. * u);
                    ui.small(if en {
                        "↑ ↓ Choose    Enter Play    ← → Category    Esc Close"
                    } else {
                        "↑ ↓ Choisir    Entrée Regarder    ← → Catégorie    Échap Fermer"
                    });
                });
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

pub fn tracks(ctx: &Context, s: &Session, desk: &mut desk::Desk) {
    let u = chrome::unit(ctx.screen_rect().size());
    let en = desk.home.english;
    let width = (904. * u).min(ctx.screen_rect().width() - 58.);
    egui::Area::new(egui::Id::new("player-tracks"))
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_BOTTOM, [0., -57. * u])
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(Color::from_black_alpha(203))
                .inner_margin((19. * u) as i8)
                .corner_radius(22. * u)
                .show(ui, |ui| {
                    ui.set_width(width);
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            [width - 55. * u, 42. * u],
                            egui::Label::new(
                                RichText::new(if en {
                                    "Audio and subtitles"
                                } else {
                                    "Audio et sous-titres"
                                })
                                .font(chrome::bold(24. * u))
                                .color(Color::WHITE),
                            ),
                        );
                        if chrome::action(
                            &mut desk.art,
                            ui,
                            69,
                            if en { "Close" } else { "Fermer" },
                            42. * u,
                            false,
                        ) {
                            desk.flyout = 0
                        }
                    });
                    egui::ScrollArea::vertical()
                        .max_height(ctx.screen_rect().height() * 0.42)
                        .show(ui, |ui| {
                            ui.columns(2, |columns| {
                                for (n, ui) in columns.iter_mut().enumerate() {
                                    let sub = n == 1;
                                    ui.label(
                                        RichText::new(if !sub {
                                            "AUDIO"
                                        } else if en {
                                            "SUBTITLES"
                                        } else {
                                            "SOUS-TITRES"
                                        })
                                        .font(chrome::bold(17. * u))
                                        .extra_letter_spacing(1.7)
                                        .color(Color::LIGHT_GRAY),
                                    );
                                    let tracks = s.player.tracks(sub);
                                    if tracks.is_empty() {
                                        ui.label(if en {
                                            "No track available"
                                        } else {
                                            "Aucune piste disponible"
                                        });
                                    }
                                    for (id, name, on) in tracks {
                                        let title = if id < 0 {
                                            if en {
                                                "Off"
                                            } else {
                                                "Désactivés"
                                            }
                                        } else {
                                            &name
                                        };
                                        let label =
                                            format!("{}   {}", if on { "✓" } else { "○" }, title);
                                        let b = egui::Button::new(
                                            RichText::new(label)
                                                .size((20. * u).max(12.))
                                                .color(if on { MINT } else { Color::WHITE }),
                                        )
                                        .fill(Color::from_white_alpha(if on { 27 } else { 12 }))
                                        .corner_radius(13. * u)
                                        .truncate();
                                        if ui
                                            .add_sized(
                                                [ui.available_width(), (51. * u).max(29.)],
                                                b,
                                            )
                                            .on_hover_text(title)
                                            .clicked()
                                        {
                                            s.player.select(sub, id);
                                            let pair = desk
                                                .person
                                                .tracks
                                                .entry(s.item.id.clone())
                                                .or_default();
                                            if sub {
                                                pair.1 = Some(id)
                                            } else {
                                                pair.0 = Some(id)
                                            }
                                            desk.flyout = 0;
                                        }
                                    }
                                }
                            });
                        });
                });
        });
}

#[cfg(test)]
#[path = "../tests/unit/player_ui.rs"]
mod tests;
