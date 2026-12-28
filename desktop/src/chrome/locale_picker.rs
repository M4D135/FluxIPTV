//! Country and language filter shared by television, films and series.
use eframe::egui::{self, AboveOrBelow, Id, Key, Modifiers, Response, Ui};

fn popup_id() -> Id {
    Id::new("catalog-locale-menu")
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
        m.close_popup();
        false
    })
}

pub fn show(
    ui: &mut Ui,
    button: &Response,
    locale: &mut String,
    totals: &[(&str, usize)],
    label: impl Fn(&str) -> String,
) -> bool {
    let id = popup_id();
    if button.clicked() {
        button.surrender_focus();
        ui.memory_mut(|m| m.toggle_popup(id));
    }
    if !ui.memory(|m| m.is_popup_open(id)) {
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
    let height = (above.max(below) - margin.y - 8.).max(1.);
    let row = ui.spacing().interact_size.y + ui.spacing().item_spacing.y;
    let page = ((height / row).floor() as usize).saturating_sub(1).max(1);

    // Keep navigation separate from the active filter until confirmation.
    let last = totals.len();
    let current = totals
        .iter()
        .position(|&(code, _)| code == locale)
        .map_or(0, |i| i + 1);
    let cursor = if button.clicked() {
        current
    } else {
        ui.data(|d| d.get_temp::<usize>(id))
            .unwrap_or(current)
            .min(last)
    };
    let pressed = |key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
    let destination = if pressed(Key::ArrowDown) {
        Some((cursor + 1).min(last))
    } else if pressed(Key::ArrowUp) {
        Some(cursor.saturating_sub(1))
    } else if pressed(Key::PageDown) {
        Some((cursor + page).min(last))
    } else if pressed(Key::PageUp) {
        Some(cursor.saturating_sub(page))
    } else if pressed(Key::Home) {
        Some(0)
    } else if pressed(Key::End) {
        Some(last)
    } else {
        None
    };
    let cursor = destination.unwrap_or(cursor);
    let reveal = button.clicked() || destination.is_some();
    ui.data_mut(|d| d.insert_temp(id, cursor));
    let accept = !button.clicked() && (pressed(Key::Enter) || pressed(Key::Space));

    let mut changed = false;
    egui::popup::popup_above_or_below_widget(
        ui,
        id,
        button,
        side,
        egui::popup::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_width((button.rect.width() - margin.x).max(1.));
            ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
            egui::ScrollArea::vertical()
                .id_salt("locales")
                .min_scrolled_height(0.)
                .max_height(height)
                .show(ui, |ui| {
                    for (i, (code, count)) in std::iter::once(("", 0))
                        .chain(totals.iter().copied())
                        .enumerate()
                    {
                        let name = label(code);
                        let text = if i == 0 {
                            name
                        } else {
                            format!("{name}  ·  {count}")
                        };
                        let item = ui.selectable_label(cursor == i, text);
                        if reveal && cursor == i {
                            item.scroll_to_me_animation(None, egui::style::ScrollAnimation::none());
                        }
                        if (accept && cursor == i) || (!accept && item.clicked()) {
                            changed = locale != code;
                            code.clone_into(locale);
                            ui.memory_mut(|m| m.close_popup());
                        }
                    }
                });
        },
    );
    // At either end egui leaves the unused wheel delta for a parent scroll
    // area. The category list and programme grid must stay still.
    ui.input_mut(|i| {
        i.smooth_scroll_delta = egui::Vec2::ZERO;
        i.raw_scroll_delta = egui::Vec2::ZERO;
    });
    changed
}

#[cfg(test)]
#[path = "../../tests/unit/locale_picker.rs"]
mod tests;
