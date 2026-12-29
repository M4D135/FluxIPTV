use super::*;
#[test]
fn stale_results_cannot_replace_the_open_title_or_restart_loading() {
    let ctx = Context::default();
    let mut d = Dock::default();
    let (tx, rx) = channel();
    d.movie = Some(rx);
    d.dismiss_details();
    assert!(tx.send(Ok(MovieInfo::default())).is_err());
    let (tx, rx) = channel();
    d.import = Some(rx);
    assert!(tx
        .send(Ok((
            Source::Playlist("test".into()),
            Catalog {
                items: vec![Item::default()],
                guide_url: None
            }
        )))
        .is_ok());
    for _ in 0..100 {
        d.poll(&ctx);
    }
    assert_eq!(d.year, 1);
    assert!(d.import.is_none() && d.metadata.is_none());
    assert_eq!(d.results, vec![0]);
}

#[test]
fn filters_preserve_selection_and_exclude_completed_items() {
    let mut d = Dock::default();
    for n in 0..165000 {
        d.catalog.items.push(Item {
            id: n.to_string(),
            title: format!("Épisode {n}"),
            kind: Kind::Movie,
            group: if n % 2 == 0 { "FR" } else { "BE" }.into(),
            ..Default::default()
        });
    }
    d.tab = 2;
    d.query = "episode 164998".into();
    d.group = "FR".into();
    d.filter();
    assert_eq!(d.results, [164998]);
    d.lib.favorite("164998");
    d.tab = 4;
    d.filter();
    assert_eq!(d.results, [164998]);
    d.tab = 5;
    d.filter();
    assert!(d.results.is_empty());
    d.lib.record("164998", 60000, 100000, 1000);
    d.filter();
    assert_eq!(d.results, [164998]);
    d.lib.record("164998", 99000, 100000, 1001);
    d.filter();
    assert!(d.results.is_empty());
}
#[test]
fn initial_layout_and_catalog_render_without_a_window() {
    let ctx = Context::default();
    let mut d = Dock::new(&ctx);
    let out = ctx.run(Default::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| d.show_form(ui));
    });
    assert!(!out.shapes.is_empty());
    d.catalog.items.push(Item {
        title: "Film".into(),
        ..Default::default()
    });
    d.filter();
    let out = ctx.run(Default::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| d.browse(ui));
    });
    assert!(!out.shapes.is_empty());
}

