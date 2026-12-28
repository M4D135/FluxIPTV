use super::*;

fn frame(ctx: &Context, size: Vec2, events: Vec<egui::Event>) -> egui::FullOutput {
    let mut desk = desk::Desk::default();
    desk.home.hide_artwork = true;
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
        events,
        ..Default::default()
    };
    ctx.run(input, |ctx| {
        let strip = Strip::new(ctx.screen_rect());
        strip.show(ctx, Id::new("credits"), &mut desk, &demo(true), None, true);
    })
}

#[test]
fn full_cast_stays_between_cover_and_hints_at_laptop_and_tv_sizes() {
    for physical in [
        vec2(810., 510.),
        vec2(1280., 720.),
        vec2(1440., 900.),
        vec2(1920., 1080.),
        vec2(3840., 2160.),
    ] {
        for zoom in [1., 1.25, 1.6] {
            let size = physical / zoom;
            let screen = Rect::from_min_size(egui::Pos2::ZERO, size);
            let strip = Strip::new(screen);
            assert!(strip.cover_screen(screen).height() * 657.5 / 900. < strip.bounds.top());
            assert!(strip.bounds.bottom() < screen.bottom() - 60. * chrome::unit(size));
            let ctx = Context::default();
            frame(&ctx, size, vec![]);
            let output = frame(&ctx, size, vec![]);
            let mut photos = 0;
            let mut lines = 0;
            for clipped in output.shapes {
                match clipped.shape {
                    egui::Shape::Circle(c) => {
                        let rect = Rect::from_center_size(c.center, Vec2::splat(c.radius * 2.));
                        assert!(clipped.clip_rect.contains_rect(rect), "{size:?} {rect:?}");
                        assert!(rect.right() < strip.bounds.right() - 48. * strip.u);
                        photos += 1;
                    }
                    egui::Shape::Text(t)
                        if EXAMPLE
                            .iter()
                            .any(|&(n, r)| [n, r].contains(&t.galley.text())) =>
                    {
                        assert!(t.galley.rows.len() <= 2);
                        let text = t.visual_bounding_rect();
                        assert!(
                            clipped.clip_rect.expand(1.).contains_rect(text),
                            "{size:?} {text:?} {}",
                            t.galley.text()
                        );
                        lines += 1;
                    }
                    _ => {}
                }
            }
            assert_eq!(photos, strip.capacity);
            assert_eq!(lines, 2 * photos);
            if size.x >= 810. {
                assert!(photos >= 5);
            }
        }
    }
}

#[test]
fn page_buttons_and_keys_display_the_credits_after_the_fifth_actor() {
    let size = vec2(1920., 1080.);
    let ctx = Context::default();
    frame(&ctx, size, vec![]);
    frame(&ctx, size, vec![]);
    let row = Strip::new(ctx.screen_rect());
    let pos = pos2(row.bounds.right() - 24., row.bounds.center().y + 15.);
    let click = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    frame(
        &ctx,
        size,
        vec![egui::Event::PointerMoved(pos), click(true)],
    );
    let last = frame(&ctx, size, vec![click(false)]);
    let seen = |frame: &egui::FullOutput, name: &str| {
        frame
            .shapes
            .iter()
            .any(|s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.text()==name))
    };
    assert!(seen(&last, EXAMPLE[15].0) && seen(&last, EXAMPLE[15].1));
    assert!(!seen(&last, EXAMPLE[0].0));
    let back = egui::Event::Key {
        key: Key::ArrowLeft,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    };
    let first = frame(&ctx, size, vec![back]);
    assert!(seen(&first, EXAMPLE[4].0) && seen(&first, EXAMPLE[5].0));
}
