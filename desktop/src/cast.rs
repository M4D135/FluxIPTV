//! Film credits occupy their own row, independent of the scrolling synopsis.
use super::{chrome, desk, egui, Color, Context, Key};
use dock_core::enrichment::Extra;
use egui::{pos2, vec2, Align2, FontId, Id, Rect, Sense, Vec2};

const EXAMPLE: &[(&str, &str)] = &[
    ("Camille Morel", "La projectionniste"),
    ("Gabriel Martin", "Le musicien"),
    ("Louise Perrin", "L’ancienne comédienne"),
    ("Éloïse Blanc", "La réalisatrice"),
    ("Alexandre Delaroche", "L’ingénieur du son"),
    ("Jules Chevalier", "Le photographe"),
    ("Anaïs Legrand", "La costumière"),
    ("Félix Millet", "Le machiniste"),
    ("Estelle Dupont", "La jeune écrivaine"),
    ("Julien Garcia", "L’animateur"),
    ("Anna Deschamps", "La pianiste"),
    ("Mehdi Thomas", "Le chef de salle"),
    ("Anne Verdier", "La spectatrice"),
    ("Léon Dupuis", "Le chauffeur"),
    ("Lou Colin", "La journaliste"),
    ("Louis Girard", "Le garçon du café"),
];

pub fn demo(preview: bool) -> Vec<&'static str> {
    EXAMPLE
        .iter()
        .take(if preview { EXAMPLE.len() } else { 3 })
        .map(|p| p.0)
        .collect()
}

pub struct Strip {
    pub bounds: Rect,
    u: f32,
    capacity: usize,
}

impl Strip {
    pub fn new(screen: Rect) -> Self {
        let u = chrome::unit(screen.size())
            .min(screen.width() / 380.)
            .min(screen.height() / 620.);
        let height = (screen.height() * 0.21).clamp(160. * u, 240. * u);
        let bottom = screen.bottom() - 74. * chrome::unit(screen.size());
        let bounds = Rect::from_min_max(
            pos2(screen.left() + 34. * u, bottom - height),
            pos2(screen.right() - 34. * u, bottom),
        );
        // The two 48 pt controls and their gutters never occupy a partial card.
        let capacity = ((bounds.width() / u - 132.) / 166.).floor().max(1.) as usize;
        Self {
            bounds,
            u,
            capacity,
        }
    }

    pub fn cover_screen(&self, mut screen: Rect) -> Rect {
        // The sleeve occupies the first 73% of its reference screen.
        let available = self.bounds.top() - screen.top() - 8. * self.u;
        screen.set_height(screen.height().min(available / 0.735));
        screen
    }

    fn portrait(&self, column: usize, paged: bool) -> Rect {
        let x = column as f32 * 166. + if paged { 66. } else { 0. };
        let side = self.bounds.height() - 132. * self.u;
        Rect::from_min_size(self.bounds.min + vec2(x, 31.) * self.u, Vec2::splat(side))
    }