fn sample_home() -> Dock {
    let source = Source::Xtream {
        server: "https://films.invalid".into(),
        username: "demo".into(),
        password: String::new(),
    };
    let ctx = Context::default();
    let mut d = Dock::new(&ctx);
    let id = source.id();
    let items = (1..=8)
        .map(|i| Item {
            title: format!("Film {i} (2020)"),
            id: format!("{id}:movie:{i}"),
            kind: Kind::Movie,
            group: if i < 5 { "FR Films" } else { "BE Films" }.into(),
            ..Default::default()
        })
        .collect();
    d.catalog = Catalog {
        items,
        ..Default::default()
    };
    d.source = Some(source);
    d.desk.index(&d.catalog);
    d.go(2);
    d.save_library();
    d
}
#[test]
fn profiles_fail_closed_across_switches_shortcuts_and_filters() {
    let mut d = sample_home();
    let key = personal::ParentLock::new("2468").unwrap();
    assert!(key.accepts("2468"));
    assert!(!key.accepts("0000"));
    d.desk.home.lock = Some(key);
    let id = d.catalog.items[1].id.clone();
    d.desk.home.people.insert(
        "Jeune".into(),
        personal::Person {
            child: true,
            allowed: BTreeSet::from([id]),
            ..Default::default()
        },
    );
    d.switch("Jeune", false);
    for dest in [2, 0, 4] {
        d.go(dest);
        assert_eq!(d.results, [1]);
    }
    d.show_title(&Context::default(), 0);
    assert!(d.selected.is_none());
    d.switch("Principal", false);
    assert_eq!(d.profiles.current(), "Jeune");
    assert_eq!(d.desk.unlock.as_deref(), Some("Principal"));
    d.switch("Principal", true);
    assert_eq!(d.results.len(), 8);
}
#[test]
fn every_screen_renders_and_navigation_recovers_the_selected_group() {
    let mut d = sample_home();
    let ctx = Context::default();
    d.group = "FR Films".into();
    d.filter();
    d.desk.cursor = 2;
    d.go(3);
    d.go(2);
    assert_eq!(d.desk.cursor, 2);
    assert_eq!(d.results.len(), 4);
    for space in 0..10 {
        d.go(space);
        for n in 0..if space == 6 { 12 } else { 1 } {
            d.desk.settings = n;
            let out = ctx.run(Default::default(), |ctx| {
                d.wallpaper(ctx);
                d.draw_dock(ctx);
                egui::CentralPanel::default().show(ctx, |ui| match space {
                    0 => d.home_page(ui),
                    5 => d.stars(ui),
                    6 => d.settings(ui),
                    1..=3 => d.catalog_screen(ui),
                    _ => d.browse(ui),
                });
            });
            assert!(!out.shapes.is_empty());
        }
    }
}
#[test]
fn preserves_favorites_history_child_and_collections_without_credentials() {
    let mut d = sample_home();
    let id = d.catalog.items[0].id.clone();
    d.lib.favorite(&id);
    d.lib.record(&id, 52000, 90000, 1700000000);
    d.desk.person.pinned.push(id.clone());
    d.desk.person.credits.insert(id.clone(), "Un film".into());
    let list = d
        .desk
        .new_shelf("En famille", false, "", String::new())
        .unwrap();
    d.desk.person.shelves[list].toggle(&id);
    d.desk
        .new_shelf("Cinéma", true, "Film", String::new())
        .unwrap();
    d.save_library();
    d.profiles.select("Jeune").unwrap();
    d.desk.home.people.insert(
        "Jeune".into(),
        personal::Person {
            child: true,
            allowed: BTreeSet::from([id.clone()]),
            ..Default::default()
        },
    );
    let source = d.source.as_ref().unwrap();
    let bytes = personal::export(&d.profiles, &d.desk.home, source, &d.catalog).unwrap();
    let dump = std::str::from_utf8(&bytes).unwrap();
    assert!(
        !dump.contains("films.invalid") && !dump.contains("password") && !dump.contains("demo")
    );
    if let Some(path) = std::env::var_os("DOCK_TEST_EXPORT") {
        std::fs::write(path, &bytes).unwrap()
    }
    let data = dock_core::portable::preview(&bytes).unwrap();
    let alias = dock_core::portable::alias(source);
    let mut home = personal::Home::default();
    let mut profiles = Profiles::default();
    assert!(
        personal::restore(&data, &alias, &d.catalog, source, &mut home, &mut profiles).is_err()
    );
    assert_eq!(profiles.names().count(), 1);
    home.lock = Some(personal::ParentLock::new("1037").unwrap());
    assert!(
        personal::restore(&data, &alias, &d.catalog, source, &mut home, &mut profiles).unwrap()
            >= 3
    );
    let restored = profiles.get("Principal (2)").unwrap();
    assert_eq!(restored.resume(&id), 52000);
    assert!(restored.favorites.contains(&id));
    assert!(home.people["Jeune"].allowed.contains(&id));
    assert_eq!(home.people["Principal (2)"].credits[&id], "Un film");
    assert_eq!(home.people["Principal (2)"].shelves.len(), 2);
}

