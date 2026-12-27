//! On-screen and keyboard commands share the same focus and navigation rules.
use super::*;
use egui::{vec2, RichText};
#[derive(Default)]
pub struct Remote {
    pub(super) pending: Option<Key>,
    minimize: bool,
}
impl Remote {
    pub fn inject(&mut self, raw: &mut egui::RawInput) {
        if let Some(key) = self.pending.take() {
            for pressed in [true, false] {
                raw.events.push(egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: Default::default(),
                });
            }
        }
    }
    pub fn panel(&mut self, ctx: &Context, playing: bool, english: bool, silver: bool) -> bool {
        let mut close = false;
        let mut pressed = None;
        let screen = ctx.screen_rect();
        let k = (screen.height() / 900.).clamp(0.65, 1.3);
        let width = (198. * k).min(screen.width() - 18.);
        egui::Area::new(egui::Id::new("remote-device"))
            .default_pos(screen.right_center() - vec2(width + 25., 199. * k))
            .order(egui::Order::Foreground)
            .movable(true)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(if silver {
                        Color::from_rgb(181, 185, 192)
                    } else {
                        Color::from_rgba_unmultiplied(15, 18, 24, 239)
                    })
                    .corner_radius(29. * k)
                    .stroke(egui::Stroke::new(1., Color::from_white_alpha(26)))
                    .inner_margin((16. * k) as i8)
                    .show(ui, |ui| {
                        ui.set_width(width - 32. * k);
                        ui.spacing_mut().item_spacing = Vec2::splat(6. * k);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("DOCK  IPTV")
                                    .font(chrome::bold(13. * k))
                                    .color(if silver {
                                        Color::BLACK
                                    } else {
                                        Color::LIGHT_GRAY
                                    }),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.small_button("×").clicked() {
                                        close = true
                                    }
                                    if ui
                                        .small_button(if self.minimize { "+" } else { "−" })
                                        .clicked()
                                    {
                                        self.minimize = !self.minimize
                                    }
                                },
                            );
                        });
                        if self.minimize {
                            return;
                        }
                        let side = (width - 44. * k) / 3.;
                        let mut button = |ui: &mut Ui, label: &str, key: Key, wide: bool| {
                            let fill = if key == Key::Enter {
                                Color::from_rgb(35, 108, 119)
                            } else {
                                Color::from_rgb(41, 46, 57)
                            };
                            let button = egui::Button::new(
                                RichText::new(label)
                                    .font(chrome::bold(if wide { 14. } else { 21. } * k))
                                    .color(Color::WHITE),
                            )
                            .fill(fill)
                            .corner_radius(side / 2.);
                            let w = if wide { (width - 38. * k) / 2. } else { side };
                            if ui.add_sized([w, side], button).clicked() {
                                pressed = Some(key);
                            }
                        };
                        ui.add_space(k * 6.);
                        ui.horizontal(|ui| {
                            ui.add_space(side + 6. * k);
                            button(ui, "↑", Key::ArrowUp, false);
                        });
                        ui.horizontal(|ui| {
                            button(ui, "←", Key::ArrowLeft, false);
                            button(ui, "OK", Key::Enter, false);
                            button(ui, "→", Key::ArrowRight, false);
                        });
                        ui.horizontal(|ui| {
                            ui.add_space(side + 6. * k);
                            button(ui, "↓", Key::ArrowDown, false);
                        });
                        ui.separator();
                        ui.horizontal(|ui| {
                            button(
                                ui,
                                if english { "Back" } else { "Retour" },
                                Key::Escape,
                                true,
                            );
                            button(
                                ui,
                                if english { "Home" } else { "Accueil" },
                                Key::Home,
                                true,
                            );
                        });
                        ui.horizontal(|ui| {
                            button(
                                ui,
                                if playing {
                                    "▶  /  II"
                                } else if english {
                                    "Open"
                                } else {
                                    "Ouvrir"
                                },
                                Key::Space,
                                true,
                            );
                            button(ui, "Options", Key::O, true);
                        });
                        ui.horizontal(|ui| {
                            if playing {
                                button(ui, if english { "Mute" } else { "Muet" }, Key::M, true);
                                button(
                                    ui,
                                    if english { "Adjust" } else { "Recaler" },
                                    Key::R,
                                    true,
                                );
                            } else {
                                button(ui, "Zone", Key::Tab, true);
                                button(ui, if english { "Turn" } else { "Verso" }, Key::R, true);
                            }
                        });
                    });
            });
        if let Some(key) = pressed {
            ctx.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id)
                }
            });
            self.pending = Some(key);
            ctx.request_repaint();
        }
        close
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_press_moves_the_dock_once() {
        let ctx = Context::default();
        let mut app = Dock::default();
        app.desk.home.order = (1..=6).collect();
        app.desk.bar = true;
        app.remote.pending = Some(Key::ArrowRight);
        for _ in 0..3 {
            let mut input = egui::RawInput::default();
            app.remote.inject(&mut input);
            let _ = ctx.run(input, |ctx| app.shortcuts(ctx));
            assert_eq!(app.desk.focus, 1);
        }
    }
}
