//! Country and language filter shared by television, films and series.
use dock_core::discovery::fold;
use eframe::egui::{self, pos2, vec2, AboveOrBelow, Color32, Id, Key, Modifiers, Response, Ui};
use std::collections::BTreeSet;

pub(super) fn popup_id() -> Id {
    Id::new("catalog-locale-menu")
}

#[derive(Clone, Default)]
struct Menu {
    query: String,
    cursor: usize,
}

fn close(ui: &Ui) {
    ui.memory_mut(|m| {
        m.surrender_focus(popup_id().with("search"));
        m.close_popup();
    });
}

// The dock can change views before the catalogue gets a chance to handle
// an outside click. Do not leave an invisible menu owning keyboard input.
pub(crate) fn locale_picker_open(ctx: &egui::Context) -> bool {
    let id = popup_id();
    ctx.memory_mut(|m| {
        if !m.is_popup_open(id) {
            return false;
        }
        if m.areas()
            .is_visible(&egui::LayerId::new(egui::Order::Foreground, id))
        {
            return true;
        }
        m.surrender_focus(id.with("search"));
        m.close_popup();
        false
    })
}

fn toggle(locale: &mut BTreeSet<String>, code: &str) -> bool {
    if code.is_empty() {
        let changed = !locale.is_empty();
        locale.clear();
        return changed;
    }
    if !locale.remove(code) {
        locale.insert(code.to_owned());
    }
    true
}

// Like LiveCountryPicker, keep the focus frame distinct from the checkmark.
// The entire row acts as one checkbox, including the code and the indicator.
fn row(ui: &mut Ui, height: f32, text: &str, code: &str, checked: bool, focused: bool) -> Response {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), checked, text)
    });
    if ui.is_rect_visible(rect) {
        let paint = ui.painter_at(rect);
        let hot = focused || response.hovered() || response.has_focus();
        let ink = ui.visuals().text_color();
        let accent = if ui.visuals().dark_mode {
            Color32::from_rgb(63, 209, 250)
        } else {
            Color32::from_rgb(0, 100, 150)
        };
        let fill = ink.gamma_multiply(if hot {
            0.19
        } else if checked {
            0.11
        } else {
            0.055
        });
        paint.rect_filled(rect, 9., fill);
        if hot {
            paint.rect_stroke(
                rect,
                9.,
                (1.5, ui.visuals().selection.stroke.color),
                egui::StrokeKind::Inside,
            );
        }

        let center = rect.right_center() - vec2(18., 0.);
        if checked {
            paint.circle_filled(center, 8., accent);
            let mark = if ui.visuals().dark_mode {
                Color32::BLACK
            } else {
                Color32::WHITE
            };
            paint.add(egui::Shape::line(
                vec![
                    center + vec2(-4., 0.),
                    center + vec2(-1., 3.),
                    center + vec2(4., -3.),
                ],
                (1.8, mark),
            ));
        } else {
            paint.circle_stroke(center, 7.5, (1.4, ink.gamma_multiply(0.55)));
        }

        let mut right = center.x - 16.;
        if !matches!(code, "" | "unclassified") && rect.width() > 200. {
            let code = paint.text(
                pos2(right, center.y),
                egui::Align2::RIGHT_CENTER,
                code,
                egui::TextStyle::Small.resolve(ui.style()),
                ink.gamma_multiply(0.8),
            );
            right = code.left() - 9.;
        }
        let mut job = egui::text::LayoutJob::simple_singleline(
            text.to_owned(),
            egui::TextStyle::Button.resolve(ui.style()),
            ink,
        );
        job.wrap.max_width = (right - rect.left() - 11.).max(1.);
        job.wrap.max_rows = 1;
        let galley = paint.layout_job(job);
        paint.galley(
            pos2(rect.left() + 11., center.y - galley.size().y * 0.5),
            galley,
            ink,
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn show(
    ui: &mut Ui,
    button: &Response,
    locale: &mut BTreeSet<String>,
    totals: &[(&str, usize)],
    label: impl Fn(&str) -> String,
) -> bool {
    let id = popup_id();
    let search = id.with("search");
    let opening = button.clicked();
    if opening {
        button.surrender_focus();
        ui.memory_mut(|m| m.toggle_popup(id));
    }
    if !ui.memory(|m| m.is_popup_open(id)) {
        ui.memory_mut(|m| m.surrender_focus(search));
        return false;
    }
    if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        close(ui);
        return false;
    }

    let screen = ui.ctx().screen_rect();
    let above = button.rect.top() - screen.top();
    let below = screen.bottom() - button.rect.bottom();
    let side = if below >= above {
        AboveOrBelow::Below
    } else {
        AboveOrBelow::Above
    };
    let margin = egui::Frame::popup(ui.style()).total_margin().sum();
    let height = (above.max(below) - margin.y - 8.).clamp(1., 560.);
    let width = (button.rect.width().max(320.).min(screen.width() - 8.) - margin.x).max(1.);
    let mut changed = false;
    egui::popup::popup_above_or_below_widget(
        ui,
        id,
        button,
        side,
        egui::popup::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            changed = contents(
                ui,
                locale,
                totals,
                label,
                opening,
                vec2(width, height),
                false,
            );
        },
    );
    if !ui.memory(|m| m.is_popup_open(id)) {
        ui.memory_mut(|m| m.surrender_focus(search));
    }
    changed
}