#[test]
fn original_keyboard_zones_and_back_policy() {
    let ctx = Context::default();
    let mut d = sample_home();
    let press = |d: &mut Dock, key: Key, modifiers: egui::Modifiers| {
        let mut raw = egui::RawInput {
            modifiers,
            ..Default::default()
        };
        raw.events.push(egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        });
        raw.events.push(egui::Event::Key {
            key,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers,
        });
        let _ = ctx.run(raw, |ctx| d.shortcuts(ctx));
    };
    for zone in [1, 2, 3, 0] {
        press(&mut d, Key::Tab, egui::Modifiers::NONE);
        assert_eq!(d.desk.zone, zone)
    }
    press(&mut d, Key::ArrowLeft, egui::Modifiers::COMMAND);
    assert_eq!(d.desk.zone, 2);
    press(&mut d, Key::ArrowRight, egui::Modifiers::NONE);
    assert_eq!(d.desk.zone, 0);
    d.desk.home.back_mode = 2;
    d.back();
    assert!(d.desk.map);
    d.back();
    assert_eq!(d.desk.space, 0);
    d.go(2);
    d.desk.home.back_mode = 0;
    d.back();
    assert!(d.desk.bar);
    d.back();
    assert_eq!(d.desk.space, 0);
}
#[test]
fn language_track_selection_and_mute_do_not_overwrite_volume() {
    let tracks = [
        (-1, "Désactiver".into(), false),
        (2, "English".into(), true),
        (5, "VF [Français]".into(), false),
    ];
    assert_eq!(session::preferred_track(&tracks, None, "fr"), Some(5));
    assert_eq!(session::preferred_track(&tracks, Some(2), "fr"), Some(2));
    assert_eq!(session::preferred_track(&tracks, Some(41), "en"), Some(2));
    assert_eq!(session::preferred_track(&tracks, None, "off"), Some(-1));
    assert_eq!(session::preferred_track(&tracks, None, "es"), None);
    let mut d = sample_home();
    d.desk.muted = Some(70);
    d.lib.volume = 0;
    d.save_library();
    assert_eq!(d.profiles.library().volume, 70);
    assert_eq!(d.lib.volume, 0);
}
#[test]
fn empty_and_failed_refresh_preserve_catalog_and_cancelled_load_cannot_publish() {
    let mut d = sample_home();
    let ctx = Context::default();
    for result in [
        Err("Réseau".into()),
        Ok((Source::Playlist("test".into()), Catalog::default())),
    ] {
        let (tx, rx) = channel();
        d.import = Some(rx);
        assert!(tx.send(result).is_ok());
        d.poll(&ctx);
        assert_eq!(d.catalog.items.len(), 8);
        assert_eq!(d.year, 0);
    }
    let (tx, rx) = channel();
    d.loading_form = true;
    d.import = Some(rx);
    d.back();
    assert!(tx.send(Err("late".into())).is_err());
    d.poll(&ctx);
    assert!(d.import.is_none());
    assert_eq!(d.catalog.items.len(), 8);
}

