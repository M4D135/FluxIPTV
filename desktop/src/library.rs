//! Home tiles reference the currently authorised catalogue. No mock titles
//! or made-up progress are displayed when the library is empty.
use super::*;
use egui::{vec2, Align2, FontId, Rect, Sense};

impl Dock {
    pub(super) fn library_page(&mut self, ui: &mut Ui) {
        let r = ui.ctx().screen_rect();
        let k = chrome::unit(r.size());
        let w = (r.width() - 144. * k).max(64.);
        let left = r.left() + 72. * k;
        let y = r.top() + 116. * k;
        let p = ui.painter().clone();
        let en = self.desk.home.english;
        let mut open = None;
        let mut highlight = None;
        p.text(
            egui::pos2(left, y),
            Align2::LEFT_TOP,
            if en { "Library" } else { "Bibliothèque" },
            chrome::bold(54. * k),
            Color::WHITE,
        );
        if !self.desk.person.child {
            let area =
                Rect::from_min_size(egui::pos2(r.right() - 391. * k, y), vec2(319., 63.) * k);
            let add = ui
                .interact(area, ui.id().with("add-library"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let text = if en {
                "+  Add a source"
            } else {
                "+  Ajouter une source"
            };
            add.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));
            if !self.desk.home.disable_glass {
                liquid::Glass::plate(self.liquid.as_ref(), &p, area, 32. * k);
            }
            p.rect_filled(
                area,
                32. * k,
                Color::from_white_alpha(if add.hovered() || add.has_focus() {
                    65
                } else {
                    28
                }),
            );
            p.text(
                area.center(),
                Align2::CENTER_CENTER,
                text,
                chrome::bold(22. * k),
                Color::WHITE,
            );
            if add.clicked() {
                self.loading_form = true;
                self.desk.bar = false;
                self.draft = Default::default();
                self.desk.updating = None;
                self.notice.clear();
                return;
            }
        }
        let row = self.desk.featured[0].clone();
        let split = self.desk.resume_tiles.min(row.len());
        let bottom = self
            .desk
            .dock_rect
            .map_or(r.bottom() - 196. * k, |b| b.top() - 56. * k)
            .min(ui.clip_rect().bottom());
        let height = (bottom - y - 68. * k).max(24.);
        let u = k.min(height / 620.);
        let mut top = y + 70. * k;
        let live = self.desk.home_rows[0].is_empty();
        for (resume, items) in [(true, &row[..split]), (false, &row[split..])] {
            if items.is_empty() {
                continue;
            }
            let title = match (resume, live, en) {
                (true, _, true) => "Continue watching",
                (true, _, false) => "À reprendre",
                (_, true, true) => "Live TV",
                (_, true, false) => "Télévision",
                (_, _, true) => "Recently added",
                _ => "Ajouts récents",
            };
            p.text(
                egui::pos2(left, top),
                Align2::LEFT_TOP,
                title,
                chrome::bold(30. * u),
                Color::WHITE,
            );
            top += 47. * u;
            let wide = resume || live;
            let cols = if wide { 4 } else { 8 };
            let gap = 22. * u;
            let cw = (w + gap) / cols as f32 - gap;
            let ch = if wide {
                187. * u
            } else {
                (cw * 1.5).min(311. * u)
            };
            for (n, &i) in items.iter().take(cols).enumerate() {
                let area = Rect::from_min_size(
                    egui::pos2(left + n as f32 * (cw + gap), top),
                    vec2(cw, ch),
                );
                let tile = ui
                    .interact(area, ui.id().with(("library-tile", i)), Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                let active = tile.hovered()
                    || tile.has_focus()
                    || (!self.desk.bar && self.desk.home_focus == Some(i));
                self.sleeve(ui, i, area, active, None);
                let item = &self.catalog.items[i];
                tile.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &item.title)
                });
                if resume {
                    let caption =
                        Rect::from_min_max(area.left_bottom() - vec2(0., 56. * u), area.max);
                    p.rect_filled(caption, 5. * u, Color::from_black_alpha(195));
                    p.with_clip_rect(caption).text(
                        caption.left_center() + vec2(14. * u, 0.),
                        Align2::LEFT_CENTER,
                        &item.title,
                        FontId::proportional(22. * u),
                        Color::WHITE,
                    );
                    let progress = self.desk.resume_progress[n];
                    if progress > 0. {
                        p.rect_filled(
                            Rect::from_min_size(
                                caption.left_bottom() - vec2(0., 5. * u),
                                vec2(cw * progress, 5. * u),
                            ),
                            3.,
                            MINT,
                        );
                    }
                }
                if tile.hovered() {
                    highlight = Some(i)
                }
                if tile.clicked() {
                    open = Some(i)
                }
            }
            top += ch + 21. * u;
        }
        if self.desk.bar {
            self.desk.home_focus = highlight
        }
        if let Some(i) = open {
            self.show_title(ui.ctx(), i)
        }
    }
}
