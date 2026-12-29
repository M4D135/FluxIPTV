//! Sleep controls over the current video. The player owns the actual deadline.
use super::*;
use egui::{vec2, Align2, Button, Rect, Sense, Stroke, StrokeKind};

const DURATIONS: [u64; 10] = [5, 10, 15, 20, 30, 45, 60, 90, 120, 180];

fn duration_button(ui: &mut Ui, u: f32, minutes: u64, selected: bool) -> bool {
    let width = match minutes {
        0..=9 => 90.,
        10..=99 if selected => 106.,
        10..=99 => 99.,
        _ => 114.,
    };
    let size = (22. * u).max(13.);
    let font = if selected {
        chrome::bold(size)
    } else {
        egui::FontId::proportional(size)
    };
    let cyan = Color::from_rgb(83, 211, 242);
    let response = ui.add(
        Button::new(
            RichText::new(format!("{minutes} min"))
                .font(font)
                .color(Color::WHITE),
        )
        .min_size(vec2(width * u, (47. * u).max(26.)))
        .corner_radius(24. * u)
        .fill(if selected {
            cyan.gamma_multiply(0.34)
        } else {
            Color::WHITE.gamma_multiply(0.08)
        })
        .stroke(Stroke::new(
            1.,
            if selected {
                cyan
            } else {
                Color::WHITE.gamma_multiply(0.18)
            },
        )),
    );
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    response.clicked()
}