#[test]
fn separate_lists_and_resuming_a_favorite_uses_original_kind() {
    let mut d = sample_home();
    let id = d.catalog.items[0].id.clone();
    d.lib.favorite(&id);
    d.go(5);
    assert!(d.results.is_empty());
    d.desk.favorite_kind = 2;
    d.filter();
    assert_eq!(d.results, [0]);
    let n = d.desk.new_shelf("Mix", false, "", String::new()).unwrap();
    d.desk.person.shelves[n].toggle(&d.catalog.items[2].id);
    d.open_shelf(n);
    assert_eq!(d.results, [2]);
    d.desk.person.hidden.insert(d.catalog.items[2].id.clone());
    d.filter();
    assert!(d.results.is_empty());
}
#[test]
fn export_preserves_zero_duration_channel_and_episode_position() {
    let mut d = sample_home();
    let source = d.source.clone().unwrap();
    let series = format!("{}:series:7", source.id());
    let channel = format!("{}:live:5", source.id());
    let episode = format!("{series}:episode:900");
    d.catalog.items.push(Item {
        id: series.clone(),
        kind: Kind::Series,
        ..Default::default()
    });
    d.catalog.items.push(Item {
        id: channel.clone(),
        kind: Kind::Live,
        ..Default::default()
    });
    d.desk.index(&d.catalog);
    d.desk
        .person
        .episode_labels
        .insert(episode.clone(), "S0·E3".into());
    d.lib.record(&episode, 32000, 90000, 1700000000);
    history::visit(&mut d.lib, &channel, 1700000001);
    d.save_library();
    let bytes = personal::export(&d.profiles, &d.desk.home, &source, &d.catalog).unwrap();
    let data = dock_core::portable::preview(&bytes).unwrap();
    let mut home = personal::Home::default();
    let mut profiles = Profiles::default();
    personal::restore(
        &data,
        &dock_core::portable::alias(&source),
        &d.catalog,
        &source,
        &mut home,
        &mut profiles,
    )
    .unwrap();
    let l = profiles.get("Principal (2)").unwrap();
    assert_eq!(l.history[&channel].length, 0);
    assert_eq!(l.resume(&episode), 32000);
    assert_eq!(
        home.people["Principal (2)"].episode_labels[&episode],
        "S0·E3"
    );
}
#[test]
fn season_remote_returns_to_same_episode_without_touching_the_network() {
    let ctx = Context::default();
    let mut d = Dock::default();
    d.desk.transient = true;
    d.catalog.items.push(Item {
        id: "demo-series".into(),
        kind: Kind::Series,
        title: "Les saisons".into(),
        ..Default::default()
    });
    d.select(&ctx, 0);
    let frame = |d: &mut Dock, key: Key| {
        d.remote.pending = Some(key);
        let mut raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1440., 900.),
            )),
            ..Default::default()
        };
        d.remote.inject(&mut raw);
        let _ = ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| d.series_page(ui, 0));
        });
    };
    frame(&mut d, Key::ArrowRight);
    frame(&mut d, Key::ArrowDown);
    frame(&mut d, Key::ArrowRight);
    assert_eq!(
        d.desk.person.last_episode["demo-series"],
        "demo-series:episode:17"
    );
    frame(&mut d, Key::Escape);
    assert!(d.selected.is_none());
    d.select(&ctx, 0);
    frame(&mut d, Key::V);
    assert!(d.lib.history.contains_key("demo-series:episode:17"));
}
#[test]
fn folder_picture_and_nested_members_round_trip_without_access_details() {
    let mut d = sample_home();
    let parent = d
        .desk
        .new_shelf("Mes films", true, "", String::new())
        .unwrap();
    let child = d
        .desk
        .new_shelf("Classiques", true, "", "Mes films".into())
        .unwrap();
    d.desk.person.shelves[parent].symbol = "film.fill".into();
    d.desk.person.shelves[child].toggle(&d.catalog.items[0].id);
    d.save_library();
    let source = d.source.as_ref().unwrap();
    let bytes = personal::export(&d.profiles, &d.desk.home, source, &d.catalog).unwrap();
    let data = dock_core::portable::preview(&bytes).unwrap();
    let mut home = personal::Home::default();
    let mut profiles = Profiles::default();
    personal::restore(
        &data,
        &dock_core::portable::alias(source),
        &d.catalog,
        source,
        &mut home,
        &mut profiles,
    )
    .unwrap();
    let folders = &home.people["Principal (2)"].shelves;
    assert_eq!(folders[0].symbol, "film.fill");
    assert_eq!(folders[1].parent, folders[0].title);
    assert_eq!(folders[1].items, [d.catalog.items[0].id.clone()]);
}
#[test]
fn dock_magnification_stays_centered_and_never_overlaps() {
    for room in [600., 620., 900., 1440.] {
        for i in 0..=50 {
            let at = i as f32 / 10.;
            let slots = desk::classic_slots(100., 85., 6, room, 4, Some(at));
            let reverse = desk::classic_slots(100., 85., 6, room, 4, Some(5. - at));
            assert!(slots.iter().map(|s| s.0).sum::<f32>() <= room + 0.01);
            for ((width, scale), other) in slots.iter().zip(reverse.iter().rev()) {
                assert!(*width >= 85. * scale);
                assert!((width - other.0).abs() < 0.01);
            }
        }
    }
    assert_eq!(
        desk::classic_slots(148., 96., 6, 1440., 2, None),
        vec![(148., 1.); 6]
    );
    let sizes = desk::classic_slots(148., 96., 6, 1440., 2, Some(2.));
    assert!(sizes[2].1 > 1.55 && sizes[2].1 > sizes[1].1 && sizes[1].1 > sizes[0].1);
}

