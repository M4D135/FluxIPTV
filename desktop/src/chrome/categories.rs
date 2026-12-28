//! The editor acts on provider categories, never on the order of titles.
use super::*;

enum Edit {
    Pin(String),
    Move(usize, usize),
    Reset,
}

impl Dock {
    fn apply_category_edit(&mut self, edit: Edit) {
        let rows = std::mem::take(&mut self.desk.filtered_groups);
        self.desk.edit_preferences(|prefs| match edit {
            Edit::Pin(key) => prefs.pin(key),
            Edit::Move(a, b) => prefs.swap(&rows, a, b),
            Edit::Reset => prefs.reset_order(),
        });
        self.desk.filtered_groups = rows;
    }

    pub(super) fn categories(&mut self, ui: &mut Ui, u: f32, tint: Color, text: Color) -> bool {
        let by = self.desk.home.grouping.for_space(self.desk.space);
        let english = self.desk.home.english;
        let t = |fr, en| if english { en } else { fr };
        let mut edit = None;
        let mut changed = false;
        let provider = by == grouping::By::Provider;
        if !provider {
            self.desk.organizing = false;
        }
        let title = self.desk.t(by.heading());
        if provider && !self.desk.person.active_source.is_empty() {
            ui.horizontal(|ui| {
                let w = 115. * u;
                let width = ui.available_width() - w - ui.spacing().item_spacing.x;
                ui.allocate_ui(egui::vec2(width, 34. * u), |ui| {
                    ui.set_width(width);
                    catalog_ui::section(ui, title, tint, u);
                });
                let caption = if self.desk.organizing {
                    t("Terminé", "Done")
                } else {
                    t("Organiser", "Organize")
                };
                if ui
                    .add_sized(
                        [w, 34. * u],
                        egui::Button::new(RichText::new(caption).font(bold(17. * u)).color(text))
                            .corner_radius(10. * u)
                            .fill(text.gamma_multiply(0.13)),
                    )
                    .clicked()
                {
                    self.desk.organizing = !self.desk.organizing;
                }
            });
        } else {
            catalog_ui::section(ui, title, tint, u);
        }
        let editing = self.desk.organizing;
        let folder = self.desk.art.symbol(ui.ctx(), 39);
        let prefs = self
            .desk
            .locale_slot()
            .and_then(|i| self.desk.preferences(i));
        if editing {
            let reset = egui::Button::new(
                RichText::new(t("Rétablir l’ordre initial", "Restore original order"))
                    .size(18. * u),
            )
            .min_size(egui::vec2(ui.available_width(), 35. * u))
            .corner_radius(9. * u);
            if ui
                .add_enabled(prefs.is_some_and(grouping::Preferences::custom), reset)
                .clicked()
            {
                edit = Some(Edit::Reset);
            }
        }
        let pinned = |key: &str| provider && prefs.is_some_and(|p| p.pinned(key));
        let query = self.desk.search_group.to_lowercase();
        let groups: Vec<_> = self
            .desk
            .filtered_groups
            .iter()
            .enumerate()
            .filter(|(_, row)| row.matches(&query))
            .collect();
        let mut clicked = None;
        egui::ScrollArea::vertical().id_salt("list-cats").show_rows(
            ui,
            49. * u,
            groups.len(),
            |ui, range| {
                for n in range {
                    let (pos, row) = groups[n];
                    let key = &row.key;
                    let pin = pinned(key);
                    let (r, resp) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 49. * u),
                        if editing {
                            egui::Sense::hover()
                        } else {
                            egui::Sense::click()
                        },
                    );
                    let p = ui.painter_at(r);
                    if key == &self.group
                        || resp.hovered()
                        || self.desk.zone == 2 && pos + 1 == self.desk.category
                    {
                        p.rect_filled(r, 10, text.gamma_multiply(0.23));
                    }
                    let icon = r.left_center() + egui::vec2(23. * u, 0.);
                    if editing || pin {
                        p.text(
                            icon,
                            Align2::CENTER_CENTER,
                            if pin { "★" } else { "☆" },
                            bold(24. * u),
                            if pin { Color::GOLD } else { Color::LIGHT_GRAY },
                        );
                        if editing {
                            let star = ui
                                .interact(
                                    Rect::from_center_size(icon, Vec2::splat(44. * u)),
                                    resp.id.with("pin"),
                                    egui::Sense::click(),
                                )
                                .on_hover_text(if pin {
                                    t("Désépingler", "Unpin")
                                } else {
                                    t("Épingler en haut", "Pin to top")
                                });
                            if star.clicked() {
                                edit = Some(Edit::Pin(key.clone()));
                            }
                        }
                    } else if let Some((id, _)) = folder {
                        p.image(
                            id,
                            Rect::from_center_size(icon, egui::vec2(20. * u, 16. * u)),
                            Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                            Color::LIGHT_GRAY,
                        );
                    }
                    let right = if editing {
                        for (step, offset, label, tip) in [
                            (-1, 69., "↑", t("Monter", "Move up")),
                            (1, 23., "↓", t("Descendre", "Move down")),
                        ] {
                            let adjacent = n
                                .checked_add_signed(step)
                                .and_then(|i| groups.get(i))
                                .filter(|(_, other)| pinned(&other.key) == pin);
                            let center = r.right_center() - egui::vec2(offset * u, 0.);
                            let box_rect = Rect::from_center_size(center, Vec2::splat(42. * u));
                            let color = if let Some(&(to, _)) = adjacent {
                                let arrow = ui
                                    .interact(box_rect, resp.id.with(step), egui::Sense::click())
                                    .on_hover_text(tip);
                                p.rect_filled(
                                    box_rect,
                                    8,
                                    text.gamma_multiply(if arrow.hovered() { 0.32 } else { 0.12 }),
                                );
                                if arrow.clicked() {
                                    edit = Some(Edit::Move(pos, to));
                                }
                                text
                            } else {
                                Color::from_white_alpha(55)
                            };
                            p.text(center, Align2::CENTER_CENTER, label, bold(23. * u), color);
                        }
                        94. * u
                    } else {
                        p.text(
                            r.right_center() - egui::vec2(10. * u, 0.),
                            Align2::RIGHT_CENTER,
                            catalog_ui::count(row.count),
                            FontId::proportional(16. * u),
                            Color::LIGHT_GRAY,
                        )
                        .width()
                            + 19. * u
                    };
                    let width = r.width() - 44. * u - right;
                    Line {
                        size: 21. * u,
                        weight: 0.,
                        tracking: 0.,
                    }
                    .paint(
                        &p,
                        r.left_center() + egui::vec2(44. * u, 0.),
                        Align2::LEFT_CENTER,
                        &row.label,
                        Color::WHITE,
                        width,
                    );
                    if !editing && resp.clicked() {
                        clicked = Some((pos, key.clone()));
                    }
                    if editing || row.label.chars().count() as f32 * 12. * u > width {
                        resp.on_hover_text(&row.label);
                    }
                }
            },
        );
        if let Some((pos, key)) = clicked {
            if self.group == key {
                self.group.clear();
                self.desk.category = 0;
            } else {
                self.group = key;
                self.desk.category = pos + 1;
            }
            changed = true;
        }
        if let Some(edit) = edit {
            self.apply_category_edit(edit);
            changed = true;
        }
        changed
    }
}