    pub fn show(
        &self,
        ctx: &Context,
        id: Id,
        desk: &mut desk::Desk,
        names: &[&str],
        extra: Option<&Extra>,
        enabled: bool,
    ) {
        let u = self.u;
        let pages = names.len().div_ceil(self.capacity);
        let mut page = ctx
            .data(|m| m.get_temp::<usize>(id))
            .unwrap_or(0)
            .min(pages - 1);
        // A painter taken from the film window would intersect its 36%-wide
        // clip rectangle. A separate Area also gives both arrows real hit boxes.
        egui::Area::new(id)
            .fixed_pos(self.bounds.min)
            .default_size(self.bounds.size())
            .constrain(false)
            .fade_in(false)
            .enabled(enabled)
            .show(ctx, |ui| {
                ui.set_min_size(self.bounds.size());
                ui.set_clip_rect(self.bounds.intersect(ctx.screen_rect()));
                let p = ui.painter();
                p.text(
                    self.bounds.min,
                    Align2::LEFT_TOP,
                    desk.t("DISTRIBUTION"),
                    chrome::bold(19. * u),
                    Color::WHITE,
                );
                if pages > 1 {
                    let cy = self.bounds.center().y + 15. * u;
                    for (left, symbol, label, key) in [
                        (true, 7, "Acteurs précédents", Key::ArrowLeft),
                        (false, 10, "Acteurs suivants", Key::ArrowRight),
                    ] {
                        let x = if left {
                            self.bounds.left() + 24. * u
                        } else {
                            self.bounds.right() - 24. * u
                        };
                        let r = Rect::from_center_size(pos2(x, cy), vec2(48., 65.) * u);
                        let active = enabled && if left { page > 0 } else { page + 1 < pages };
                        let response = ui.interact(
                            r,
                            id.with(symbol),
                            if active {
                                Sense::click()
                            } else {
                                Sense::hover()
                            },
                        );
                        let label = desk.t(label);
                        response.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::WidgetType::Button, active, label)
                        });
                        chrome::detail_control(
                            p,
                            &mut desk.art,
                            symbol,
                            r,
                            Color::WHITE,
                            active && (response.hovered() || response.has_focus()),
                            active,
                        );
                        if active
                            && (response.on_hover_text(label).clicked()
                                || (!ctx.wants_keyboard_input()
                                    && ctx
                                        .input_mut(|i| i.consume_key(egui::Modifiers::NONE, key))))
                        {
                            page = if left { page - 1 } else { page + 1 };
                            ctx.request_repaint();
                        }
                    }
                    p.text(
                        self.bounds.right_top(),
                        Align2::RIGHT_TOP,
                        format!("{} / {}", page + 1, pages),
                        FontId::proportional(19. * u),
                        Color::WHITE,
                    );
                }
                ctx.data_mut(|m| m.insert_temp(id, page));
                let first = page * self.capacity;
                for (column, &name) in names.iter().skip(first).take(self.capacity).enumerate() {
                    let index = first + column;
                    let (role, photo) = match extra {
                        Some(info) => (
                            info.roles.get(name).map_or("", String::as_str),
                            info.credits.get(name).map(String::as_str),
                        ),
                        None => (EXAMPLE[index].1, (index == 0).then_some("demo-film-11")),
                    };
                    let r = self.portrait(column, pages > 1);
                    p.circle_filled(r.center(), r.width() / 2., Color::from_white_alpha(34));
                    if let Some((texture, size)) = photo
                        .filter(|_| !desk.home.hide_artwork)
                        .and_then(|key| desk.art.get(ctx, key))
                    {
                        let uv = Vec2::splat(size.min_elem()) / size;
                        p.add(
                            egui::epaint::RectShape::filled(r, r.width() / 2., Color::WHITE)
                                .with_texture(texture, Rect::from_center_size(pos2(0.5, 0.5), uv)),
                        );
                    } else {
                        let initials: String = name
                            .split_whitespace()
                            .filter_map(|s| s.chars().next())
                            .take(2)
                            .collect();
                        p.text(
                            r.center(),
                            Align2::CENTER_CENTER,
                            initials,
                            chrome::bold((29. * u).min(r.width() * 0.45)),
                            Color::WHITE,
                        );
                    }
                    let mut top = r.left_bottom() + vec2(0., 4. * u);
                    for (line, font) in [
                        (name, chrome::bold(19. * u)),
                        (role, FontId::proportional(20. * u)),
                    ] {
                        if line.is_empty() {
                            continue;
                        }
                        let mut job = egui::text::LayoutJob::simple(
                            line.into(),
                            font,
                            Color::WHITE,
                            148. * u,
                        );
                        job.sections[0].format.line_height = Some(22. * u);
                        job.wrap.max_rows = 2;
                        let g = p.layout_job(job);
                        let dy = g.size().y + 4. * u;
                        p.galley(top, g, Color::WHITE);
                        top.y += dy;
                    }
                }
            });
    }
}

#[cfg(test)]
#[path = "../tests/unit/cast.rs"]
mod tests;