#[test]
fn previous_bar_preferences_cannot_change_the_original_dock() {
    let saved = serde_json::json!({"order":[3,1,2,4,5,6],"theme":4,"zoom":1,"edge":2,
        "liquid_glass":true,"liquid_full_edge":true,"liquid_zoom":4,"liquid_size":145});
    let home: personal::Home = serde_json::from_value(saved).unwrap();
    assert_eq!(home.order, [3, 1, 2, 4, 5, 6]);
    assert_eq!((home.theme, home.zoom, home.edge), (4, 1, 2));
    let restored = serde_json::to_value(home).unwrap();
    assert!(restored
        .as_object()
        .unwrap()
        .keys()
        .all(|k| !k.starts_with("liquid_")));
}

#[test]
fn desktop_dock_preserves_labels_without_a_full_width_background_and_clicks_the_magnified_film() {
    let ctx = Context::default();
    let mut d = sample_home();
    d.catalog.items.push(Item {
        id: "live:1".into(),
        title: "Journal".into(),
        kind: Kind::Live,
        ..Default::default()
    });
    d.desk.home_index(&d.catalog);
    d.go(0);
    d.desk.home.theme = 0;
    d.desk.home.zoom = 2;
    let size = Vec2::new(1440., 900.);

    let frame = |d: &mut Dock, events: Vec<egui::Event>| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                ..Default::default()
            },
            |ctx| d.draw_dock(ctx),
        )
    };
    let labels = |out: &egui::FullOutput| {
        out.shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some((t.galley.text().to_owned(), t.galley.size().y)),
                egui::Shape::Rect(r) => {
                    assert!(r.rect.width() < size.x * 0.9 || r.fill == Color::TRANSPARENT);
                    None
                }
                _ => None,
            })
            .collect::<std::collections::BTreeMap<_, _>>()
    };
    let output = frame(&mut d, vec![]);
    let initial = labels(&output);
    let pos = output
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == "Films" => {
                Some(egui::pos2(t.pos.x + t.galley.size().x * 0.5, 777.))
            }
            _ => None,
        })
        .expect("Films visible");
    for name in [
        "Bibliothèque",
        "Dossiers",
        "TV",
        "Films",
        "Séries",
        "Recherche",
        "Favoris",
        "Réglages",
    ] {
        assert!(initial.contains_key(name), "{name}");
    }
    let zoomed = labels(&frame(&mut d, vec![egui::Event::PointerMoved(pos)]));
    assert_eq!(d.desk.focus, 1);
    assert!(zoomed["Films"] > initial["Films"]);
    assert!(zoomed["Séries"] > initial["Séries"]);
    assert_eq!(zoomed["Réglages"], initial["Réglages"]);
    d.desk.person.still = true;
    let rest = labels(&frame(&mut d, vec![]));
    assert_eq!(rest, initial);
    d.desk.person.still = false;
    frame(&mut d, vec![]);
    for pressed in [true, false] {
        frame(
            &mut d,
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            }],
        );
    }
    assert_eq!(d.desk.space, 2);
}

#[test]
fn preview_ignores_live_input_without_disabling_normal_navigation() {
    use eframe::App;
    let mut dock = Dock::default();
    let mut input = egui::RawInput::default();
    let enter = egui::Event::Key {
        key: Key::Enter,
        physical_key: Some(Key::Enter),
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    };
    input.events.push(enter.clone());
    let ctx = Context::default();
    dock.raw_input_hook(&ctx, &mut input);
    assert_eq!(input.events.len(), 1);
    dock.desk.preview_path = Some("preview.png".into());
    input
        .events
        .push(egui::Event::PointerMoved(egui::pos2(12., 17.)));
    input.dropped_files.push(Default::default());
    dock.raw_input_hook(&ctx, &mut input);
    assert!(input.events.is_empty() && input.dropped_files.is_empty());
}