impl Dock {
    fn sleep_action(&mut self, ui: &mut Ui, u: f32, symbol: usize, label: &str) -> bool {
        let side = vec2(66., 54.) * u;
        let offset = side.x + 17. * u;
        let text = ui.painter().layout(
            label.into(),
            egui::FontId::proportional((23. * u).max(13.)),
            Color::WHITE,
            (ui.available_width() - offset).max(1.),
        );
        let (r, response) = ui.allocate_exact_size(
            vec2(
                (offset + text.size().x).min(ui.available_width()),
                side.y.max(text.size().y),
            ),
            Sense::click(),
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
        });
        if response.gained_focus() {
            response.scroll_to_me(None);
        }
        let icon = Rect::from_center_size(r.left_center() + vec2(side.x / 2., 0.), side);
        let painter = ui.painter();
        let focus = response.has_focus();
        painter.rect(
            icon,
            18. * u,
            Color::WHITE.gamma_multiply(if focus || response.hovered() {
                0.21
            } else {
                0.10
            }),
            Stroke::new(
                if focus { 2. } else { 1. },
                if focus {
                    chrome::selection(self.desk.home.selection)
                } else {
                    Color::WHITE.gamma_multiply(0.22)
                },
            ),
            StrokeKind::Inside,
        );
        if let Some(texture) = self.desk.art.symbol(ui.ctx(), symbol) {
            art::paint(
                painter,
                Rect::from_center_size(icon.center(), Vec2::splat(25. * u)),
                texture,
                false,
            );
        } else {
            painter.text(
                icon.center(),
                Align2::CENTER_CENTER,
                match symbol {
                    69 => "×",
                    85 => "≡",
                    _ => "◷",
                },
                chrome::bold((23. * u).max(14.)),
                Color::WHITE,
            );
        }
        painter.galley(
            r.left_center() + vec2(offset, -text.size().y * 0.5),
            text,
            Color::WHITE,
        );
        response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
    }

    pub(super) fn sleep_settings(&mut self, ui: &mut Ui) {
        let u = chrome::unit(ui.ctx().screen_rect().size());
        let en = self.desk.home.english;
        let t = |fr, eng| if en { eng } else { fr };
        let series = self.playing_episode.is_some();
        let armed = self.timer.is_some() || self.remaining_episodes.is_some();
        panels::frame(u).show(ui, |ui| {
            panels::caption(ui,u,t("Minuterie","Sleep timer"),t(
                "La durée continue en pause. L’arrêt par épisodes suit la série en cours.",
                "The timer keeps running when paused. Episode counts follow the current series."));
            if let Some(deadline) = self.timer {
                let left = deadline.saturating_duration_since(Instant::now());
                let time =
                    chrono::Local::now() + chrono::Duration::milliseconds(left.as_millis() as i64);
                panels::line(
                    ui,
                    u,
                    &format!("{} {}", t("Arrêt à", "Stop at"), time.format("%H:%M")),
                );
            } else if let Some(remaining) = self.remaining_episodes {
                panels::line(
                    ui,
                    u,
                    &format!(
                        "{} {remaining}",
                        t("Épisodes restants ·", "Episodes remaining ·")
                    ),
                );
            }
            panels::line(ui, u, t("Durée", "Duration"));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(10. * u);
                for minutes in DURATIONS {
                    if duration_button(ui, u, minutes, self.sleep_minutes == minutes) {
                        self.sleep_minutes = minutes;
                    }
                }
            });
            ui.add_space(6. * u);
            if self.sleep_action(
                ui,
                u,
                84,
                t("Arrêter après cette durée", "Stop after this duration"),
            ) {
                self.set_sleep_minutes(self.sleep_minutes);
            }
            if series {
                panels::line(ui, u, t("Épisodes", "Episodes"));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(10. * u);
                    for count in 1..=20 {
                        if panels::choice(
                            ui,
                            u,
                            &count.to_string(),
                            self.sleep_episodes == count,
                            false,
                        ) {
                            self.sleep_episodes = count;
                        }
                    }
                });
                if self.sleep_action(
                    ui,
                    u,
                    85,
                    t("Arrêter après ces épisodes", "Stop after these episodes"),
                ) {
                    self.set_sleep_episodes(self.sleep_episodes);
                }
            }
            if armed
                && self.sleep_action(ui, u, 69, t("Annuler la minuterie", "Cancel sleep timer"))
            {
                self.cancel_sleep();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Context, Event, Pos2, RawInput, Shape};
    use std::collections::BTreeMap;

    #[test]
    fn timer_buttons_pick_durations_and_episode_counts_only_for_series() {
        let ctx = Context::default();
        let mut dock = Dock {
            sleep_minutes: 30,
            sleep_episodes: 1,
            player_settings: true,
            ..Default::default()
        };
        let draw = |dock: &mut Dock, events| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(920., 1000.))),
                events,
                ..Default::default()
            };
            ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| dock.sleep_settings(ui));
            })
            .shapes
            .into_iter()
            .filter_map(|s| {
                let Shape::Text(t) = s.shape else {
                    return None;
                };
                Some((t.galley.text().to_owned(), t.pos + t.galley.size() * 0.5))
            })
            .collect::<BTreeMap<_, _>>()
        };
        let click = |dock: &mut Dock, button: &str| {
            let pos = draw(dock, vec![])[button];
            for pressed in [true, false] {
                draw(
                    dock,
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: Default::default(),
                        },
                    ],
                );
            }
        };
        let buttons = draw(&mut dock, vec![]);
        for minutes in DURATIONS {
            assert!(buttons.contains_key(&format!("{minutes} min")));
        }
        assert!(!buttons.contains_key("Épisodes"));
        assert!(!buttons.contains_key("Annuler la minuterie"));
        click(&mut dock, "180 min");
        assert_eq!(dock.sleep_minutes, 180);
        assert!(dock.timer.is_none());
        click(&mut dock, "Arrêter après cette durée");
        assert!(dock.timer.is_some());
        click(&mut dock, "Annuler la minuterie");
        assert!(dock.timer.is_none());
        dock.playing_episode = Some(0);
        let buttons = draw(&mut dock, vec![]);
        for count in 1..=20 {
            assert!(buttons.contains_key(&count.to_string()));
        }
        click(&mut dock, "20");
        click(&mut dock, "Arrêter après ces épisodes");
        assert_eq!(dock.remaining_episodes, Some(20));
        click(&mut dock, "Annuler la minuterie");
        assert!(dock.remaining_episodes.is_none());
    }
}