/// On a desktop the picker replaces the sidebar. Keep the compact popup
/// for toolbars where there is no dedicated column.
pub(super) fn column(
    ui: &mut Ui,
    locale: &mut BTreeSet<String>,
    totals: &[(&str, usize)],
    label: impl Fn(&str) -> String,
) -> bool {
    let id = popup_id();
    let bounds = ui.available_rect_before_wrap();
    let opening = !ui.memory(|m| {
        m.areas()
            .is_visible(&egui::LayerId::new(egui::Order::Foreground, id))
    });
    if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        || ui.input(|i| {
            i.pointer.any_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| !bounds.contains(p))
        })
    {
        close(ui);
        ui.ctx().request_repaint();
        return false;
    }
    ui.allocate_space(bounds.size());
    egui::Area::new(id)
        .order(egui::Order::Foreground)
        .fixed_pos(bounds.min)
        .movable(false)
        .show(ui.ctx(), |ui| {
            ui.set_max_size(bounds.size());
            ui.set_clip_rect(bounds);
            contents(ui, locale, totals, label, opening, bounds.size(), true)
        })
        .inner
}

fn contents(
    ui: &mut Ui,
    locale: &mut BTreeSet<String>,
    totals: &[(&str, usize)],
    label: impl Fn(&str) -> String,
    opening: bool,
    size: egui::Vec2,
    sidebar: bool,
) -> bool {
    let id = popup_id();
    let search = id.with("search");
    let (width, height) = (size.x, size.y);
    let all = label("");
    let english = all.starts_with("All");
    let mut menu = if opening {
        Menu {
            cursor: totals
                .iter()
                .position(|&(code, _)| locale.contains(code))
                .map_or(0, |i| i + 1),
            ..Default::default()
        }
    } else {
        ui.data(|d| d.get_temp::<Menu>(id)).unwrap_or_default()
    };
    let mut changed = false;
    ui.set_width(width);
    let top = ui.cursor().top();
    let pressed = |key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
    let editing = !menu.query.is_empty() && ui.memory(|m| m.has_focus(search));
    let navigation = [
        Key::ArrowDown,
        Key::ArrowUp,
        Key::PageDown,
        Key::PageUp,
        Key::Home,
        Key::End,
    ]
    .into_iter()
    .find(|&key| (!editing || !matches!(key, Key::Home | Key::End)) && pressed(key));
    let accept = !opening && (pressed(Key::Enter) || !editing && pressed(Key::Space));
    if navigation.is_some() || accept {
        ui.memory_mut(|m| m.surrender_focus(search));
    } else if opening
        || ui.input(|i| {
            i.events
                .iter()
                .any(|e| matches!(e, egui::Event::Text(_) | egui::Event::Paste(_)))
        })
    {
        ui.memory_mut(|m| m.request_focus(search));
    }
    if sidebar {
        let name = match all.as_str() {
            "Tous les pays" => "Pays",
            "All countries" => "Country",
            _ if english => "Language",
            _ => "Langue",
        };
        ui.horizontal(|ui| {
            if ui
                .button(egui::RichText::new(format!("‹  {name}")).strong().size(17.))
                .clicked()
            {
                close(ui);
            }
            if totals.len() <= 6 && menu.query.is_empty() {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_sized(vec2(28., 26.), egui::Button::new("×"))
                        .on_hover_text(if english { "Close" } else { "Fermer" })
                        .clicked()
                    {
                        close(ui);
                    }
                });
            }
        });
    } else if height >= 170. {
        ui.heading(match all.as_str() {
            "Tous les pays" => "Rechercher un pays",
            "All countries" => "Search countries",
            _ if english => "Search languages",
            _ => "Rechercher une langue",
        });
    }
    let edited = if sidebar && totals.len() <= 6 && menu.query.is_empty() {
        false
    } else {
        ui.horizontal(|ui| {
            let input = ui.add_sized(
                vec2((width - 40.).max(1.), 26.),
                egui::TextEdit::singleline(&mut menu.query)
                    .id(search)
                    .hint_text(if english { "Search" } else { "Rechercher" }),
            );
            if ui
                .add_sized(vec2(28., 26.), egui::Button::new("×"))
                .on_hover_text(if english { "Close" } else { "Fermer" })
                .clicked()
            {
                close(ui);
            }
            input.changed()
        })
        .inner
    };
    let query = fold(menu.query.trim());
    let mut rows = Vec::with_capacity(totals.len() + 1);
    if query.is_empty() {
        rows.push(("", all, totals.iter().map(|(_, n)| n).sum()));
    }
    for &(code, count) in totals {
        let name = label(code);
        if query.is_empty() || fold(&name).contains(&query) || fold(code).contains(&query) {
            rows.push((code, name, count));
        }
    }

    let room = (height - (ui.cursor().top() - top)).max(1.);
    let row_height = if sidebar {
        (width * 0.15).clamp(28., 48.)
    } else if room < 150. {
        27.
    } else {
        36.
    };
    ui.spacing_mut().item_spacing.y = 3.;
    let page = ((room / (row_height + 3.)).floor() as usize)
        .saturating_sub(1)
        .max(1);
    let last = rows.len().saturating_sub(1);
    if edited {
        menu.cursor = 0;
    }
    menu.cursor = match navigation {
        Some(Key::ArrowDown) => menu.cursor + 1,
        Some(Key::ArrowUp) => menu.cursor.saturating_sub(1),
        Some(Key::PageDown) => menu.cursor + page,
        Some(Key::PageUp) => menu.cursor.saturating_sub(page),
        Some(Key::Home) => 0,
        Some(Key::End) => last,
        _ => menu.cursor,
    }
    .min(last);
    let reveal = opening || edited || navigation.is_some();
    ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
    egui::ScrollArea::vertical()
        .id_salt("locales")
        // A mouse click can arrive in the same frame as the pointer
        // moves to another checkbox. Do not pan the list on that move.
        .drag_to_scroll(ui.input(|i| i.any_touches()))
        .auto_shrink([false, false])
        .min_scrolled_height(0.)
        .max_height(room)
        .show(ui, |ui| {
            if rows.is_empty() {
                ui.weak(if english {
                    "No results"
                } else {
                    "Aucun résultat"
                });
            }
            for (i, (code, name, count)) in rows.into_iter().enumerate() {
                let checked = if code.is_empty() {
                    locale.is_empty()
                } else {
                    locale.contains(code)
                };
                let item = row(
                    ui,
                    row_height,
                    &format!("{name}  ·  {count}"),
                    code,
                    checked,
                    menu.cursor == i,
                );
                if reveal && menu.cursor == i {
                    item.scroll_to_me_animation(None, egui::style::ScrollAnimation::none());
                }
                if (accept && menu.cursor == i) || (!accept && item.clicked()) {
                    menu.cursor = i;
                    changed |= toggle(locale, code);
                    ui.ctx().request_repaint();
                }
            }
        });
    ui.data_mut(|d| d.insert_temp(id, menu));
    // Never scroll the catalogue underneath the menu at the ends of the list.
    ui.input_mut(|i| {
        i.smooth_scroll_delta = egui::Vec2::ZERO;
        i.raw_scroll_delta = egui::Vec2::ZERO;
    });
    changed
}

#[cfg(test)]
#[path = "../../tests/unit/locale_picker.rs"]
mod tests;
