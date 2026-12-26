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
