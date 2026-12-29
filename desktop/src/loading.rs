//! ListLoadingView. Painting is independent of the worker and of the source URL.
use super::*;
use dock_core::CatalogStep;
use egui::{vec2, Align2, FontId, Rect, Stroke, StrokeKind};

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
enum Stage {
    #[default]
    Pending,
    Reading,
    Received(usize),
    Unavailable,
    Requested,
}
#[derive(Default, Clone, Copy)]
pub(super) struct Progress([Stage; 4]);
impl Progress {
    pub fn cached() -> Self {
        Self([Stage::Reading; 4])
    }
    fn update(&mut self, step: CatalogStep) {
        let (kind, stage) = match step {
            CatalogStep::Reading(k) => (k, Stage::Reading),
            CatalogStep::Complete(k, n) => (k, Stage::Received(n)),
            CatalogStep::Unavailable(k) => (k, Stage::Unavailable),
        };
        let index = match kind {
            Kind::Live => 0,
            Kind::Movie => 1,
            Kind::Series => 2,
            Kind::Episode => return,
        };
        self.0[index] = stage;
        self.0[3] = Stage::Requested;
    }
}

fn panel(theme: usize) -> (Color, Color, f32) {
    let rgb = Color::from_rgb;
    let (base, edge, a, corner) = match theme {
        1 => (rgb(18, 30, 44), rgb(130, 192, 226), 130, 24.),
        2 | 6 | 7 | 8 => (rgb(21, 27, 34), rgb(70, 80, 95), 186, 28.),
        3 | 15 => (rgb(8, 9, 23), rgb(135, 180, 244), 208, 26.),
        4 => (Color::BLACK, Color::TRANSPARENT, 55, 24.),
        10..=12 => (rgb(14, 15, 29), rgb(188, 188, 203), 230, 3.),
        13 | 14 => (rgb(1, 9, 5), rgb(95, 210, 90), 236, 2.),
        16 => (rgb(10, 17, 40), rgb(100, 136, 224), 226, 30.),
        17 => (rgb(16, 21, 24), rgb(240, 185, 85), 232, 4.),
        18 => (rgb(49, 26, 12), rgb(242, 176, 87), 238, 30.),
        19 => (rgb(18, 44, 77), rgb(112, 192, 244), 216, 30.),
        _ => (Color::BLACK, Color::from_white_alpha(22), 73, 30.),
    };
    (
        base.gamma_multiply(a as f32 / 255.),
        edge.gamma_multiply(0.55),
        corner,
    )
}

impl Dock {
    pub(super) fn pending_account(&mut self, ctx: &Context) -> bool {
        if self.import.is_none() || self.session.is_some() {
            return false;
        }
        if let Some(steps) = &self.prompt.steps {
            for event in steps.try_iter() {
                self.prompt.progress.update(event)
            }
        }
        let progress = self.prompt.progress;
        if progress.0[0] == Stage::Pending {
            return false;
        }
        self.loading_step(ctx, &progress);
        true
    }

    pub(super) fn loading_step(&mut self, ctx: &Context, progress: &Progress) {
        if self.draw_loading(ctx, progress) {
            self.import = None;
            self.refresh.cancel();
            self.prompt = Default::default();
            self.notice = if self.desk.home.english {
                "Loading cancelled."
            } else {
                "Chargement annulé."
            }
            .into();
            ctx.request_repaint();
        }
    }

    pub(super) fn loading_fixture(&mut self, ctx: &Context) -> bool {
        let mode = std::env::args().nth(4).unwrap_or_default();
        if mode != "loading" && !mode.starts_with("loading-") {
            return false;
        }
        let guide = mode == "loading-guide";
        let state = if mode == "loading-form" {
            self.loading_form = true;
            Progress([
                Stage::Reading,
                Stage::Pending,
                Stage::Pending,
                Stage::Pending,
            ])
        } else if guide {
            Progress([
                Stage::Received(24665),
                Stage::Received(58093),
                Stage::Received(6512),
                Stage::Reading,
            ])
        } else {
            Progress([
                Stage::Received(24665),
                Stage::Reading,
                Stage::Pending,
                if mode == "loading-ondemand" {
                    Stage::Requested
                } else {
                    Stage::Pending
                },
            ])
        };
        self.draw_loading(ctx, &state);
        true
    }