#[test]
fn all_dock_themes_keep_the_six_labels_and_real_cells_on_every_edge() {
    let ctx = Context::default();
    let mut dock = sample_home();
    dock.go(2);
    dock.desk.home.hide_bar = false;
    dock.desk.home.themes.clear();
    dock.desk.person.still = true;
    dock.desk.home.theme_target = 0;
    for (w, h) in [(1440., 900.), (1024., 720.)] {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(w, h));
        for theme in 0..desk::THEMES.len() {
            dock.desk.home.theme = theme;
            for edge in 0..4 {
                dock.desk.home.edge = edge;
                let output = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(screen),
                        ..Default::default()
                    },
                    |ctx| dock.draw_dock(ctx),
                );
                let labels: Vec<_> = output
                    .shapes
                    .iter()
                    .filter_map(|s| match &s.shape {
                        egui::Shape::Text(t) => {
                            let rect = egui::Rect::from_min_size(t.pos, t.galley.size());
                            assert!(
                                screen.contains(rect.center()),
                                "offscreen {theme}/{edge}: {rect:?}"
                            );
                            Some((t.galley.text().to_uppercase(), rect))
                        }
                        _ => None,
                    })
                    .collect();
                for name in ["TV", "FILMS", "SÉRIES", "RECHERCHE", "FAVORIS", "RÉGLAGES"] {
                    assert!(
                        labels.iter().any(|(s, _)| s == name),
                        "missing {name} for {theme}/{edge}"
                    );
                }
                let rect = labels[0].1;
                assert!(
                    match edge {
                        0 => rect.center().y > h * 0.8,
                        1 => rect.center().y < h * 0.2,
                        2 => rect.center().x < w * 0.2,
                        _ => rect.center().x > w * 0.8,
                    },
                    "invalid edge {theme}/{edge} {rect:?}"
                );
                for prim in ctx.tessellate(output.shapes, output.pixels_per_point) {
                    if let egui::epaint::Primitive::Mesh(mesh) = prim.primitive {
                        assert!(mesh.is_valid() && mesh.vertices.iter().all(|v| v.pos.is_finite()));
                    }
                }
            }
        }
    }
}

#[test]
fn glass_and_vivid_follow_the_dock_but_floating_stays_clear() {
    // No GL context in unit tests. Look for the full translucent mesh
    // of the fallback, as opposed to a row of individual icon meshes.
    let ctx = Context::default();
    let mut dock = sample_home();
    dock.desk.home.hide_bar = false;
    dock.desk.home.themes.clear();
    dock.desk.home.theme_target = 0;
    for (space, edge) in [(0, 0), (2, 0), (2, 1), (2, 2), (2, 3)] {
        dock.go(space);
        dock.desk.home.edge = edge;
        for theme in [0, 1, 4] {
            dock.desk.home.theme = theme;
            let out = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(1440., 900.),
                    )),
                    ..Default::default()
                },
                |ctx| dock.draw_dock(ctx),
            );
            let plates = out
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Mesh(mesh) if mesh.vertices.iter().all(|v| v.color.a() < 255) => {
                        let r = mesh.calc_bounds();
                        ((if edge < 2 { r.width() } else { r.height() }) > 300.).then_some(r)
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(
                plates.len(),
                usize::from(theme != 4),
                "{space}/{edge}/{theme}"
            );
            if let Some(plate) = plates.first() {
                assert!(
                    plate.left() > 0.
                        && plate.top() > 0.
                        && plate.right() < 1440.
                        && plate.bottom() < 900.
                );
            }
        }
    }
}

#[test]
fn home_titles_and_source_use_the_profile_language() {
    let mut dock = sample_home();
    dock.desk.home.english = true;
    dock.source = Some(Source::Playlist("demo".into()));
    assert_eq!(dock.source_label(), "Local demo catalogue");
    dock.desk.home.english = false;
    assert_eq!(dock.source_label(), "Catalogue local de démonstration");
}

