use super::*;
use egui::{vec2, Context, Event, MouseWheelUnit, Pos2, Rect, Vec2};

struct Window {
    ctx: Context,
    screen: Rect,
    button: Rect,
    locale: String,
    labels: Vec<(String, Pos2)>,
    changes: usize,
}

impl Window {
    fn open(height: f32, top: f32) -> Self {
        let mut window = Self {
            ctx: Context::default(),
            screen: Rect::from_min_size(Pos2::ZERO, vec2(940., height)),
            button: Rect::from_min_size(egui::pos2(16., top), vec2(164., 28.)),
            locale: String::new(),
            labels: Vec::new(),
            changes: 0,
        };
        window.frame(vec![]);
        window.click(window.button.center());
        window.idle(5);
        assert!(window.opened());
        let area = window.popup();
        assert!(window.screen.contains_rect(area), "{area:?}");
        assert!(area.height() > 100.);
        assert!(window.row("All").is_some());
        assert!(window.row("L120").is_none());
        window
    }

    fn opened(&self) -> bool {
        self.ctx.memory(|m| m.is_popup_open(popup_id()))
    }

    fn popup(&self) -> Rect {
        self.ctx.memory(|m| m.area_rect(popup_id()).unwrap())
    }

    fn frame(&mut self, events: Vec<Event>) {
        let codes: Vec<_> = (1..=120).map(|i| format!("L{i:03}")).collect();
        let totals: Vec<_> = codes.iter().map(|s| (s.as_str(), 23)).collect();
        let input = egui::RawInput {
            screen_rect: Some(self.screen),
            events,
            ..Default::default()
        };
        let output = self.ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let button = ui.put(self.button, egui::Button::new("Filter"));
                let changed = show(ui, &button, &mut self.locale, &totals, |code| {
                    if code.is_empty() {
                        "All".into()
                    } else {
                        code.into()
                    }
                });
                self.changes += usize::from(changed);
                let grid = egui::ScrollArea::vertical()
                    .id_salt("grid")
                    .show(ui, |ui| ui.add_space(4000.));
                assert_eq!(grid.state.offset.y, 0., "the background grid moved");
            });
        });
        self.labels = output
            .shapes
            .into_iter()
            .filter_map(|s| {
                if let egui::Shape::Text(t) = s.shape {
                    let pos = t.pos + t.galley.size() * 0.5;
                    if s.clip_rect.contains(pos) {
                        return Some((t.galley.text().to_owned(), pos));
                    }
                }
                None
            })
            .collect();
    }

    fn row(&self, name: &str) -> Option<Pos2> {
        self.labels
            .iter()
            .find(|(label, _)| label.starts_with(name))
            .map(|(_, pos)| *pos)
    }

    fn idle(&mut self, frames: usize) {
        for _ in 0..frames {
            self.frame(vec![]);
        }
    }

    fn click(&mut self, pos: Pos2) {
        for pressed in [true, false] {
            self.frame(vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ]);
        }
    }

    fn wheel(&mut self, pos: Pos2, unit: MouseWheelUnit, y: f32) {
        self.frame(vec![
            Event::PointerMoved(pos),
            Event::MouseWheel {
                unit,
                delta: Vec2::new(0., y),
                modifiers: Modifiers::NONE,
            },
        ]);
        self.idle(45);
    }

    fn key(&mut self, key: Key) {
        self.frame(
            [true, false]
                .into_iter()
                .map(|pressed| Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                })
                .collect(),
        );
        self.idle(3);
    }
}

#[test]
fn wheel_and_trackpad_reach_the_last_row_without_moving_the_grid() {
    for h in [510., 720.] {
        let mut w = Window::open(h, 172.);
        let pos = w.popup().center();
        assert!(w.popup().top() >= w.button.bottom() - 1.);
        w.wheel(pos, MouseWheelUnit::Line, -6.);
        assert!(w.row("All").is_none());
        w.wheel(pos, MouseWheelUnit::Point, -4000.);
        let end = w.row("L120").expect("last country reachable");
        w.wheel(pos, MouseWheelUnit::Point, -20.);
        w.wheel(egui::pos2(600., h - 75.), MouseWheelUnit::Line, -3.);
        w.click(end);
        assert_eq!(w.locale, "L120");
        assert_eq!(w.changes, 1);
        assert!(!w.opened());
    }
}

#[test]
fn keyboard_reveals_both_ends_and_confirms_or_cancels_the_language() {
    for h in [510., 720.] {
        let mut w = Window::open(h, h - 90.);
        assert!(w.popup().bottom() <= w.button.top() + 1.);
        w.key(Key::End);
        assert!(w.row("L120").is_some());
        w.key(Key::ArrowUp);
        w.key(Key::Enter);
        assert_eq!(w.locale, "L119");
        assert!(!w.opened());
        w.click(w.button.center());
        w.idle(3);
        assert!(w.row("L119").is_some());
        w.key(Key::Home);
        assert!(w.row("All").is_some());
        w.key(Key::Escape);
        assert_eq!(w.locale, "L119");
        assert!(!w.opened());
        w.click(w.button.center());
        w.key(Key::Home);
        w.key(Key::ArrowDown);
        w.key(Key::Enter);
        assert_eq!(w.locale, "L001");
        assert_eq!(w.changes, 2);
    }
}

#[test]
fn resize_preserves_the_list_and_outside_click_discards_navigation() {
    let mut w = Window::open(720., 282.);
    w.wheel(w.popup().center(), MouseWheelUnit::Line, -12.);
    assert!(w.row("All").is_none());
    w.key(Key::Home);
    assert!(w.row("All").is_some());
    w.screen.max.y = 510.;
    w.idle(5);
    assert!(w.screen.contains_rect(w.popup()));
    assert!(w.popup().bottom() <= w.button.top() + 1.);
    w.key(Key::PageDown);
    w.key(Key::PageUp);
    w.key(Key::End);
    assert!(w.row("L120").is_some());
    w.click(egui::pos2(460., 460.));
    assert!(!w.opened());
    assert_eq!(w.changes, 0);
    assert_eq!(w.locale, "");
}

#[test]
fn dragging_the_scroll_bar_does_not_close_or_change_the_filter() {
    let mut w = Window::open(510., 175.);
    w.idle(20);
    let frame = egui::Frame::popup(&w.ctx.style()).total_margin().sum() * 0.5;
    let rect = w.popup().shrink2(frame);
    let x = rect.right() - egui::style::ScrollStyle::solid().bar_width * 0.5;
    let start = egui::pos2(x, rect.top() + 5.);
    let end = egui::pos2(x, rect.bottom() - 1.);
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    w.frame(vec![Event::PointerMoved(start), button(start, true)]);
    w.frame(vec![Event::PointerMoved(end)]);
    w.frame(vec![button(end, false)]);
    w.idle(3);
    assert!(w.opened());
    assert!(w.row("L120").is_some());
    assert_eq!(w.changes, 0);
}

#[test]
fn leaving_the_catalogue_releases_keyboard_shortcuts() {
    let w = Window::open(510., 175.);
    assert!(locale_picker_open(&w.ctx));
    let _ = w.ctx.run(Default::default(), |_| {});
    assert!(!locale_picker_open(&w.ctx));
    assert!(!w.opened());
    let other = Id::new("unrelated-menu");
    w.ctx.memory_mut(|m| m.open_popup(other));
    assert!(!locale_picker_open(&w.ctx));
    assert!(w.ctx.memory(|m| m.is_popup_open(other)));
}
