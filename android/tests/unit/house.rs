use super::*;
use crate::browse::{adjacent, demo, demo_episodes, Landing, LandingState};
use dock_core::Catalog;
use std::time::{Duration, Instant};
#[test]
fn remember_profiles_and_child_grants_after_restart() {
    let mut house = House::default();
    let dir = std::env::temp_dir().join(format!("dock-android-profiles-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let old = Library {
        favorites: ["opaque".into()].into_iter().collect(),
        ..Default::default()
    };
    fs::write(dir.join("library.json"), serde_json::to_vec(&old).unwrap()).unwrap();
    let loaded = House::open(&dir).unwrap();
    assert!(loaded.current.library.favorites.contains("opaque"));
    assert!(house.add("Junior", true).is_err());
    assert!(!house.set_pin("1"));
    assert!(!house.set_pin("abcd"));
    assert!(house.set_pin("129076"));
    house.add("Junior", true).unwrap();
    house.others[0].allowed.insert("demo-2".into());
    house.switch(0, "", 100).unwrap();
    assert!(house.add("Other", false).is_err());
    assert!(!house.set_pin("1122"));
    let mut b = Browser::new(demo(), false);
    Selection::default().apply(&mut b, &house.current, "demo");
    assert_eq!(b.matches, vec![2]);
    let hidden = Selection {
        deck: Deck::Hidden,
        ..Default::default()
    };
    hidden.apply(&mut b, &house.current, "demo");
    assert!(b.matches.is_empty());
    for _ in 0..5 {
        assert!(house.switch(0, "bad", 100).is_err());
    }
    house.save(&dir).unwrap();
    let raw = fs::read_to_string(dir.join("profiles.json")).unwrap();
    assert!(!raw.contains("129076"));
    let mut house = House::open(&dir).unwrap();
    assert!(house.current.child);
    assert!(house.switch(0, "129076", 110).is_err());
    house.switch(0, "129076", 161).unwrap();
    assert!(!house.current.child);
    fs::write(dir.join("profiles.json"), b"{").unwrap();
    assert!(House::open(&dir).is_err());
    fs::remove_dir_all(&dir).unwrap();
}
#[test]
fn forbidden_label_and_profile_collision() {
    let mut h = House::default();
    for bad in [
        "",
        "  ",
        "abc\nxyz",
        "https://example.invalid",
        "password=anything",
        "username:entry",
        "MAISON",
    ] {
        assert!(h.add(bad, false).is_err());
    }
    h.add("Voyage", false).unwrap();
    assert!(h.add("voyage", false).is_err());
}
#[test]
fn folder_order_hidden_category_and_watch_state() {
    let mut p = Member::new("A", false);
    let mut b = Browser::new(demo(), false);
    p.folders.push(Folder {
        name: "X".into(),
        section: Section::Dock,
        ids: vec!["demo-2".into(), "demo-0".into()],
        parent: None,
    });
    let mut selection = Selection {
        deck: Deck::Folder(0),
        ..Default::default()
    };
    selection.apply(&mut b, &p, "a");
    assert_eq!(b.matches, vec![2, 0]);
    p.groups
        .insert(("a".into(), b.catalog.items[2].group.clone()));
    selection.apply(&mut b, &p, "a");
    assert_eq!(b.matches, vec![0]);
    selection.apply(&mut b, &p, "b");
    assert_eq!(b.matches, vec![2, 0]);
    selection.watched = 3;
    p.record(&b.catalog.items[0], 25000, 144000, 99);
    selection.apply(&mut b, &p, "a");
    assert_eq!(b.matches, vec![0]);
    p.toggle_seen("demo-0");
    selection.apply(&mut b, &p, "a");
    assert!(b.matches.is_empty());
    selection.watched = 1;
    selection.apply(&mut b, &p, "a");
    assert_eq!(b.matches, vec![0]);
    p.settings.private = true;
    p.record(&b.catalog.items[0], 71000, 144000, 100);
    assert_eq!(p.library.history["demo-0"].at, 25000);
    assert_eq!(p.resume("demo-0"), 0);
    p.purge();
    assert!(p.library.history.is_empty());
    assert!(p.seen.is_empty());
}
#[test]
fn next_episode_without_wrap_and_follow_updates() {
    let mut f = Follow::default();
    let ep = demo_episodes();
    f.observe(&ep[..1]);
    assert!(f.new.is_empty());
    f.observe(&ep);
    assert!(f.new.contains(&ep[1].id));
    f.observe(&ep[..1]);
    assert!(f.new.is_empty());
    let b = Browser::new(
        Catalog {
            items: ep.clone(),
            guide_url: None,
        },
        true,
    );
    assert_eq!(adjacent(&b, &ep[0], true, Kind::Episode, false), Some(1));
    assert_eq!(adjacent(&b, &ep[1], true, Kind::Episode, false), None);
    assert_eq!(adjacent(&b, &ep[1], true, Kind::Episode, true), Some(0));
    assert_eq!(adjacent(&b, &ep[0], false, Kind::Episode, true), Some(1));
}
#[test]
fn automatic_live_retry_retains_a_working_decoder_once_only() {
    use super::Engine::*;
    assert!(Auto.automatic_retry(1, true, true, false) == Auto);
    assert!(Auto.automatic_retry(2, true, true, false) == Software);
    assert!(Auto.automatic_retry(1, true, false, false) == Software);
    assert!(Software.automatic_retry(2, true, false, false) == Android);
    assert!(Auto.automatic_retry(1, false, true, false) == Software);
    assert!(Software.automatic_retry(2, false, true, true) == Software);
}

#[test]
fn seek_protects_progress_from_spurious_clock_and_retries_once() {
    let now = Instant::now();
    let mut landing = Landing::default();
    landing.expect(900000, now);
    assert_eq!(landing.observe(0, now), LandingState::Wait);
    assert_eq!(
        landing.observe(0, now + Duration::from_secs(2)),
        LandingState::Seek(900000)
    );
    assert_eq!(
        landing.observe(1000, now + Duration::from_secs(7)),
        LandingState::Wait
    );
    assert_eq!(
        landing.observe(2000, now + Duration::from_secs(10)),
        LandingState::Failed
    );
    landing.expect(900000, now);
    assert_eq!(landing.observe(900500, now), LandingState::Ready);
}
#[test]
fn remote_short_hold_cancel_edit_and_submit() {
    use crate::browse::{center_key, EditAction, Entry};
    let mut held = false;
    assert_eq!(center_key(&mut held, 23, true, 0, false), None);
    assert_eq!(center_key(&mut held, 23, false, 0, false), Some(23));
    assert_eq!(center_key(&mut held, 23, true, 0, false), None);
    assert_eq!(center_key(&mut held, 23, true, 1, false), Some(186));
    assert_eq!(center_key(&mut held, 23, true, 4, false), None);
    assert_eq!(center_key(&mut held, 23, false, 0, false), None);
    assert_eq!(center_key(&mut held, 66, true, 0, false), None);
    assert_eq!(center_key(&mut held, 66, false, 0, true), None);
    let mut editor = Entry::default();
    for code in [23, 22, 23, 20, 23, 67, 7, 16] {
        assert_eq!(editor.remote(code), EditAction::Continue);
    }
    assert_eq!(editor.value, "ab09");
    assert_eq!(editor.remote(4), EditAction::Cancel);
    assert_eq!(editor.remote(82), EditAction::Paste);
    assert_eq!(editor.remote(85), EditAction::Submit);
}
#[test]
fn selected_document_can_only_supply_m3u_data() {
    use crate::browse::document;
    for input in [
        "",
        "file:///tmp/private",
        "https://example.invalid",
        "{ \"format\":\"other\" }",
    ] {
        assert!(document(input.as_bytes()).is_err());
    }
    let data = "\u{feff}#EXTM3U\n#EXTINF:-1,Titre\nhttps://example.invalid/item.ts\n";
    let text = document(data.as_bytes()).unwrap();
    let catalog = dock_core::parse_m3u(&text, "").unwrap();
    assert_eq!(catalog.items[0].title, "Titre");
}
#[test]
fn returning_from_an_ordinary_stream_preserves_the_visible_grid() {
    let mut p = Member::default();
    let mut b = Browser::new(crate::browse::showroom(), false);
    b.filter = 1;
    let mut s = Selection::default();
    assert!(!s.affected_by_history(&b, &p));
    b.filter = 5;
    assert!(s.affected_by_history(&b, &p));
    b.filter = 2;
    s.watched = 1;
    assert!(s.affected_by_history(&b, &p));
    s.watched = 0;
    s.deck = Deck::Recent;
    assert!(s.affected_by_history(&b, &p));
    s.deck = Deck::All;
    p.settings.minutes = 30;
    assert!(s.affected_by_history(&b, &p));
}
#[test]
fn selection_tracks_id_after_reordering_or_refresh() {
    let mut b = Browser::new(demo(), false);
    b.selected = 0;
    let p = Member::new("Maison", false);
    for order in [1, 3, 2, 0] {
        Selection {
            sort: order,
            ..Default::default()
        }
        .apply(&mut b, &p, "demo");
        assert_eq!(b.current().unwrap().id, "demo-0");
    }
}

#[test]
fn original_recent_order_uses_source_dates_and_stable_provider_order_for_ties() {
    let mut b = Browser::new(crate::browse::showroom(), false);
    b.matches = vec![0, 1, 2, 3, 4];
    for (i, date) in [None, Some(99), Some(102), Some(99), None]
        .into_iter()
        .enumerate()
    {
        b.catalog.items[i].added_on = date
    }
    let mut member = Member::new("Maison", false);
    member.record(&b.catalog.items[0], 20_000, 90_000, 1000);
    Selection {
        sort: 4,
        ..Default::default()
    }
    .refine(&mut b, &member, "demo");
    assert_eq!(b.matches, [2, 1, 3, 0, 4]);
}

#[test]
fn old_profiles_keep_playback_and_can_turn_resume_off_without_erasing_history() {
    let mut member = Member::new("Salon", false);
    member.settings = serde_json::from_str("{}").unwrap();
    let it = demo().items.remove(0);
    member.record(&it, 20_000, 90_000, 1);
    assert!(member.settings.start_playing && member.settings.autoplay);
    assert!(!member.settings.unlimited_live && !member.settings.muted);
    assert_eq!(member.resume(&it.id), 20_000);
    member.settings.offer_resume = false;
    assert_eq!(member.resume(&it.id), 0);
    member.settings.offer_resume = true;
    assert_eq!(member.resume(&it.id), 20_000);
}

#[test]
fn preview_toggle_and_graphics_presets_retain_the_selected_interval() {
    let mut profile: Settings = serde_json::from_str(r#"{"preview_delay":5}"#).unwrap();
    assert_eq!(profile.interval(), 5);
    profile.enable_preview(false);
    assert_eq!(profile.preview_delay, 0);
    profile.cycle_interval();
    assert_eq!((profile.interval(), profile.preview_delay), (10, 0));
    let mut restored: Settings =
        serde_json::from_str(&serde_json::to_string(&profile).unwrap()).unwrap();
    restored.enable_preview(true);
    assert_eq!(restored.preview_delay, 10);
    restored.preset(2);
    assert_eq!((restored.interval(), restored.preview_delay), (10, 0));
    restored.preset(1);
    assert_eq!(restored.preview_delay, 10);
    for value in [1, 3, 5, 10] {
        restored.cycle_interval();
        assert_eq!(restored.preview_delay, value);
    }
}

#[test]
fn manual_motion_or_glass_leaves_auto_but_tv_preview_does_not() {
    let mut profile = Settings::default();
    profile.preset(3);
    let automatic = profile.level();
    profile.enable_preview(profile.preview_delay == 0);
    assert_eq!(profile.quality, 3);
    assert!(!profile.custom_graphics());
    profile.toggle_motion();
    assert_eq!(profile.quality, automatic);
    assert!(profile.custom_graphics());
    profile.toggle_motion();
    assert!(!profile.custom_graphics());
    profile.preset(3);
    profile.toggle_glass();
    assert_eq!(profile.quality, automatic);
    assert!(profile.custom_graphics());
    profile.preset(2);
    assert!(!profile.custom_graphics());
    assert_eq!(profile.preview_delay, 0);
}

#[test]
fn rapid_zaps_cancel_when_returning_to_the_current_stream_and_revalidate_the_slot() {
    use crate::browse::{showroom, PendingZap};
    let mut list = Browser::new(showroom(), false);
    list.filter = 1;
    list.refresh(&Library::default());
    let first = list.current().unwrap().clone();
    let now = Instant::now();
    let mut pending = None;
    PendingZap::step(&mut pending, &list, &first, true, now);
    let next = pending.as_ref().unwrap();
    assert_eq!(next.slot, 1);
    assert_eq!(next.due, now + Duration::from_millis(220));
    assert_ne!(next.target(&list).unwrap().id, first.id);
    PendingZap::step(&mut pending, &list, &first, false, now);
    assert!(pending.is_none());
    PendingZap::step(&mut pending, &list, &first, false, now);
    let last = pending.unwrap();
    assert_eq!(last.slot, list.matches.len() - 1);
    list.matches.swap(last.slot, 0);
    assert!(last.target(&list).is_none());
    list.matches.truncate(1);
    assert!(last.target(&list).is_none());
}

#[test]
fn live_sharpen_does_not_override_decoder_or_change_vod() {
    for enhance in [false, true] {
        assert_eq!(
            Engine::Auto.vlc_options(Kind::Live, enhance),
            (true, false, false)
        );
        assert_eq!(
            Engine::Hardware.vlc_options(Kind::Live, enhance),
            (true, true, false)
        );
        assert_eq!(
            Engine::Software.vlc_options(Kind::Live, enhance),
            (false, false, false)
        );
    }
    assert_eq!(
        Engine::Auto.vlc_options(Kind::Movie, true),
        (false, false, true)
    );
    assert_eq!(
        Engine::Hardware.vlc_options(Kind::Episode, false),
        (true, true, false)
    );
}

#[test]
fn remembered_regions_are_isolated_by_profile_source_room_and_survive_restart() {
    use regions::{COUNTRY, LANGUAGE};
    let dir = std::env::temp_dir().join(format!("dock-android-regions-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let mut h = House::default();
    let read = |member: &Member, source, room| Selection::for_room(member, source, room, Deck::All);
    h.current
        .remember_region("one", 1, COUNTRY, &["FR".into(), "GB".into()]);
    h.current
        .remember_region("one", 2, LANGUAGE, &["fr".into(), "es".into()]);
    h.current
        .remember_region("one", 3, LANGUAGE, &["en".into()]);
    h.current
        .remember_region("two", 2, LANGUAGE, &["de".into()]);
    h.current
        .remember_region("one", 0, LANGUAGE, &["de".into()]);
    h.add("Deuxième", false).unwrap();
    h.switch(0, "", 1).unwrap();
    assert!(read(&h.current, "one", 1).countries.is_empty());
    h.current.remember_region("one", 1, COUNTRY, &["NL".into()]);
    h.save(&dir).unwrap();

    let mut h = House::open(&dir).unwrap();
    assert_eq!(read(&h.current, "one", 1).countries, ["NL"]);
    h.switch(0, "", 2).unwrap();
    assert_eq!(read(&h.current, "one", 1).countries, ["FR", "GB"]);
    assert_eq!(read(&h.current, "one", 2).languages, ["fr", "es"]);
    assert_eq!(read(&h.current, "one", 3).languages, ["en"]);
    assert!(read(&h.current, "one", 0).languages.is_empty());
    assert!(Selection::for_room(&h.current, "one", 2, Deck::Hidden)
        .languages
        .is_empty());
    h.current.clear_regions("one", 2);
    h.save(&dir).unwrap();
    let h = House::open(&dir).unwrap();
    assert!(read(&h.current, "one", 2).languages.is_empty());
    assert_eq!(read(&h.current, "one", 3).languages, ["en"]);
    assert_eq!(read(&h.current, "two", 2).languages, ["de"]);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn checkbox_draft_and_saved_search_keep_separate_choices() {
    let legacy: Member = serde_json::from_str(r#"{"smart":[{"language":"fr"}]}"#).unwrap();
    let mut active = Selection::from_rule(legacy.smart[0].clone());
    assert_eq!(active.languages, ["fr"]);
    let mut draft = regions::Draft(active.languages.clone());
    assert_eq!(draft.checkbox(regions::LANGUAGE, "fr", 1), "☑  French");
    assert_eq!(draft.checkbox(regions::COUNTRY, "", 2), "☐  Tous les pays");
    draft.toggle("es".into());
    assert!(draft.checked("ES") && draft.checked("fr"));
    assert_eq!(active.languages, ["fr"]);
    draft.toggle("FR".into());
    assert_eq!(draft.0, ["es"]);
    draft.toggle(String::new());
    assert!(draft.checked(""));
    let stored = Rule {
        countries: vec!["FR".into(), "CA".into()],
        ..Default::default()
    };
    active = Selection::from_rule(
        serde_json::from_slice(&serde_json::to_vec(&stored).unwrap()).unwrap(),
    );
    assert!(active.languages.is_empty());
    assert_eq!(active.countries, ["FR", "CA"]);
}

#[test]
fn regions_filter_real_items_by_union_before_grouping_and_hide_ungranted_items() {
    let mut p = Member::new("Adulte", false);
    p.settings.language = 2;
    let items = [
        (Kind::Live, "FR | Paris"),
        (Kind::Live, "GB | London"),
        (Kind::Live, "XXL"),
        (Kind::Movie, "FR | Films"),
        (Kind::Movie, "ES | Films"),
        (Kind::Movie, "EN | Films"),
        (Kind::Series, "FR | Séries"),
        (Kind::Series, "ES | Séries"),
        (Kind::Series, "EN | Séries"),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (kind, group))| Item {
        kind,
        group: group.into(),
        id: i.to_string(),
        title: format!("Titre {i}"),
        ..Default::default()
    })
    .collect();
    let mut b = Browser::new(
        Catalog {
            items,
            guide_url: None,
        },
        false,
    );
    let mut live = Selection {
        countries: vec!["FR".into(), "GB".into()],
        ..Default::default()
    };
    b.filter = 1;
    live.apply(&mut b, &p, "one");
    assert_eq!(b.matches, [0, 1]);
    assert!(b.region_label.contains("France"));
    p.hidden.insert("0".into());
    live.apply(&mut b, &p, "one");
    assert_eq!(b.matches, [1]);
    live.countries = vec!["unclassified".into()];
    live.apply(&mut b, &p, "one");
    assert_eq!(b.matches, [2]);
    let films = Selection {
        languages: vec!["fr".into(), "es".into()],
        ..Default::default()
    };
    for (room, expected) in [(2, [3, 4]), (3, [6, 7])] {
        b.filter = room;
        films.apply(&mut b, &p, "one");
        assert_eq!(b.matches, expected);
        assert!(b.region_label.contains('·'));
        let groups = b.sidebar_groups(&p, "one", room, false);
        assert_eq!(groups.total, 2);
        assert!(groups.rows.iter().all(|(g, _)| !g.starts_with("EN")));
    }
}

#[test]
fn category_visibility_counts_order_and_reset_are_independent_of_region_choices() {
    use dock_core::sidebar::CategoryOrder;
    let items = ["FR | A", "GB | B", "FR | C", "GB | D", "FR | A", "FR | E"]
        .into_iter()
        .enumerate()
        .map(|(i, group)| Item {
            id: i.to_string(),
            group: group.into(),
            kind: Kind::Live,
            ..Default::default()
        })
        .collect();
    let mut b = Browser::new(
        Catalog {
            items,
            guide_url: None,
        },
        false,
    );
    b.filter = 1;
    let mut p = Member::new("Junior", true);
    p.allowed
        .extend(["0", "1", "2", "3", "4"].map(str::to_string));
    p.library
        .favorites
        .extend(["1", "2", "5"].map(str::to_string));
    let mut selection = Selection::default();
    selection.apply(&mut b, &p, "a");
    let groups = b.sidebar_groups(&p, "a", 1, false);
    assert_eq!((groups.total, groups.stars), (5, 2));
    assert_eq!(
        groups.rows,
        [("FR | A", 2), ("GB | B", 1), ("FR | C", 1), ("GB | D", 1)]
    );
    p.edit_categories("a", 1, |order| {
        assert!(order.swap(&groups.rows, 1, 2, |r| r.0));
        assert!(order.pin("GB | D"));
        assert!(!order.swap(&groups.rows, 2, 3, |r| r.0));
    });
    let groups = b.sidebar_groups(&p, "a", 1, false);
    assert_eq!(
        groups.rows,
        [("GB | D", 1), ("FR | A", 2), ("FR | C", 1), ("GB | B", 1)]
    );
    assert_eq!(b.matches, [0, 1, 2, 3, 4]);
    selection.countries = vec!["FR".into(), "CA".into()];
    p.remember_region("a", 1, regions::COUNTRY, &selection.countries);
    selection.apply(&mut b, &p, "a");
    let groups = b.sidebar_groups(&p, "a", 1, false);
    assert_eq!((groups.total, groups.stars), (3, 1));
    assert_eq!(groups.rows, [("FR | A", 2), ("FR | C", 1)]);
    p.edit_categories("a", 1, |order| {
        assert!(order.swap(&groups.rows, 0, 1, |r| r.0))
    });
    let mut restored: Member = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
    Selection::default().apply(&mut b, &restored, "a");
    assert_eq!(
        b.sidebar_groups(&restored, "a", 1, false).rows,
        [("GB | D", 1), ("FR | C", 1), ("FR | A", 2), ("GB | B", 1)]
    );
    assert!(restored.category_order("a", 2).is_none());
    assert!(restored.category_order("b", 1).is_none());
    assert!(Member::default().category_order("a", 1).is_none());
    restored.edit_categories("a", 1, CategoryOrder::reset);
    assert!(restored.category_order("a", 1).is_none());
    assert_eq!(
        b.sidebar_groups(&restored, "a", 1, false).rows[0],
        ("FR | A", 2)
    );
    assert_eq!(
        Selection::for_room(&restored, "a", 1, Deck::All).countries,
        ["FR", "CA"]
    );
    assert_eq!(regions::name(regions::COUNTRY, "GB", 1), "United Kingdom");
    assert_eq!(regions::name(regions::LANGUAGE, "es", 1), "Spanish");
}
