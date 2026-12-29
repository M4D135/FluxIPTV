//! The player's episode rail owns a second cursor. Browsing and closing it must
//! not move the selection in the series sheet or interrupt the running player.
use super::*;
use egui::{Align, ScrollArea};

pub(crate) const ID: usize = 81;

impl Browser {
    pub(crate) fn for_playback(episodes: &[Item], playing: usize, lib: &Library) -> Self {
        let mut picker = Self {
            row: true,
            moved: true,
            ..Default::default()
        };
        picker.build(episodes, None, lib);
        picker.set(playing);
        picker
    }

    fn switch_season(&mut self, n: usize, episodes: &[Item], playing: usize, lib: &Library) {
        self.row = false;
        if self.season == n {
            return;
        }
        let range = &self.groups[n];
        self.current = if range.contains(&playing) {
            playing
        } else {
            range
                .clone()
                .filter(|&j| lib.resume(&episodes[j].id) > 0)
                .max_by_key(|&j| lib.history[&episodes[j].id].seen)
                .or_else(|| {
                    range
                        .clone()
                        .find(|&j| !finished_episode(lib, &episodes[j].id))
                })
                .unwrap_or(range.start)
        };
        self.season = n;
        self.moved = true;
    }

    pub(crate) fn banner(
        &mut self,
        ctx: &Context,
        desk: &mut desk::Desk,
        lib: &mut Library,
        episodes: &[Item],
        show: &Item,
        (playing, position, duration): (usize, u64, u64),
    ) -> Option<(usize, u64)> {
        let multi = self.groups.len() > 1;
        let en = desk.home.english;
        let mut play = None;
        let mut close = false;
        let (pointer, delta, up, down, enter, toggle) = ctx.input(|i| {
            (
                i.pointer.hover_pos(),
                i.key_pressed(Key::ArrowRight) as isize - i.key_pressed(Key::ArrowLeft) as isize,
                i.key_pressed(Key::ArrowUp),
                i.key_pressed(Key::ArrowDown),
                i.key_pressed(Key::Enter),
                i.key_pressed(Key::E),
            )
        });
        let hover = self.pointer.is_some() && self.pointer != pointer;
        self.pointer = pointer;
        if !self.moved && !ctx.memory(|m| m.any_popup_open()) {
            close = toggle;
            if delta != 0 {
                if self.row {
                    self.step(delta);
                    self.moved = true;
                } else {
                    let n = self
                        .season
                        .saturating_add_signed(delta)
                        .min(self.groups.len() - 1);
                    self.switch_season(n, episodes, playing, lib);
                }
            } else if up && multi {
                self.row = false;
                self.moved = true;
            } else if enter && self.row {
                play = Some((self.current, lib.resume(&episodes[self.current].id)));
            } else if down || enter {
                self.row = true;
                self.moved = true;
            }
        }
        let screen = ctx.screen_rect();
        let k = chrome::unit(screen.size())
            .min(screen.height() / 530.)
            .min(screen.width() / 540.);
        let width = screen.width() - 72. * k;
        let size = vec2(width, (if multi { 353. } else { 283. }) * k);
        let x = width - 63. * k;
        let scroll = |id| {
            ScrollArea::horizontal()
                .id_salt(("episode-banner-row", id))
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .auto_shrink([false, false])
        };
        egui::Area::new(egui::Id::new("episode-banner"))
            .order(egui::Order::Foreground)
            .movable(false)
            .fixed_pos(screen.center_bottom() - vec2(width / 2., size.y + 32. * k))
            .show(ctx, |ui| {
                ui.style_mut().always_scroll_the_only_direction = true;
                ui.set_min_size(size);
                let panel = Rect::from_min_size(ui.min_rect().min, size);
                if desk.home.disable_glass {
                    ui.painter()
                        .rect_filled(panel, 28. * k, Color::from_rgb(18, 18, 24));
                } else if desk.home.theme == 0 {
                    ui.painter()
                        .rect_filled(panel, 28. * k, Color::from_black_alpha(120));
                } else {
                    desk.art
                        .dock_plate(ui.painter(), panel, 28. * k, desk.home.theme);
                }
                let at = |a, b| panel.min + vec2(a * k, b * k);
                let cross = Rect::from_min_size(at(0., 12.) + vec2(x, 0.), vec2(46., 46.) * k);
                if ui
                    .put(
                        cross,
                        egui::Button::new(egui::RichText::new("×").size(33. * k))
                            .corner_radius(23. * k),
                    )
                    .on_hover_text(if en {
                        "Close episodes"
                    } else {
                        "Fermer les épisodes"
                    })
                    .clicked()
                {
                    close = true;
                }
                let content = |y, w, h| {
                    egui::UiBuilder::new()
                        .max_rect(Rect::from_min_size(at(18., y), vec2(w, h * k)))
                        .layout(egui::Layout::left_to_right(Align::Center))
                };
                if multi {
                    ui.scope_builder(content(0., x - 30. * k, 70.), |ui| {
                        scroll(usize::MAX).show(ui, |ui| {
                            ui.spacing_mut().item_spacing.x = 14. * k;
                            for n in 0..self.groups.len() {
                                let group = &self.groups[n];
                                let watched = group
                                    .clone()
                                    .filter(|&j| finished_episode(lib, &episodes[j].id))
                                    .count();
                                let count = if watched == group.len() {
                                    "✓".to_owned()
                                } else {
                                    format!("{watched}/{}", group.len())
                                };
                                let name = season_name(&episodes[group.start]);
                                let active = n == self.season;
                                let fill = if active {
                                    LILAC
                                } else {
                                    Color::from_black_alpha(128)
                                };
                                let label = egui::RichText::new(format!("   {name}   {count}   "))
                                    .font(chrome::bold(21. * k))
                                    .color(if active { Color::BLACK } else { Color::WHITE });
                                let response = ui.add(
                                    egui::Button::new(label)
                                        .min_size(vec2(0., 46. * k))
                                        .corner_radius(23. * k)
                                        .fill(fill)
                                        .stroke(if active && !self.row {
                                            Stroke::new(3. * k, Color::WHITE)
                                        } else {
                                            Stroke::NONE
                                        }),
                                );
                                if active && self.moved {
                                    response.scroll_to_me(Some(Align::Center));
                                }
                                if response.clicked() || hover && response.hovered() {
                                    self.switch_season(n, episodes, playing, lib);
                                }
                            }
                        });
                    });
                }
                let rect = if multi {
                    content(70., width - 36. * k, 283.)
                } else {
                    content(0., x - 30. * k, 283.)
                };
                ui.scope_builder(rect, |ui| {
                    let group = &self.groups[self.season];
                    let mut rail = scroll(self.season);
                    if self.moved {
                        let center = ((self.current - group.start) as f32 * 354. + 168.) * k;
                        rail = rail
                            .horizontal_scroll_offset((center - ui.available_width() / 2.).max(0.));
                    }
                    rail.show_viewport(ui, |ui, viewport| {
                        // Keep the full scroll extent, but lay out and request artwork only
                        // for visible cards, even when a provider groups hundreds together.
                        let stride = 354. * k;
                        let origin = ui.max_rect().min + vec2(0., 12. * k);
                        ui.set_min_width(group.len() as f32 * stride - 18. * k);
                        let first = (viewport.left() / stride).floor() as usize;
                        let end = ((viewport.right() / stride).ceil() as usize).min(group.len());
                        for offset in first..end {
                            let j = group.start + offset;
                            let card = Rect::from_min_size(
                                origin + vec2(stride * offset as f32, 0.),
                                vec2(336., 259.) * k,
                            );
                            let response = ui
                                .interact(card, ui.id().with(j), Sense::click())
                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                            let ep = &episodes[j];
                            let selected = playing == j;
                            let seen = finished_episode(lib, &ep.id);
                            let masked = desk.person.spoiler && !seen && !selected;
                            if response.clicked() {
                                play = Some((j, lib.resume(&ep.id)));
                            }
                            if hover && response.hovered() {
                                self.current = j;
                                self.row = true;
                            }
                            if !selected {
                                response.context_menu(|ui| {
                                    if ui
                                        .button(if en {
                                            "Play from start"
                                        } else {
                                            "Lire depuis le début"
                                        })
                                        .clicked()
                                    {
                                        play = Some((j, 0));
                                        ui.close_menu();
                                    }
                                    let title = match (seen, en) {
                                        (true, true) => "Mark unwatched",
                                        (true, false) => "Marquer comme non vu",
                                        (false, true) => "Mark watched",
                                        (false, false) => "Marquer comme vu",
                                    };
                                    if ui.button(title).clicked() {
                                        toggle_watched(lib, &ep.id);
                                        desk.changed = true;
                                        ui.close_menu();
                                    }
                                });
                            }
                            let (at, length) = if selected && duration > 0 {
                                (position, duration)
                            } else {
                                lib.history.get(&ep.id).map_or((0, 0), |b| (b.at, b.length))
                            };
                            Card {
                                ep,
                                show,
                                number: j - group.start + 1,
                                selected,
                                seen,
                                masked,
                                focused: self.row && j == self.current,
                                at,
                                length,
                            }
                            .paint(ui, desk, card, k);
                        }
                    });
                });
            });
        self.moved = false;
        if close || play.is_some() {
            desk.flyout = 0;
        }
        play.filter(|(j, _)| *j != playing)
    }
}

