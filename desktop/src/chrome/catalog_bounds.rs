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
            .show(ctx, |ui| {
                if dock.desk.space == 5 {
                    dock.stars(ui)
                } else {
                    dock.catalog_screen(ui)
                }
            });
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

fn click(ctx: &Context, dock: &mut Dock, text: &str) {
    frame(ctx, dock, vec![]);
    let pos = label(&frame(ctx, dock, vec![]), text).0.center();
    frame(ctx, dock, vec![egui::Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        frame(
            ctx,
            dock,
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            }],
        );
    }
}

fn select_code(ctx: &Context, dock: &mut Dock, from: &str, choices: &[&str]) {
    click(ctx, dock, from);
    for &to in choices {
        click(ctx, dock, to);
        assert!(dock.desk.changed, "{to} should trigger a profile save");
        dock.save_library();
    }
    click(ctx, dock, "×");
}

#[test]
fn catalog_filters_survive_restart() {
    // Separate processes isolate the real household file and all in-memory navigation state.
    let Ok(step) = std::env::var("DOCK_TEST_FILTER_STEP") else {
        let dir = tempfile::tempdir().unwrap();
        for step in ["choose", "clear", "check"] {
            let result = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "chrome::catalog_bounds::catalog_filters_survive_restart",
                ])
                .env("APPDATA", dir.path())
                .current_dir(dir.path())
                .env("DOCK_TEST_FILTER_STEP", step)
                .output()
                .unwrap();
            let log = String::from_utf8_lossy(&result.stdout);
            assert!(
                result.status.success() && log.contains("1 passed"),
                "{step} {log} {}",
                String::from_utf8_lossy(&result.stderr)
            );
        }
        return;
    };
    assert_eq!(
        std::fs::canonicalize(root().parent().unwrap()).unwrap(),
        std::fs::canonicalize(".").unwrap(),
    );
    let ctx = Context::default();
    let mut dock = Dock::with_profile(&ctx, false, storage::household(), desktop_fonts());
    assert!(!dock.damaged);
    let source = Source::Playlist("test-catalog".into());
    dock.desk.person.active_source = source.id();
    dock.source = Some(source);
    for kind in [Kind::Live, Kind::Movie, Kind::Series] {
        for code in ["FR", "DE", "IT"] {
            for _ in 0..3 {
                let id = dock.catalog.items.len().to_string();
                dock.catalog.items.push(Item {
                    title: format!("Titre {id}"),
                    id,
                    kind,
                    group: code.into(),
                    ..Default::default()
                });
            }
        }
    }
    dock.desk.index(&dock.catalog);
    for (space, all, label, other, codes) in [
        (1, "Tous les pays", "France", "Italie", ["FR", "IT"]),
        (
            2,
            "Toutes les langues",
            "Allemand",
            "Français",
            ["de", "fr"],
        ),
        (3, "Toutes les langues", "Français", "Italien", ["fr", "it"]),
    ] {
        dock.go(space);
        if step == "choose" {
            assert_eq!(dock.results.len(), 9);
            select_code(
                &ctx,
                &mut dock,
                all,
                &[&format!("{label}  ·  3"), &format!("{other}  ·  3")],
            );
        }
        if space == 2 && step == "check" {
            assert!(dock.desk.locale.is_empty());
            assert_eq!(dock.results.len(), 9);
            continue;
        }
        assert_eq!(dock.desk.locale, codes.map(String::from).into());
        assert_eq!(dock.results.len(), 6);
        assert!(dock
            .results
            .iter()
            .all(|&i| codes.contains(&dock.desk.codes[i])));
        if space == 2 && step == "clear" {
            select_code(&ctx, &mut dock, label, &[&format!("{all}  ·  9")]);
            assert_eq!(dock.results.len(), 9);
        }
    }
    dock.go(7);
    assert_eq!(dock.desk.locale, ["FR".into(), "IT".into()].into());
}

#[test]
fn catalog_filters_follow_the_active_source_and_profile_not_old_navigation() {
    let mut d = Dock::new(&Context::default());
    d.catalog.items = ["FR", "DE"]
        .map(|group| Item {
            id: group.into(),
            group: group.into(),
            title: group.into(),
            kind: Kind::Live,
            ..Default::default()
        })
        .into();
    let a = Source::Playlist("list-a".into());
    let b = Source::Playlist("list-b".into());
    let open = |d: &mut Dock, src: Source| {
        d.desk.person.active_source = src.id();
        d.source = Some(src);
        d.desk.index(&d.catalog);
        d.go(1);
    };
    let choose = |d: &mut Dock, country: &str| {
        d.desk.locale = country.split_whitespace().map(String::from).collect();
        d.desk.remember_locale();
        d.filter();
    };
    open(&mut d, a.clone());
    choose(&mut d, "FR");
    let previous = d.place();
    d.go(7);
    choose(&mut d, "DE");
    d.enter(previous);
    assert_eq!(d.desk.locale, ["DE".into()].into());
    open(&mut d, b);
    assert!(d.desk.locale.is_empty());
    choose(&mut d, "FR");
    open(&mut d, a.clone());
    assert_eq!(d.desk.locale, ["DE".into()].into());
    let first = d.profiles.current().to_owned();
    d.switch("Autre", true);
    d.go(1);
    assert!(d.desk.locale.is_empty());
    choose(&mut d, "FR");
    d.switch(&first, true);
    d.go(1);
    assert_eq!(d.desk.locale, ["DE".into()].into());

    // A feed refresh with no German channels must not leave the view blank.
    let channel = d.catalog.items.pop().unwrap();
    open(&mut d, a.clone());
    assert!(d.desk.locale.is_empty());
    assert_eq!(d.results.len(), 1);
    d.catalog.items.push(channel);
    open(&mut d, a.clone());
    assert_eq!(d.desk.locale, ["DE".into()].into());
    choose(&mut d, "");
    assert!(!d.desk.person.catalog_preferences.contains_key(&a.id()));
}

