use super::*;
fn movie(n: usize) -> Item {
    Item {
        id: n.to_string(),
        title: format!("Titre {n}"),
        kind: Kind::Movie,
        ..Default::default()
    }
}
#[test]
fn dock_order_keeps_moved_and_unknown_icons_once() {
    assert_eq!(
        normalized_order(&[16, 11, 11, 22]),
        vec![16, 11, 12, 13, 10, 14]
    )
}
#[test]
fn back_retraces_repeated_destinations_without_adjacent_duplicates() {
    let mut nav = Navigation::default();
    for tag in [11, 12, 12, 11] {
        nav.visit(tag)
    }
    assert_eq!([nav.back(), nav.back(), nav.back()], [12, 11, 9]);
    for _ in 0..200 {
        nav.visit(11);
        nav.visit(12)
    }
    assert_eq!(nav.history.len(), 64);
}
#[test]
fn lists_reject_cycles_duplicates_and_fifth_level_without_losing_children() {
    let mut p = Personal::default();
    for i in 0usize..4 {
        assert_eq!(
            p.add_list(&format!("Dossier {i}"), i.checked_sub(1)),
            Some(i)
        );
    }
    assert_eq!(p.add_list("dossier 0", None), None);
    assert_eq!(p.add_list("5", Some(3)), None);
    assert!(!p.move_list(0, Some(3)));
    assert_eq!(p.list_depth(Some(3)), Some(4));
    p.remove_list(1);
    assert_eq!(p.list_depth(Some(2)), Some(3));
    assert!(p.move_list(1, None));
    assert_eq!(p.list_depth(Some(2)), Some(2));
}
#[test]
fn list_order_moves_siblings_with_their_children_pins_and_selection() {
    let mut profile = Library::default();
    for (name, parent) in [
        ("Films", None),
        ("Comédies", Some(0)),
        ("Sport", None),
        ("Ski", Some(2)),
        ("Concerts", None),
        ("En famille", Some(1)),
    ] {
        profile.add_list(name, parent).unwrap();
    }
    profile.lists[2].pinned = true;
    profile.lists[2].ids.push("exemple".into());
    let mut active = Some(2);
    assert_eq!(profile.reorder_list(0, -1), None);
    assert_eq!(profile.reorder_list(1, 1), None);
    assert_eq!(profile.reorder_list(7, 1), None);
    let to = profile.reorder_list(2, -1).unwrap();
    remap_list(&mut active, 2, to);
    let mut profile = Library::from_json(&serde_json::to_string(&profile).unwrap()).unwrap();
    assert_eq!(active, Some(0));
    assert_eq!(profile.lists[0].name, "Sport");
    assert!(profile.lists[0].pinned);
    assert_eq!(profile.lists[0].ids, ["exemple"]);
    assert_eq!(profile.lists[1].parent, Some(2));
    assert_eq!(profile.lists[3].parent, Some(0));
    assert_eq!(profile.lists[5].parent, Some(1));
    assert_eq!(profile.reorder_list(0, 1), Some(2));
    assert_eq!(profile.lists[1].parent, Some(0));
    assert_eq!(profile.lists[3].parent, Some(2));
}
#[test]
fn saved_categories_and_checkboxes_are_scoped_and_never_grant_access() {
    let catalog = Catalog {
        items: ["A", "B", "C", "D"]
            .into_iter()
            .enumerate()
            .map(|(i, name)| Item {
                group: name.into(),
                ..movie(i)
            })
            .collect(),
        ..Default::default()
    };
    let mut index = Index::from_catalog(&catalog, "a");
    index.locales = vec!["fr", "it", "en", "en"];
    let mut profile = Library::from_json("{}").unwrap();
    profile.group_filter.insert("a-2".into(), "en,fr".into());
    let order = profile.group_order.entry("a-2".into()).or_default();
    order.pin("D");
    assert!(order.swap(&["A", "C"], 0, 1, |s| s));
    let mut profile = Library::from_json(&serde_json::to_string(&profile).unwrap()).unwrap();
    let mut query = Query {
        scope: 0,
        tab: 2,
        source: "a".into(),
        text: String::new(),
        group: None,
        facet: profile.group_filter.get("a-2").cloned(),
        list: None,
    };
    let names = |q: &Query, p: &Personal| {
        search(&catalog, &index, p, q)
            .groups
            .into_iter()
            .map(|r| r.0)
            .collect::<Vec<_>>()
    };
    assert_eq!(names(&query, &profile), ["D", "C", "A"]);
    assert_eq!(
        search(&catalog, &index, &profile, &query).matches,
        [0, 2, 3]
    );
    query.source = "b".into();
    assert_eq!(names(&query, &profile), ["A", "C", "D"]);
    query.source = "a".into();
    profile.switch("Enfant", true);
    assert!(names(&query, &profile).is_empty());
    assert!(profile.group_filter.is_empty());
    profile.allowed.insert(index.keys[0].clone());
    profile
        .group_order
        .entry("a-2".into())
        .or_default()
        .pin("D");
    assert_eq!(names(&query, &profile), ["A"]);
    profile.switch("Principal", false);
    profile.hidden.insert(digest("a/D"));
    assert_eq!(names(&query, &profile), ["C", "A"]);
    assert!(profile.migrate("a", "nouveau", &HashMap::new()));
    assert!(profile.group_order["nouveau-2"].pinned("D"));
    assert_eq!(profile.group_filter["nouveau-2"], "en,fr");
    assert!(!profile.group_order.contains_key("a-2"));
}
#[test]
fn profiles_restore_positions_and_kids_deny_unknown_titles() {
    let mut group = Library::default();
    let m = movie(9);
    let key = item_key("a", &m);
    group.record(&key, 60., 100., 12);
    group.data.favorite(&key);
    group.toggle_pin(key.clone());
    assert!(group.switch("Junior", true));
    assert!(!group.permits("a", &m));
    group.allowed.insert(key.clone());
    assert!(group.permits("a", &m));
    assert!(!group.permits("b", &m));
    let mut decoded = Library::from_json(&serde_json::to_string(&group).unwrap()).unwrap();
    assert!(decoded.recent.is_empty());
    assert!(decoded.switch("Principal", false));
    assert_eq!(decoded.data.resume(&key), 60_000);
    assert!(decoded.data.favorites.contains(&key));
    assert_eq!(decoded.pinned, [key]);
    assert!(Library::from_json(r#"{"lists":[{"parent":0}]}"#).is_none());
}
#[test]
fn legacy_json_does_not_drop_history() {
    let lib = Library::from_json(r#"{"data":{"favorites":["old"]},"engine":2,"recent":["old"]}"#)
        .unwrap();
    assert!(lib.data.favorites.contains("old"));
    assert_eq!(lib.engine, 2);
    assert_eq!(lib.recent, ["old"]);
    assert!(lib.settings.history);
}
#[test]
fn cache_grows_in_pairs_without_lowering_manual_cache_and_forgets_cuts() {
    let mut o = Options::default();
    o.preset(0);
    assert_eq!(o.effective_cache(&[1], 1, true), 700);
    assert_eq!(o.effective_cache(&[1, 2], 2, true), 3000);
    assert_eq!(o.effective_cache(&[1, 2], 2, false), 5000);
    assert_eq!(o.effective_cache(&[1, 2], 603, false), 700);
    o.cache = 14000;
    assert_eq!(o.effective_cache(&[1; 10], 20, false), 14000);
    assert!(!o.preview_on(true));
    assert!(o.preview_on(false));
}
#[test]
fn raw_live_prefers_ts_only_in_auto_mode() {
    let mut i = Item {
        url: "https://media.invalid/api/live/a/b/123.m3u8".into(),
        id: "xx:live:123".into(),
        ..Default::default()
    };
    for name in ["TF1 ᴿᴬᵂ", "TF1 | HEVC", "TV (H.265)", "FR: X265", "h265"] {
        i.title = name.into();
        let urls = variants(&i, &[], live_preference(&i, 0, 0));
        assert_eq!(urls[0], "https://media.invalid/api/live/a/b/123.ts");
        assert_eq!(urls[1], i.url);
        assert_eq!(live_preference(&i, 1, 0), 1);
        assert_eq!(live_preference(&i, 2, 0), 2);
        for engine in [1, 2] {
            assert_eq!(live_preference(&i, 0, engine), 0);
        }
    }
    i.title = "Strawberry TV".into();
    assert_eq!(live_preference(&i, 0, 0), 0);
    i.title = "TF1 RAW".into();
    i.url.push_str("?keep=1");
    assert_eq!(
        variants(&i, &[], live_preference(&i, 0, 0)),
        [i.url.clone()]
    );
    i.id = "playlist:123".into();
    assert_eq!(live_preference(&i, 0, 0), 0);
    i.id = "xx:live:123".into();
    i.kind = Kind::Movie;
    assert_eq!(live_preference(&i, 0, 0), 0);
}
#[test]
fn only_plain_xtream_channel_addresses_have_format_alternatives() {
    let mut i = Item {
        url: "https://media.invalid/api/live/a/b/123.ts".into(),
        id: "xx:live:123".into(),
        ..Default::default()
    };
    let variants1 = variants(&i, &[], 1);
    assert_eq!(variants1.len(), 2);
    assert_eq!(variants1[0], "https://media.invalid/api/live/a/b/123.m3u8");
    i.url.push_str("?exp=123");
    assert_eq!(variants(&i, &[], 1), [i.url.clone()]);
    assert_eq!(
        variants(&movie(0), &["file:///x".into(), "data:test".into()], 2),
        Vec::<String>::new()
    );
}
#[test]
fn recent_filter_remains_ordered_across_favorites_and_sources() {
    let c = Catalog {
        items: (0..5).map(movie).collect(),
        ..Default::default()
    };
    let mut p = Personal::default();
    for n in [2, 3, 2] {
        p.record(&item_key("a", &c.items[n]), 10., 100., 2)
    }
    let mut q = Query {
        scope: 0,
        tab: 5,
        source: "a".into(),
        text: "Titre".into(),
        group: None,
        facet: None,
        list: None,
    };
    assert_eq!(q.results(&c, &p), [2, 3]);
    q.source = "b".into();
    assert!(q.results(&c, &p).is_empty());
}
#[test]
fn zap_wraps_and_skips_movies_in_mixed_results() {
    let c = Catalog {
        items: vec![Item::default(), movie(1), Item::default(), movie(2)],
        ..Default::default()
    };
    assert_eq!(next_live(&c, &[2, 1, 0, 3], 0, 1), Some(2));
    assert_eq!(next_live(&c, &[], 0, -1), None);
}
#[test]
fn season_boundaries_keep_absolute_episode_indices() {
    let items: Vec<_> = ["1", "1", "2", "2", "3"]
        .iter()
        .map(|g| Item {
            group: g.to_string(),
            ..Default::default()
        })
        .collect();
    assert_eq!(episode_start(&items, 0, true), Some(2));
    assert_eq!(episode_start(&items, 3, false), Some(0));
    assert_eq!(episode_start(&items, 4, true), None);
}
#[test]
fn synopsis_pages_preserve_accents_and_words() {
    assert_eq!(
        pages("Été à Noël    Cœur de ville", 11),
        ["Été à Noël", "Cœur de", "ville"]
    )
}

#[test]
fn retry_rotates_engines_and_container_without_looping() {
    let mut r = Routes::new(&["a".into(), "b".into()], false, 3);
    for expected in [("a", false), ("a", true), ("b", false), ("b", true)] {
        let (url, vlc) = r.pop().unwrap();
        assert_eq!((url.as_str(), vlc), expected)
    }
    assert!(r.pop().is_none());
    assert!(!Routes::new(&[], true, 4).more());
}
#[test]
fn pause_jumps_and_app_suspension_reset_stall() {
    let mut s = Stall::default();
    for i in 0..10 {
        assert!(!s.frozen(i * 500, 19., false, 5))
    }
    assert!(s.frozen(5000, 19., false, 5));
    assert!(!s.frozen(5500, 19., true, 5));
    assert!(!s.frozen(13000, 19., false, 5));
    assert!(!s.frozen(13500, 11., false, 5));
    assert!(!s.frozen(14000, 11.4, false, 5));
}
#[test]
fn only_remember_languages() {
    assert_eq!(track_language("fra"), "fr");
    assert_eq!(track_language("en-US"), "en");
    assert_eq!(track_language("https://example.invalid"), "");
}

#[test]
fn portable_v1_is_validated_scoped_and_contains_no_urls() {
    use dock_core::Source;
    let s = Source::Playlist("https://media.invalid/demo".to_string());
    let c = Catalog {
        items: vec![Item {
            kind: Kind::Movie,
            id: "a".repeat(32),
            url: "https://cdn.invalid/1".into(),
            group: "Comédie".into(),
            ..Default::default()
        }],
        guide_url: None,
    };
    let index = Index::from_catalog(&c, "scope");
    let id = &index.keys[0];
    let mut lib = Library::default();
    lib.data.favorite(id);
    lib.toggle_pin(id.clone());
    lib.record(id, 30., 350., 1700000000);
    lib.settings.audio = 1;
    lib.add_list("Voyage", None);
    lib.add_list("Europe", Some(0));
    lib.lists[1].ids.push(id.clone());
    lib.others.insert(
        "Junior".into(),
        Personal {
            child: true,
            allowed: [id.clone()].into(),
            ..Default::default()
        },
    );
    let raw = backup::export(&lib, Some(&s), &c, "scope", &index, 1700000000).unwrap();
    assert!(!raw.contains(".invalid"));
    assert!(!raw.contains("https"));
    let (other, skipped) = backup::restore(raw.as_bytes(), Some(&s), &c, "scope", &index).unwrap();
    assert_eq!(skipped, 0);
    assert!(other.data.favorites.contains(id));
    assert!(other.others["Junior"].allowed.contains(id));
    let mut conflict: serde_json::Value = serde_json::from_str(&raw).unwrap();
    let junior = &mut conflict["profiles"][1];
    junior["hiddenIDs"] = junior["allowedIDs"].clone();
    junior["hiddenGroups"] = serde_json::json!([{"sourceID":"unpaired","name":"Other"}]);
    let (guarded, missing) = backup::restore(
        conflict.to_string().as_bytes(),
        Some(&s),
        &c,
        "scope",
        &index,
    )
    .unwrap();
    assert_eq!(missing, 1);
    let junior = &guarded.others["Junior"];
    assert!(!junior.allowed.contains(id));
    assert!(!junior.permits("scope", &c.items[0]));
    let exported = backup::export(&guarded, Some(&s), &c, "scope", &index, 1700000000).unwrap();
    let (again, _) = backup::restore(exported.as_bytes(), Some(&s), &c, "scope", &index).unwrap();
    assert!(again.others["Junior"].hidden_items.contains(id));
    assert_eq!(other.data.resume(id), 30000);
    assert_eq!(other.pinned, lib.pinned);
    assert_eq!(other.lists[1].parent, Some(0));
    let different = Source::Playlist("https://other.invalid/demo".into());
    let (unpaired, skipped) =
        backup::restore(raw.as_bytes(), Some(&different), &c, "scope", &index).unwrap();
    assert!(unpaired.data.favorites.is_empty());
    assert!(skipped > 0);
    assert!(backup::restore(b"{}", Some(&s), &c, "scope", &index).is_err());
}
#[test]
fn password_rotation_migrates_all_profiles_and_loaded_episodes_once() {
    let account = |n: usize| dock_core::Source::Xtream {
        server: "https://stream.invalid".into(),
        username: "demo".into(),
        password: n.to_string(),
    };
    let before = account(1);
    let after = account(2);
    assert_eq!(before.id(), after.id());
    let old = prior_namespace(&before).unwrap();
    let stable = after.id();
    let series = Item {
        kind: Kind::Series,
        id: format!("{stable}:series:9"),
        ..Default::default()
    };
    let episode = Item {
        kind: Kind::Episode,
        id: format!("{stable}:series:9:episode:3"),
        ..Default::default()
    };
    let previous = item_key(&old, &series);
    let next = item_key(&stable, &series);
    let ep = item_key(&old, &episode);
    let mut lib = Library::default();
    lib.data.favorite(&previous);
    lib.last_episode.insert(previous.clone(), ep.clone());
    lib.record(&ep, 18., 53., 42);
    lib.others.insert(
        "Junior".into(),
        Personal {
            child: true,
            allowed: [previous].into(),
            ..Default::default()
        },
    );
    let map = migrated_ids(&old, &stable, &[series], &lib.references());
    assert!(lib.migrate(&old, &stable, &map));
    assert!(lib.others["Junior"].allowed.contains(&next));
    assert!(lib.data.favorites.contains(&next));
    let map = migrated_ids(
        &old,
        &stable,
        std::slice::from_ref(&episode),
        &lib.references(),
    );
    assert!(lib.migrate(&old, &stable, &map));
    let id = item_key(&stable, &episode);
    assert_eq!(lib.data.resume(&id), 18000);
    assert_eq!(lib.last_episode[&next], id);
    assert!(migrated_ids(&old, &stable, &[episode], &lib.references()).is_empty());
}

#[test]
fn window_scrolls_a_single_lane_at_partial_edges() {
    let w = Window {
        cols: 3,
        rows: 2,
        horizontal: true,
        len: 13,
        first: 6,
    };

    assert_eq!(w.step(5, 8), Some((8, 4)));

    assert_eq!(w.step(0, 4), Some((4, 0)));

    assert_eq!(w.step(4, 1), None);
    assert_eq!(w.step(4, 2), Some((6, 5)));

    let v = Window {
        cols: 3,
        rows: 2,
        horizontal: false,
        len: 13,
        first: 6,
    };
    assert_eq!(v.step(5, 2), Some((9, 3)));
    assert_eq!(v.step(0, 1), Some((3, 0)));

    assert_eq!(
        Window {
            cols: 3,
            rows: 2,
            horizontal: true,
            len: 13,
            first: 0
        }
        .reveal(12),
        (8, 4)
    );
    assert_eq!(
        Window {
            cols: 3,
            rows: 2,
            horizontal: false,
            len: 13,
            first: 0
        }
        .reveal(12),
        (9, 3)
    );
}

#[test]
fn catalogue_58772_preserves_title_on_axis_change_and_reaches_last_without_paging() {
    let len = 58_772;
    for horizontal in [false, true] {
        let mut w = Window {
            cols: 6,
            rows: 4,
            horizontal,
            len,
            first: 0,
        };
        let (forward, back, stride) = if horizontal { (8, 4, 4) } else { (2, 1, 6) };
        let mut slot = stride - 1;
        while let Some((first, next)) = w.step(slot, forward) {
            assert_eq!(first + next, (w.first + slot + stride).min(len - 1));
            assert!(first == w.first || first == w.first + stride);
            w.first = first;
            slot = next;
        }
        assert_eq!(w.first + slot, len - 1);
        let other = Window {
            horizontal: !horizontal,
            ..w
        };
        let (start, pos) = other.reveal(w.first + slot);
        assert_eq!(start + pos, len - 1);
        assert!(pos < other.cols * other.rows);
        while let Some((first, next)) = w.step(slot, back) {
            assert_eq!(first + next + stride, w.first + slot);
            w.first = first;
            slot = next;
        }
        assert_eq!(w.first, 0);
        assert_eq!(w.reveal(0), (0, 0));
    }
}

#[test]
fn dock_persists_order_without_losing_hidden_tv_and_resets() {
    let mut o = Options::default();

    assert_eq!(o.dock_destinations(true, false), vec![12, 13, 10, 14, 16]);
    assert_eq!(
        o.dock_destinations(true, true),
        vec![12, 13, 11, 10, 14, 16]
    );

    let original = o.dock_destinations(true, false);
    assert!(!o.apply_dock_order(&original, &original));
    assert!(!o.custom_order);
    assert!(o.apply_dock_order(&[16, 14, 10, 13, 12], &[12, 13, 10, 14, 16]));
    assert_eq!(o.dock_destinations(true, false), vec![16, 14, 10, 13, 12]);
    assert!(o.dock_destinations(false, true).contains(&11));

    let s = serde_json::to_string(&o).unwrap();
    let r: Options = serde_json::from_str(&s).unwrap();
    assert_eq!(
        r.dock_destinations(true, false),
        o.dock_destinations(true, false)
    );

    assert_eq!(move_dock_slot(&original, 0, 4), [13, 10, 14, 16, 12]);
    assert_eq!(r.dock_destinations(true, true), [11, 16, 14, 10, 13, 12]);

    o.reset_dock_order();
    assert_eq!(o.order, DESTINATIONS.to_vec());
    assert_eq!(o.dock_destinations(true, false), vec![12, 13, 10, 14, 16]);
}
#[test]
fn season_strip_centres_kept_episode_and_clamps_at_edges() {
    let mut clips = vec![];
    for (s, count) in [(1, 2), (4, 16), (7, 1)] {
        for _ in 0..count {
            clips.push(Item {
                group: format!("Saison {s}"),
                ..Default::default()
            })
        }
    }
    assert_eq!(seasons(&clips), [0..2, 2..18, 18..19]);
    assert_eq!(strip_first(9, 2, 18, 5), 7);
    assert_eq!(strip_first(16, 2, 18, 5), 13);
    assert_eq!(strip_first(18, 18, 19, 5), 18);
    assert_eq!(strip_first(0, 0, 2, 5), 0);
}

#[test]
fn live_categories_wrap_and_restore_only_permitted_channels() {
    let items = ["Sports", "Arts", "Sports", "Sports", ""]
        .into_iter()
        .map(|name| Item {
            group: name.to_owned(),
            kind: Kind::Live,
            ..Default::default()
        })
        .collect::<Vec<_>>();
    let mut list = Channels::from(&items, vec![2, 4, 0, 1], 0);
    assert_eq!(list.row, 2);
    list.category(-1, 0);
    assert_eq!(list.title(), "Sports");
    assert_eq!(list.ids(), [2, 0]);
    assert_eq!(list.row, 1);
    list.category(-1, 0);
    assert_eq!(list.ids(), [1]);
    list.locate(0);
    assert_eq!(list.ids(), [2, 4, 0, 1]);
    assert_eq!(list.row, 2);
}

#[test]
fn glass_is_ignored_when_old_profiles_and_snapshots_roundtrip() {
    let old: Options =
        serde_json::from_str(r#"{"liquid_glass":true,"theme":7,"edge":2,"loupe":4}"#).unwrap();
    let text = serde_json::to_string(&old).unwrap();
    assert!(!text.contains("liquid_glass"));
    let saved: Options = serde_json::from_str(&text).unwrap();
    assert_eq!((saved.theme, saved.edge, saved.loupe), (7, 2, 4));
    let mut lib = Library::default();
    lib.switch("Alex", false);
    let mut data = serde_json::to_value(&lib).unwrap();
    data["settings"]["liquid_glass"] = true.into();
    for x in data["others"].as_object_mut().unwrap().values_mut() {
        x["settings"]["liquid_glass"] = true.into()
    }
    let restored = Library::from_json(&data.to_string()).unwrap();
    assert!(!serde_json::to_string(&restored)
        .unwrap()
        .contains("liquid_glass"));
}
#[test]
fn glass_rises_gradually_and_respects_accessibility() {
    let zoom = |d| glass_magnification(d, 4, false, false);
    assert_eq!(zoom(0), 1.75);
    assert!(zoom(0) > zoom(1) && zoom(1) > zoom(2) && zoom(2) > zoom(3));
    assert_eq!(zoom(3), 1.);
    assert!(glass_magnification(0, 4, false, true) < zoom(0));
    assert_eq!(glass_magnification(0, 4, true, false), 1.);
    assert_eq!(glass_magnification(0, 0, false, false), 1.);
}
#[test]
fn glass_cells_never_collide_for_any_position_or_pin_count() {
    for count in 6..=12 {
        for i in 0..count {
            for loupe in 0..5 {
                let (span, cells) = glass_positions(count, Some(i), loupe, false, false);
                assert!(span < 1000.);
                let mut prev = -span / 2.;
                for (center, zoom) in cells {
                    assert!(center - GLASS_TILE * zoom / 2. - prev > 10.);
                    prev = center + GLASS_TILE * zoom / 2.;
                }
                assert!(prev + 10. < span / 2.);
                assert_eq!(
                    glass_positions(count, Some(i), loupe, true, false),
                    glass_positions(count, None, loupe, true, false)
                );
            }
        }
    }
}
#[test]
fn software_retry_preserves_route_and_cannot_loop() {
    let mut routes = Routes::new(&["a".into(), "b".into()], true, 3);
    assert!(!routes.retry_software());
    assert_eq!(routes.pop(), Some(("a".to_owned(), true)));
    assert!(routes.retry_software());
    assert!(routes.software());
    assert_eq!(routes.pop(), Some(("a".to_owned(), true)));
    assert!(!routes.retry_software());
    assert_eq!(routes.pop(), Some(("a".to_owned(), false)));
    assert_eq!(routes.pop(), Some(("b".to_owned(), true)));
    assert!(!routes.retry_software());
    assert_eq!(routes.pop(), Some(("b".to_owned(), false)));
    assert!(!routes.more());
}
#[test]
fn portable_preserves_a_series_shortcut_and_the_next_unplayed_episode() {
    let source = dock_core::Source::Xtream {
        server: "https://example.invalid".into(),
        username: "demo".into(),
        password: "local".into(),
    };
    let scope = source.id();
    let series = Item {
        kind: Kind::Series,
        id: format!("{scope}:series:25"),
        ..Default::default()
    };
    let catalog = Catalog {
        items: vec![series.clone()],
        guide_url: None,
    };
    let ep = |i| Item {
        kind: Kind::Episode,
        id: format!("{}:episode:{i}", series.id),
        ..Default::default()
    };
    let index = Index::from_catalog(&catalog, &scope);
    let series_id = &index.keys[0];
    let mut lib = Library::default();
    let pinned = item_key(&scope, &ep(14));
    let next = item_key(&scope, &ep(33));
    lib.remember_episode(Some(&source), &ep(14));
    lib.remember_episode(Some(&source), &ep(33));
    lib.toggle_pin(series_id.clone());
    lib.episode_pins.insert(series_id.clone(), pinned.clone());
    lib.last_episode.insert(series_id.clone(), next.clone());
    lib.recent.push(series_id.clone());
    lib.record(&pinned, 36., 500., 1700000000);
    let raw = backup::export(&lib, Some(&source), &catalog, &scope, &index, 1700000000).unwrap();
    assert!(raw.contains(":episode-25-14") && raw.contains(":episode-25-33"));
    assert!(!raw.contains(".invalid") && !raw.contains("unresolved"));
    let (mut second, skipped) =
        backup::restore(raw.as_bytes(), Some(&source), &catalog, &scope, &index).unwrap();
    assert_eq!(skipped, 0);
    assert_eq!(second.episode_pins[series_id], pinned);
    assert_eq!(second.last_episode[series_id], next);
    assert_eq!(second.data.resume(&pinned), 36000);
    assert_eq!(second.recent, std::slice::from_ref(series_id));
    second.clear_history();
    assert!(second.episode_refs.contains_key(&pinned));
    assert!(!second.episode_refs.contains_key(&next));
}
#[test]
fn compressed_snapshot_roundtrips_old_settings_and_rejects_bad_data() {
    let mut lib = Library::default();
    lib.settings.theme = 6;
    lib.settings.catalog_frequency = catalog_cache::Frequency::ThreeDays;
    lib.record("m", 210., 400., 80);
    let json = serde_json::to_string(&lib).unwrap();
    let mut packed = backup::pack(&json).unwrap();
    assert!(packed.len() < json.len());
    let restored = Library::from_json(&backup::unpack(&packed).unwrap()).unwrap();
    assert_eq!(restored.data.resume("m"), 210000);
    assert_eq!(restored.settings.theme, 6);
    assert_eq!(
        restored.settings.catalog_frequency,
        catalog_cache::Frequency::ThreeDays
    );
    packed.pop();
    assert!(backup::unpack(&packed).is_none());
    assert!(backup::pack(&"x".repeat(dock_core::portable::LIMIT + 1)).is_none());
}

#[test]
fn preview_delay_and_tv_live_cache_follow_original_policy() {
    let mut o = Options::default();
    assert!(o.preview_on(true));
    for (i, seconds) in [1, 3, 5, 10].into_iter().enumerate() {
        o.preview_delay = i;
        assert_eq!(o.preview_seconds(), seconds);
    }
    assert_eq!(o.effective_cache(&[], 10, true), 3000);
    assert_eq!(o.effective_cache(&[1, 2], 10, true), 5000);
    assert_eq!(o.effective_cache(&[1, 2, 3, 4], 10, true), 8000);
    assert_eq!(o.effective_cache(&[], 10, false), 1500);
    o.cache = 5000;
    assert_eq!(o.effective_cache(&[1, 2], 10, false), 8000);
    assert_eq!(o.effective_cache(&[1, 2], 10, true), 8000);
}

#[test]
fn sort_preserves_equal_ranks_missing_dates_day_zero_and_legacy_alpha() {
    use CatalogOrder::*;
    let mut c = Catalog {
        items: (0..4).map(movie).collect(),
        ..Default::default()
    };
    let q = Query {
        scope: 0,
        tab: 2,
        text: String::new(),
        source: String::new(),
        facet: None,
        group: None,
        list: None,
    };
    let mut p = Personal::default();
    let rows = q.results(&c, &p);
    assert!(!Recent.available(&c, &rows));
    c.items[0].title = "Zèbre [2021]".into();
    c.items[1].title = "Été".into();
    c.items[1].rating_milli = Some(8412);
    c.items[1].added_on = Some(0);
    c.items[2].title = "ÉTÉ".into();
    c.items[2].year = Some(2022);
    c.items[2].added_on = Some(22);
    c.items[3].rating_milli = Some(8413);
    c.items[3].added_on = Some(22);
    c.items[3].title = "Film".into();
    assert!(Recent.available(&c, &rows));
    for (order, expected) in [
        (Provider, [0, 1, 2, 3]),
        (Name, [1, 2, 3, 0]),
        (Recent, [2, 3, 1, 0]),
        (Year, [2, 0, 1, 3]),
        (Rating, [3, 1, 0, 2]),
    ] {
        p.settings.catalog_order = order;
        assert_eq!(q.results(&c, &p), expected);
    }
    p.settings = serde_json::from_str(r#"{"alpha":true}"#).unwrap();
    assert_eq!(q.results(&c, &p), [1, 2, 3, 0]);
}

#[test]
fn legacy_appearance_is_visible_and_reset_preserves_playback_and_dock() {
    let mut s: Options = serde_json::from_str(
        r#"{"theme":3,"edge":2,"skip":30,"cache":700,"color":2,"layout":1,"spacing":2}"#,
    )
    .unwrap();
    assert!(s.artwork && s.shade == 0);
    s.shade = 3;
    s.artwork = false;
    s.custom_themes.insert(2, 5);
    s.custom_backdrops.insert(3, 3);
    s.edit_plan(1).toggle("tv-2");
    let mut s: Options = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
    assert!(!s.artwork && s.shade == 3);
    assert_eq!((s.layout, s.spacing), (1, 2));
    s.reset_appearance();
    assert!(s.artwork && s.shade == 0 && s.theme == 0 && s.color == 0);
    assert_eq!((s.layout, s.spacing), (0, 0));
    assert!(s.custom_themes.is_empty() && s.custom_backdrops.is_empty() && s.slides.is_empty());
    assert_eq!((s.edge, s.skip, s.cache), (2, 30, 700));
}

#[test]
fn automatic_live_fallback_uses_vlc_transport_even_with_one_retry() {
    let hls = "https://media.invalid/live/a/b/123.m3u8";
    let ts = "https://media.invalid/live/a/b/123.ts";
    for (a, b, vlc) in [(hls, ts, false), (ts, hls, true)] {
        let urls = [a.to_owned(), b.to_owned()];
        let order = [(a, vlc), (b, !vlc), (a, !vlc), (b, vlc)];
        for retries in 0..4 {
            let mut r = Routes::live(&urls, vlc, retries);
            for (url, engine) in &order[..=retries] {
                assert_eq!(r.pop(), Some((url.to_string(), *engine)));
            }
            assert!(r.pop().is_none());
        }
    }
    for second in [ts.replace("123", "124"), format!("{ts}?id=4")] {
        let mut r = Routes::live(&[hls.into(), second], false, 1);
        r.pop();
        assert_eq!(r.pop(), Some((hls.to_owned(), true)));
    }
}

#[test]
fn library_uses_the_current_episode_and_retains_an_unstarted_next_episode() {
    let mut profile = Personal::default();
    profile.data.record("episode1", 30_000, 120_000, 10);
    assert_eq!(profile.library_progress("series"), None);
    profile
        .last_episode
        .insert("series".into(), "episode1".into());
    assert_eq!(profile.library_progress("series"), Some(0.25));
    profile
        .last_episode
        .insert("series".into(), "episode2".into());
    assert_eq!(profile.library_progress("series"), Some(0.0));
    profile.clear_history();
    assert_eq!(profile.library_progress("series"), None);
}