struct Card<'a> {
    ep: &'a Item,
    show: &'a Item,
    number: usize,
    selected: bool,
    seen: bool,
    masked: bool,
    focused: bool,
    at: u64,
    length: u64,
}
impl Card<'_> {
    fn paint(self, ui: &Ui, desk: &mut desk::Desk, card: Rect, k: f32) {
        let Card {
            ep,
            show,
            number,
            selected,
            seen,
            masked,
            focused,
            at,
            length,
        } = self;
        let en = desk.home.english;
        let name = episode_name(ep, number, masked);
        let title = if name == format!("Épisode {number}") || name == format!("Episode {number}") {
            if en {
                format!("Episode {number}")
            } else {
                format!("Épisode {number}")
            }
        } else {
            format!("{number} · {name}")
        };
        let pic = Rect::from_min_size(card.min, vec2(336., 189.) * k);
        let p = ui.painter();

        let tint = if focused {
            chrome::selection(desk.home.selection)
        } else {
            LILAC
        };
        p.rect_filled(pic, 14. * k, TILE);
        let logo = if masked || ep.logo.is_empty() {
            &show.logo
        } else {
            &ep.logo
        };
        if !desk.home.hide_artwork {
            if let Some((id, size)) = desk.art.get(ui.ctx(), logo) {
                let ratio = (size.x / size.y) / (16. / 9.);
                let uv = Rect::from_center_size(
                    pos2(0.5, 0.5),
                    vec2((1. / ratio).min(1.), ratio.min(1.)),
                );
                egui::Image::from_texture((id, size))
                    .uv(uv)
                    .corner_radius(14. * k)
                    .paint_at(ui, pic);
            }
        }
        if selected || focused {
            p.rect_stroke(
                if focused { card } else { pic }.expand(4. * k),
                17. * k,
                Stroke::new(4. * k, tint),
                StrokeKind::Outside,
            );
        }
        if selected || seen {
            let center = pic.min + vec2(26., 26.) * k;
            p.circle_filled(center, 17. * k, Color::from_black_alpha(200));
            p.text(
                center,
                Align2::CENTER_CENTER,
                if selected { "▶" } else { "✓" },
                chrome::bold(20. * k),
                Color::WHITE,
            );
        }
        let fraction = at as f32 / length.max(1) as f32;
        if at > 0 && length > 0 {
            progress(
                p,
                Rect::from_min_size(pic.left_bottom() + vec2(10., -9.) * k, vec2(316., 5.) * k),
                fraction,
                LILAC,
            );
        }
        let mut details = if length > 0 {
            time(length)
        } else {
            String::new()
        };
        let status = if selected {
            if en { "Playing" } else { "En lecture" }.to_owned()
        } else if seen {
            if en { "Watched" } else { "Vu" }.to_owned()
        } else if fraction > 0. {
            format!("{:.0} %", 100. * fraction)
        } else {
            String::new()
        };
        if !details.is_empty() && !status.is_empty() {
            details.push_str(" · ");
        }
        details.push_str(&status);
        let line = p.layout_no_wrap(title, chrome::bold(22. * k), Color::WHITE);
        p.with_clip_rect(card)
            .galley(pic.left_bottom() + vec2(0., 12.) * k, line, Color::WHITE);
        p.text(
            pic.left_bottom() + vec2(0., 42.) * k,
            Align2::LEFT_TOP,
            details,
            FontId::proportional(19. * k),
            tint,
        );
    }
}