#[test]
fn dock_magnifier_tracks_a_pointer_beyond_the_resting_plate_only_after_entry() {
    let ctx = Context::default();
    let mut dock = sample_home();
    dock.go(0);
    dock.desk.home.zoom = 2;
    let mut moved = |y| {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(1440., 900.),
                )),
                events: vec![egui::Event::PointerMoved(egui::pos2(520., y))],
                ..Default::default()
            },
            |ctx| dock.draw_dock(ctx),
        );
        dock.desk.hovered_dock
    };
    assert_eq!(moved(684.), None);
    assert_eq!(moved(777.), Some((0, 0)));
    assert_eq!(moved(684.), Some((0, 0)));
    assert_eq!(moved(600.), None);
    assert_eq!(moved(684.), None);
}

#[test]
fn original_catalogue_toolbar_keeps_the_selected_movie_and_returns_home() {
    use catalog_keys::Target;
    let ctx = Context::default();
    for hidden in [false, true] {
        let mut d = sample_home();
        d.desk.home.hide_bar = hidden;
        d.desk.keys = true;
        d.desk.columns = 4;
        d.desk.cursor = 1;
        d.desk.home.back_mode = 3;
        assert!(d.catalogue_key(&ctx, 0, -1, false));
        assert_eq!(d.desk.target, Some(Target::Axis));
        assert!(d.catalogue_key(&ctx, 0, 0, true));
        assert!(d.desk.home.horizontal);
        assert!(d.catalogue_key(&ctx, 0, 1, false));
        assert_eq!(d.desk.cursor, 1);
        assert_eq!(d.desk.zone, 0);
        d.back();
        assert_eq!(d.desk.target, Some(Target::Back));
        d.back();
        assert_eq!(d.desk.space, 0);
        assert_eq!(d.desk.home.order[d.desk.focus], 2);
    }
}

#[test]
fn guide_and_fold_are_reachable_with_short_presses() {
    use catalog_keys::Target;
    let ctx = Context::default();
    let mut d = sample_home();
    for item in &mut d.catalog.items {
        item.kind = Kind::Live;
    }
    d.desk.index(&d.catalog);
    d.go(1);
    d.desk.keys = true;
    d.desk.columns = 5;
    let key = |d: &mut Dock, x, y| assert!(d.catalogue_key(&ctx, x, y, x == 0 && y == 0));
    key(&mut d, -1, 0);
    key(&mut d, -1, 0);
    assert_eq!(d.desk.target, Some(Target::Guide));
    key(&mut d, 0, 0);
    assert_eq!(d.desk.space, 7);
    d.back();
    assert_eq!((d.desk.space, d.desk.zone, d.desk.category), (1, 2, 0));
    for _ in 0..3 {
        key(&mut d, 0, -1);
    }
    assert_eq!(d.desk.target, Some(Target::Back));
    key(&mut d, 1, 0);
    key(&mut d, 1, 0);
    assert_eq!(d.desk.target, Some(Target::Fold));
    key(&mut d, 0, 0);
    assert!(d.desk.folded);
    assert_eq!(d.desk.zone, 0);
}

#[test]
fn player_arrows_skip_spacers_and_preferences_survive_loading_old_profiles() {
    let keys = [31, 12, 32, 0, 35, 33, 92, 14];
    let mut chosen = 11;
    for _ in 0..3 {
        chosen = player_ui::next_action(&keys, chosen, 1).unwrap();
    }
    assert_eq!(chosen, 33);
    assert_eq!(player_ui::next_action(&keys, 31, -1), Some(14));
    assert_eq!(player_ui::next_action(&keys, 5, 0), Some(35));
    assert_eq!(player_ui::next_action(&[], 5, 0), None);
    let mut home: personal::Home = serde_json::from_str("{}").unwrap();
    assert!(!home.disable_glass);
    assert_eq!(home.seek_seconds(), 15);
    home.seek_seconds = 120;
    let saved = serde_json::to_string(&home).unwrap();
    let mut loaded: personal::Home = serde_json::from_str(&saved).unwrap();
    assert_eq!(loaded.seek_seconds(), 120);
    loaded.seek_seconds = u32::MAX;
    assert_eq!(loaded.seek_seconds(), 15);
}
