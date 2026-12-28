//! Show the first frame with the built-in font and already-decoded window
//! icon. A new process need not wait for a slow disk or the saved catalogue.
use super::*;
use egui::{pos2, vec2, Align2, ColorImage, FontId, Rect, TextureHandle};

type Profile = Result<(Profiles, personal::Home), &'static str>;
enum Phase {
    First,
    Read,
    Profile(Receiver<(Profile, egui::FontDefinitions)>),
    Catalog,
    Preview,
}

pub(super) struct Screen {
    phase: Phase,
    icon: TextureHandle,
    glow: TextureHandle,
    english: bool,
}

pub(super) fn launch(ctx: &Context, icon: &egui::IconData) -> Option<Dock> {
    let capture = std::env::args().nth(1).as_deref() == Some("--preview")
        && std::env::args().nth(4).as_deref() == Some("startup");
    if !capture
        && std::env::args().any(|arg| {
            matches!(
                arg.as_str(),
                "--demo" | "--preview" | "--verify-embed" | "--verify-original-epg"
            )
        })
    {
        return None;
    }
    let mut dock = Dock::default();
    let mut screen = Screen::new(ctx, icon);
    if capture {
        dock.desk.preview_path = std::env::args_os().nth(2).map(PathBuf::from);
        dock.desk.transient = true;
        screen.phase = Phase::Preview;
        screen.english = false;
    }
    dock.startup = Some(screen);
    Some(dock)
}

impl Screen {
    fn new(ctx: &Context, icon: &egui::IconData) -> Self {
        let image = ColorImage::from_rgba_unmultiplied(
            [icon.width as usize, icon.height as usize],
            &icon.rgba,
        );
        // Bilinear upsampling keeps the background independent of the window
        // resolution. No catalogue assets, GPU programs or video dependencies.
        let mut glow = ColorImage::new([112, 72], Color::BLACK);
        for (i, pixel) in glow.pixels.iter_mut().enumerate() {
            let x = (i % 112) as f32 / 111. - 0.5;
            let y = (i / 112) as f32 / 71. - 0.41;
            let cyan = (-19. * (x + 0.12).powi(2) - 11. * (y + 0.035).powi(2)).exp();
            let violet = (-20. * (x - 0.12).powi(2) - 11. * (y - 0.055).powi(2)).exp();
            *pixel = Color::from_rgb(
                (6. + 30. * violet) as u8,
                (9. + 35. * cyan + 2. * violet) as u8,
                (18. + 40. * cyan + 49. * violet) as u8,
            );
        }
        Self {
            phase: Phase::First,
            english: settings::device_english(),
            icon: ctx.load_texture("launch-icon", image, egui::TextureOptions::LINEAR),
            glow: ctx.load_texture("launch-light", glow, egui::TextureOptions::LINEAR),
        }
    }

    pub(super) fn preview(&self, ctx: &Context) {
        self.draw(ctx, false);
    }

    fn draw(&self, ctx: &Context, still: bool) -> bool {
        let label = match (&self.phase, self.english) {
            (Phase::First, false) => "Démarrage du lecteur",
            (Phase::First, true) => "Starting the player",
            (Phase::Read | Phase::Profile(_), false) => "Ouverture du profil",
            (Phase::Read | Phase::Profile(_), true) => "Opening your profile",
            (_, false) => "Chargement du catalogue",
            (_, true) => "Loading your library",
        };
        let mut cancel = false;
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let bounds = ui.max_rect();
                let k = (bounds.height() / 800.)
                    .min(bounds.width() / 960.)
                    .clamp(0.7, 1.4);
                let center = bounds.center();
                let p = ui.painter();
                let uv = Rect::from_min_max(pos2(0., 0.), pos2(1., 1.));
                p.image(self.glow.id(), bounds, uv, Color::WHITE);
                p.image(
                    self.icon.id(),
                    Rect::from_center_size(center - vec2(0., 71. * k), Vec2::splat(154. * k)),
                    uv,
                    Color::WHITE,
                );
                p.text(
                    center + vec2(0., 40. * k),
                    Align2::CENTER_CENTER,
                    "Dock Player",
                    FontId::proportional(40. * k),
                    Color::WHITE,
                );
                p.text(
                    center + vec2(0., 94. * k),
                    Align2::CENTER_CENTER,
                    label,
                    FontId::proportional(17. * k),
                    Color::WHITE,
                );
                let phase = if still || matches!(self.phase, Phase::Preview) {
                    0.5
                } else {
                    ctx.request_repaint_after(Duration::from_millis(40));
                    (ctx.input(|i| i.time) as f32 * 2.7).sin() * 0.5 + 0.5
                };
                let rail = Rect::from_center_size(center + vec2(0., 123. * k), vec2(178., 3.) * k);
                p.rect_filled(rail, 2., Color::from_white_alpha(30));
                for i in 0..28 {
                    let t = i as f32 / 27.;
                    let x = rail.left() + k * (120. * phase + 2. + 54. * t);
                    p.circle_filled(
                        pos2(x, rail.center().y),
                        1.6 * k,
                        Color::from_rgb((59. + 141. * t) as u8, (218. - 87. * t) as u8, 255),
                    );
                }
                if matches!(self.phase, Phase::Catalog | Phase::Preview) {
                    let rect =
                        Rect::from_center_size(center + vec2(0., 172. * k), vec2(120., 36.) * k);
                    cancel = ui
                        .put(
                            rect,
                            egui::Button::new(
                                RichText::new(if self.english { "Cancel" } else { "Annuler" })
                                    .color(Color::WHITE)
                                    .size(15. * k),
                            )
                            .corner_radius(18. * k)
                            .fill(Color::from_white_alpha(12))
                            .stroke(egui::Stroke::new(1., Color::from_white_alpha(35))),
                        )
                        .clicked();
                }
            });
        cancel
    }
}