#[test]
fn organize_provider_lists_without_reordering_titles_or_losing_selections() {
    let ctx = Context::default();
    let mut dock = movies(&ctx, false);
    let source = Source::Playlist("my-list".into());
    dock.desk.person.active_source = source.id();
    dock.source = Some(source);
    for (n, item) in dock.catalog.items.iter_mut().enumerate() {
        item.group = ["FR - A", "FR - B", "DE - C"][n % 3].to_owned();
    }
    dock.desk.index(&dock.catalog);
    dock.filter();
    let titles = dock.results.clone();
    let order = |dock: &Dock| {
        dock.desk
            .filtered_groups
            .iter()
            .map(|g| g.key.clone())
            .collect::<Vec<_>>()
    };
    let original = order(&dock);
    assert_eq!(original, ["DE - C", "FR - A", "FR - B"]);
    click(&ctx, &mut dock, "Organiser");
    assert!(dock.desk.organizing);
    click(&ctx, &mut dock, "↑");
    assert_eq!(order(&dock), ["DE - C", "FR - B", "FR - A"]);
    click(&ctx, &mut dock, "☆");
    assert_eq!(order(&dock), ["FR - A", "DE - C", "FR - B"]);
    assert_eq!(dock.results, titles);
    click(&ctx, &mut dock, "Terminé");
    assert!(!dock.desk.organizing);
    dock.save_library();
    let bytes = serde_json::to_vec(&dock.desk.home).unwrap();
    let loaded = (dock.profiles, serde_json::from_slice(&bytes).unwrap());
    let mut restored = Dock::with_profile(&ctx, true, Ok(loaded), desktop_fonts());
    restored.source = dock.source;
    restored.desk.person.active_source = restored.source.as_ref().unwrap().id();
    restored.catalog = dock.catalog;
    restored.desk.index(&restored.catalog);
    restored.go(2);
    assert_eq!(order(&restored), ["FR - A", "DE - C", "FR - B"]);
    restored.desk.locale = ["fr".into()].into();
    restored.desk.remember_locale();
    restored.filter();
    assert_eq!(order(&restored), ["FR - A", "FR - B"]);
    click(&ctx, &mut restored, "Organiser");
    click(&ctx, &mut restored, "Rétablir l’ordre initial");
    assert_eq!(restored.results.len(), 24);
    assert!(restored.desk.locale.contains("fr"));
    restored.desk.locale.clear();
    restored.filter();
    assert_eq!(order(&restored), original);
}

#[test]
fn full_language_choices_survive_search_and_favorites_remain_available() {
    let mut dock = movies(&Context::default(), false);
    for (n, item) in dock.catalog.items.iter_mut().enumerate() {
        item.group = ["FR", "DE"][n % 2].to_owned();
    }
    dock.desk.index(&dock.catalog);
    dock.desk.locale = ["fr".into()].into();
    dock.lib.favorite("item-1");
    dock.query = "impossible-title".into();
    dock.filter();
    assert!(dock.results.is_empty());
    assert_eq!(dock.desk.totals, [("de", 18), ("fr", 18)]);
    dock.query.clear();
    dock.desk.scope = 1;
    dock.filter();
    assert_eq!(dock.results, [1]);
    dock.desk.scope = 0;
    dock.filter();
    assert_eq!(dock.results.len(), 18);
    assert_eq!(dock.desk.subset[..2], [18, 1]);
}

#[test]
fn list_menu_keeps_selected_shelf_when_reordered_and_can_pin_it() {
    let ctx = Context::default();
    let mut dock = movies(&ctx, false);
    dock.source = Some(Source::Playlist("shelf-test".into()));
    for (title, kind) in [("A", "live"), ("B", "movie"), ("C", "live")] {
        let i = dock
            .desk
            .new_shelf(title, false, "", String::new())
            .unwrap();
        dock.desk.person.shelves[i].kind = kind.into();
    }
    dock.open_shelf(2);
    dock.go(1);
    dock.go(5);
    // Limit this screen to the live shelves while moving around the movie list.
    dock.desk.person.shelves[1].scope = "elsewhere".into();
    click(&ctx, &mut dock, "•••");
    click(&ctx, &mut dock, "Monter");
    assert_eq!(dock.desk.shelf, Some(0));
    assert_eq!(dock.desk.person.shelves[0].title, "C");
    assert_eq!(dock.desk.person.shelves[1].title, "B");
    click(&ctx, &mut dock, "•••");
    click(&ctx, &mut dock, "Épingler au Dock");
    assert!(dock.desk.person.shelves[2].dock);
    dock.go(2);
    dock.go(5);
    assert_eq!(dock.desk.shelf, Some(0));
}