    pub(super) fn draw_loading(&mut self, ctx: &Context, state: &Progress) -> bool {
        let window = ctx.screen_rect();
        let p = ctx.layer_painter(egui::LayerId::background());
        let screen = if self.loading_form {
            // The account form stays at its original size while opening a list.
            p.rect_filled(window, 0, Color::from_gray(41));
            let size = vec2(680., 650.).min(window.size());
            Rect::from_center_size(window.center(), size)
        } else {
            window
        };
        let k = chrome::unit(screen.size())
            .min(screen.width() / 1050.)
            .min(screen.height() / 410.)
            .max(0.01);
        p.rect_filled(screen, if self.loading_form { 12 } else { 0 }, INK);
        self.desk.art.poll(ctx);
        if !self.desk.person.contrast {
            let picture = self.desk.art.get(ctx, "favoris-festival");
            self.desk.preview_waiting_wall = self.desk.preview_path.is_some() && picture.is_none();
            if let Some(t) = picture {
                if self.loading_form {
                    let (id, sz) = t;
                    let scale = screen.size() / sz;
                    let uv = screen.size() / (sz * scale.x.max(scale.y));
                    let crop = Rect::from_center_size(egui::pos2(0.5, 0.5), uv);
                    p.add(
                        egui::epaint::RectShape::filled(screen, 12., Color::WHITE)
                            .with_texture(id, crop),
                    );
                } else {
                    art::paint(&p, screen, t, true);
                }
            }
        }
        let en = self.desk.home.english;
        let theme = self.desk.theme();
        let center = screen.center();
        let rect = Rect::from_center_size(center, vec2(1000., 376.) * k);
        let (bg, line, round) = panel(theme);
        p.rect(
            rect,
            round * k,
            bg,
            Stroke::new(1.7 * k, line),
            StrokeKind::Inside,
        );
        let at = |x, y| center + vec2(x, y) * k;
        p.text(
            at(0., -143.),
            Align2::CENTER_CENTER,
            if en {
                "Loading the list…"
            } else {
                "Chargement de la liste…"
            },
            chrome::bold(28. * k),
            Color::WHITE,
        );
        let mut fraction = 0.;
        let mut tint = chrome::color(1);
        let labels = if en {
            ["TV", "Movies", "Series", "Guide"]
        } else {
            ["TV", "Films", "Séries", "Guide"]
        };
        for (i, (label, &stage)) in labels.iter().zip(state.0.iter()).enumerate() {
            let x = (i as f32 - 1.5) * 234.;
            let color = if i == 3 {
                Color::from_rgb(92, 120, 250)
            } else {
                self.desk
                    .home
                    .accents
                    .get(&(i + 1))
                    .map(|&[r, g, b]| Color::from_rgb(r, g, b))
                    .unwrap_or_else(|| chrome::color(i + 1))
            };
            let tile = Rect::from_center_size(at(x, -66.), Vec2::splat(74. * k));
            chrome::tile(&p, tile, (20. * k) as u8, color, false, 0);
            let fresh = matches!(stage, Stage::Reading | Stage::Received(_));
            if let Some(pic) = self.desk.art.symbol(ctx, [1, 2, 3, 91][i]) {
                art::paint(&p, tile.shrink(15. * k), pic, false);
            }
            if !fresh {
                p.rect_filled(tile, 20. * k, Color::from_black_alpha(100));
            }
            p.text(
                at(x, -6.),
                Align2::CENTER_CENTER,
                *label,
                chrome::bold(22. * k),
                Color::WHITE,
            );
            let text = match stage {
                Stage::Reading => {
                    fraction += 0.125;
                    if i == 0 {
                        tint = color;
                    }
                    if en { "Loading…" } else { "Chargement…" }.to_owned()
                }
                Stage::Received(n) => {
                    fraction += 0.25;
                    if n >= 1000 {
                        format!("✓ {} {:03}", n / 1000, n % 1000)
                    } else {
                        format!("✓ {n}")
                    }
                }
                Stage::Unavailable => {
                    fraction += 0.25;
                    if en { "Unavailable" } else { "Indisponible" }.into()
                }
                Stage::Requested => if en { "On demand" } else { "À la demande" }.into(),
                Stage::Pending => if en { "Waiting" } else { "En attente" }.into(),
            };
            p.text(
                at(x, 27.),
                Align2::CENTER_CENTER,
                text,
                FontId::proportional(20. * k),
                Color::WHITE,
            );
        }
        let track = Rect::from_center_size(at(0., 66.), vec2(928., 6.) * k);
        p.rect_filled(track, 3. * k, Color::from_white_alpha(50));
        let cached = state.0 == [Stage::Reading; 4];
        let (left, len) = if cached {
            if self.desk.person.still {
                (0., 1.)
            } else {
                ctx.request_repaint_after(Duration::from_millis(32));
                (0.4 + 0.4 * ctx.input(|i| (i.time * 3.).sin() as f32), 0.2)
            }
        } else {
            (0., fraction)
        };
        let start = track.min + vec2(track.width() * left, 0.);
        p.rect_filled(
            Rect::from_min_size(start, vec2(track.width() * len, track.height())),
            3. * k,
            if theme == 18 { line } else { tint },
        );
        let cancel = Rect::from_center_size(at(0., 127.), Vec2::splat(68. * k));
        p.rect(
            cancel,
            17. * k,
            Color::from_rgb(255, 195, 146),
            Stroke::new(3. * k, Color::from_rgb(239, 58, 66)),
            StrokeKind::Inside,
        );
        for sign in [-1., 1.] {
            let offset = vec2(11., sign * 11.) * k;
            p.line_segment(
                [cancel.center() - offset, cancel.center() + offset],
                Stroke::new(6. * k, Color::BLACK),
            );
        }
        ctx.input_mut(|i| {
            [Key::Escape, Key::Enter, Key::Space]
                .iter()
                .any(|key| i.consume_key(egui::Modifiers::NONE, *key))
                || (i.pointer.primary_clicked()
                    && i.pointer
                        .interact_pos()
                        .is_some_and(|pos| cancel.contains(pos)))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unavailable_is_not_an_empty_success_and_the_guide_is_on_demand() {
        let mut p = Progress::default();
        p.update(CatalogStep::Complete(Kind::Live, 0));
        p.update(CatalogStep::Unavailable(Kind::Movie));
        p.update(CatalogStep::Reading(Kind::Series));
        assert_eq!(
            p.0,
            [
                Stage::Received(0),
                Stage::Unavailable,
                Stage::Reading,
                Stage::Requested
            ]
        );
    }
}