impl Dock {
    pub(super) fn loading_profile(
        &mut self,
        ctx: &Context,
        gl: Option<&eframe::glow::Context>,
    ) -> bool {
        let Some(mut screen) = self.startup.take() else {
            return false;
        };
        if ctx.input(|i| i.viewport().close_requested()) {
            self.startup = Some(screen);
            return true;
        }
        match &screen.phase {
            Phase::Preview | Phase::Catalog => {
                self.startup = Some(screen);
                return false;
            }
            Phase::First => {
                screen.draw(ctx, false);
                screen.phase = Phase::Read;
                ctx.request_repaint();
            }
            Phase::Read => {
                screen.draw(ctx, false);
                let (tx, rx) = channel();
                let wake = ctx.clone();
                // Both filesystem reads happen off the event thread. A failed
                // spawn drops the sender and follows the protected error path.
                let _ = std::thread::Builder::new()
                    .name("dock-profile".into())
                    .spawn(move || {
                        let _ = tx.send((storage::household(), desktop_fonts()));
                        wake.request_repaint();
                    });
                screen.phase = Phase::Profile(rx);
            }
            Phase::Profile(rx) => {
                if ctx.input(|i| i.key_pressed(Key::Escape)) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                } else {
                    use std::sync::mpsc::TryRecvError;
                    let result = match rx.try_recv() {
                        Ok(v) => Some(v),
                        Err(TryRecvError::Empty) => None,
                        Err(TryRecvError::Disconnected) => Some((
                            Err("Lecture du profil interrompue."),
                            egui::FontDefinitions::default(),
                        )),
                    };
                    if let Some((loaded, fonts)) = result {
                        *self = Self::with_profile(ctx, false, loaded, fonts);
                        self.liquid = gl.and_then(liquid::Glass::new);
                        self.ink = gl.and_then(|gl| ink::Ink::install(ctx, gl));
                        screen.english = self.desk.home.english;
                        // Custom font families become available on the next
                        // pass. Keep the current frame on the built-in font.
                        screen.draw(ctx, self.desk.person.still);
                        screen.phase = Phase::Catalog;
                        ctx.request_repaint();
                        self.startup = Some(screen);
                        return true;
                    }
                }
                screen.draw(ctx, false);
            }
        }
        self.startup = Some(screen);
        true
    }

    pub(super) fn loading_catalog(&mut self, ctx: &Context) -> bool {
        let Some(screen) = self.startup.as_ref() else {
            return false;
        };
        if matches!(screen.phase, Phase::Preview) {
            return false;
        }
        if self.import.is_none()
            || self.source.is_some()
            || !self.catalog.items.is_empty()
            || self.loading_form
            || self.session.is_some()
            || self.damaged
        {
            self.startup = None;
            return false;
        }
        if self.desk.person.still {
            // A disconnected import has no worker left to wake the window.
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        if screen.draw(ctx, self.desk.person.still)
            || ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape))
        {
            self.import = None;
            self.refresh.cancel();
            self.prompt = Default::default();
            self.notice = if screen.english {
                "Loading cancelled."
            } else {
                "Chargement annulé."
            }
            .into();
            self.startup = None;
            ctx.request_repaint();
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pending(ctx: &Context, phase: Phase) -> Dock {
        let icon = egui::IconData {
            rgba: vec![255; 4],
            width: 1,
            height: 1,
        };
        let mut screen = Screen::new(ctx, &icon);
        screen.phase = phase;
        Dock {
            startup: Some(screen),
            ..Default::default()
        }
    }

    #[test]
    fn first_frame_needs_no_profile_or_catalogue() {
        let ctx = Context::default();
        let mut d = pending(&ctx, Phase::First);
        let frame = ctx.run(Default::default(), |ctx| {
            assert!(d.loading_profile(ctx, None));
        });
        assert!(matches!(d.startup.as_ref().unwrap().phase, Phase::Read));
        assert!(d.import.is_none());
        assert!(frame
            .shapes
            .iter()
            .any(|s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.text()=="Dock Player")));
    }

    #[test]
    fn disconnected_profile_is_protected_against_overwrite() {
        let ctx = Context::default();
        let mut d = pending(&ctx, Phase::Profile(channel().1));
        let _ = ctx.run(Default::default(), |ctx| {
            assert!(d.loading_profile(ctx, None));
        });
        assert!(d.damaged);
        assert!(!d.loading_catalog(&ctx));
        assert!(d.startup.is_none());
        assert!(!d.notice.is_empty());
    }

    #[test]
    fn escape_drops_only_the_initial_load_and_late_results_are_discarded() {
        let ctx = Context::default();
        let mut d = pending(&ctx, Phase::Catalog);
        let (tx, rx) = channel();
        d.import = Some(rx);
        let input = egui::RawInput {
            events: vec![egui::Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            }],
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            assert!(d.loading_catalog(ctx));
        });
        assert!(d.startup.is_none() && d.import.is_none());
        assert!(tx.send(Err("late".into())).is_err());
        assert!(!d.notice.is_empty());
    }

    #[test]
    fn manual_form_and_refresh_keep_their_own_ui() {
        let ctx = Context::default();
        for form in [true, false] {
            let mut d = pending(&ctx, Phase::Catalog);
            d.import = Some(channel().1);
            d.loading_form = form;
            if !form {
                d.source = Some(Source::Playlist("demo".into()));
            }
            assert!(!d.loading_catalog(&ctx));
            assert!(d.startup.is_none() && d.import.is_some());
        }
    }
}
