use super::*;

fn frame(ctx: &Context, dock: &mut Dock, events: Vec<egui::Event>) -> egui::FullOutput {
    let mut input = egui::RawInput {
        // A 1280 × 720 laptop at 125% uses 1024 × 576 logical points.
        screen_rect: Some(Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1024., 576.),
        )),
        events,
        ..Default::default()
    };
    input
        .viewports
        .get_mut(&egui::ViewportId::ROOT)
        .unwrap()
        .native_pixels_per_point = Some(1.25);
    ctx.run(input, |ctx| {
        dock.draw_dock(ctx);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.inner_margin(egui::Margin {
                left: 23,
                right: 23,
                top: 23,
                bottom: 0,
            }))
            .show(ctx, |ui| dock.catalog_screen(ui));
    })
}

fn label(frame: &egui::FullOutput, label: &str) -> (Rect, Rect) {
    frame
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == label => {
                Some((Rect::from_min_size(t.pos, t.galley.size()), s.clip_rect))
            }
            _ => None,
        })
        .max_by(|a, b| a.0.bottom().total_cmp(&b.0.bottom()))
        .unwrap_or_else(|| panic!("{label} absent"))
}

fn movies(ctx: &Context, across: bool) -> Dock {
    let mut dock = Dock::new(ctx);
    dock.catalog.items = (0..36)
        .map(|i| Item {
            id: format!("item-{i}"),
            title: format!("N{i}"),
            group: "APPLE+ MOVIES".into(),
            kind: Kind::Movie,
            ..Default::default()
        })
        .collect();
    dock.desk.index(&dock.catalog);
    dock.go(2);
    dock.results = (0..36).collect();
    dock.desk.bar = false;
    dock.desk.zone = 0;
    dock.desk.home.grid = true;
    dock.desk.home.display = 0;
    dock.desk.home.hide_bar = false;
    dock.desk.home.horizontal = across;
    dock.desk.home.show_titles = true;
    dock.desk.home.zoom = 4;
    dock
}

#[test]
fn permanent_dock_keeps_two_rows_and_wheel_reaches_last_movie_on_both_axes() {
    for (across, delta) in [
        (false, egui::vec2(0., -2400.)),
        (true, egui::vec2(0., -2400.)),
        (true, egui::vec2(-2400., 0.)),
    ] {
        let ctx = Context::default();
        let mut dock = movies(&ctx, across);
        frame(&ctx, &mut dock, vec![]);
        let rest = frame(&ctx, &mut dock, vec![]);
        let span = dock.desk.columns;
        assert!(span >= 2);
        let first = label(&rest, "N0").0;
        let below = if across { 1 } else { span };
        let (second, clip) = label(&rest, &format!("N{below}"));
        assert!(second.top() > first.bottom());
        assert!(clip.expand(1.).contains_rect(second), "{second:?} {clip:?}");

        frame(
            &ctx,
            &mut dock,
            vec![egui::Event::PointerMoved(first.center())],
        );
        frame(
            &ctx,
            &mut dock,
            vec![egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta,
                modifiers: Default::default(),
            }],
        );
        for _ in 0..5 {
            frame(&ctx, &mut dock, vec![]);
        }
        let end = frame(&ctx, &mut dock, vec![]);
        let (last, clip) = label(&end, "N35");
        assert!(clip.expand(1.).contains_rect(last), "{last:?} {clip:?}");
        assert_eq!(dock.desk.home.horizontal, across);
        assert_ne!(dock.desk.cursor, 35);
    }
}

#[test]
fn page_keys_keep_the_last_partial_page_reachable() {
    for across in [false, true] {
        let ctx = Context::default();
        let mut dock = movies(&ctx, across);
        frame(&ctx, &mut dock, vec![]);
        let press = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        };
        for (key, target) in [(Key::PageDown, 35), (Key::PageUp, 0)] {
            for _ in 0..4 {
                frame(&ctx, &mut dock, vec![press(key)]);
            }
            assert_eq!(dock.desk.cursor, target);
            let out = frame(&ctx, &mut dock, vec![]);
            let (last, clip) = label(&out, &format!("N{target}"));
            assert!(clip.expand(1.).contains_rect(last));
        }
    }
}

#[test]
fn last_row_stays_visible_when_hover_magnifies_each_dock_edge() {
    for space in 1..=3 {
        for edge in 0..4 {
            for across in [false, true] {
                let ctx = Context::default();
                let mut d = Dock::new(&ctx);
                d.catalog.items = (0..53)
                    .map(|i| Item {
                        id: format!("item-{i}"),
                        title: format!("N{i}"),
                        group: format!("G{i}"),
                        kind: match space {
                            1 => Kind::Live,
                            2 => Kind::Movie,
                            _ => Kind::Series,
                        },
                        ..Default::default()
                    })
                    .collect();
                d.desk.index(&d.catalog);
                d.go(space);
                d.results = (0..53).collect();
                d.desk.home.horizontal = across;
                d.desk.home.edge = edge;
                d.desk.home.show_titles = true;
                d.desk.home.zoom = 4;
                d.desk.cursor = 52;
                d.desk.jump = true;
                let _ = frame(&ctx, &mut d, vec![]);
                let rest = frame(&ctx, &mut d, vec![]);
                assert_eq!(rest.pixels_per_point, 1.25);
                let name = if space == 1 { "G52" } else { "N52" };
                let (last, clip) = label(&rest, name);
                let (films, _) = label(&rest, "Films");
                let zoom = frame(
                    &ctx,
                    &mut d,
                    vec![egui::Event::PointerMoved(films.center())],
                );
                let (raised, _) = label(&zoom, "Films");
                let (after, after_clip) = label(&zoom, name);
                assert!(
                    raised.height() > films.height(),
                    "{space} / {edge} / {across} magnification"
                );
                assert_eq!(last, after);
                assert_eq!(clip, after_clip);
                assert!(
                    clip.expand(1.).contains_rect(last),
                    "{space} / {edge} / {across} {last:?}, {clip:?}"
                );
                assert!(
                    !raised.intersects(clip),
                    "{space} / {edge} / {across} {raised:?}, {clip:?}"
                );
            }
        }
    }
}
