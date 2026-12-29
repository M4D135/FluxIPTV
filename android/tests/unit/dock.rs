use super::*;
use crate::{
    browse::showroom,
    house::{Folder, House},
};
#[test]
fn legacy_profiles_and_invalid_room_order_keep_every_button_once() {
    let old: Member =
        serde_json::from_str(r#"{"name":"Avant","settings":{"dock_top":true}}"#).unwrap();
    assert!(old.settings.dock_top);
    assert_eq!(old.settings.dock_recent, 3);
    assert!(old.settings.dock_resume);
    assert_eq!(old.dock.rooms(), [0, 1, 2, 3, 4, 5]);
    let mut dock = Dock {
        order: vec![4, 1, 1, 99, 4],
        ..Default::default()
    };
    assert_eq!(dock.rooms(), [4, 1, 0, 2, 3, 5]);
    assert!(dock.swap(&Key::Room(1), &Key::Room(0)));
    assert_eq!(dock.rooms(), [4, 0, 1, 2, 3, 5]);
    assert!(!dock.swap(&Key::Room(4), &Key::Title("x".into())));
    dock.focus = Some(Key::Folder(3));
    dock.forget_folder(1);
    assert_eq!(dock.focus, Some(Key::Folder(2)));
    dock.forget_folder(2);
    assert_eq!(dock.focus, None);
}
#[test]
fn reordered_pins_and_focus_survive_relaunch_and_catalogue_reordering() {
    let mut house = House::default();
    house.add("Deux", false).unwrap();
    let dir = std::env::temp_dir().join(format!("dock-android-order-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let dock = &mut house.current.dock;
    assert!(dock.swap(&Key::Room(0), &Key::Room(2)));
    for k in ["demo-film-3", "another-catalogue", "demo-tv-1"] {
        assert!(dock.toggle(k));
    }
    let tv = Key::Title("demo-tv-1".into());
    let film = Key::Title("demo-film-3".into());
    assert!(dock.swap(&tv, &film));
    dock.focus = Some(tv.clone());
    house.save(&dir).unwrap();
    let mut house = House::open(&dir).unwrap();
    let mut b = Browser::new(showroom(), false);
    b.catalog.items.reverse();
    let bar = Bar::build(&b, &house.current, "demo");
    assert_eq!(bar.tiles[0].key, Key::Room(2));
    assert_eq!(bar.tiles[6].key, tv);
    assert_eq!(bar.tiles[7].key, film);
    let at = bar.index(house.current.dock.focus.as_ref());
    assert_eq!(bar.tiles[at].label, "Panorama 2");
    assert_eq!(
        b.catalog.items[bar.tiles[at].art().unwrap()].id,
        "demo-tv-1"
    );
    assert_eq!(house.current.dock.pins[1], "another-catalogue");
    assert!(house.current.dock.toggle("demo-tv-1"));
    assert!(house.current.dock.focus.is_none());
    house.switch(0, "", 123).unwrap();
    assert_eq!(house.current.dock.rooms(), [0, 1, 2, 3, 4, 5]);
    assert!(house.current.dock.pins.is_empty());
    let raw = std::fs::read_to_string(dir.join("profiles.json")).unwrap();
    assert!(!raw.contains("Panorama"));
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn first_press_wraps_repeats_stop_and_live_column_retains_row() {
    let p = Member::default();
    let b = Browser::new(showroom(), false);
    let bar = Bar::build(&b, &p, "demo");
    assert_eq!(bar.shift(0, 21, true), 5);
    assert_eq!(bar.shift(5, 22, true), 0);
    assert_eq!(bar.shift(5, 22, false), 5);
    assert_eq!(bar.shift(0, 21, false), 0);
    let tv = &bar.tiles[0];
    assert_eq!(tv.items, [0, 1, 6, 7, 12, 13, 18, 19]);
    assert_eq!(tv.total, 24);
    assert_eq!(tv.step(None, 19, true), Some(0));
    let mut dock = Dock::default();
    tv.remember(&b, &mut dock, Some(3));
    assert_eq!(tv.entry(&b, &dock), Some(3));
    dock.shelf[0] = Some("unavailable".into());
    assert_eq!(tv.entry(&b, &dock), Some(0));
    assert_eq!(tv.step(Some(1), 21, true), Some(7));
    assert_eq!(tv.step(Some(1), 21, false), Some(1));
    assert_eq!(tv.step(Some(6), 22, true), Some(0));
    assert_eq!(tv.step(Some(6), 20, true), Some(7));
    assert_eq!(tv.step(Some(7), 20, true), None);
    assert_eq!(tv.step(Some(7), 4, true), None);
    let films = &bar.tiles[1];
    assert_eq!(films.step(Some(4), 22, true), Some(5));
    assert_eq!(films.shelf(Some(5)).0, 5);
    assert_eq!(films.shelf(Some(11)).1.len(), 2);
    assert_eq!(films.step(Some(11), 22, true), Some(0));
}
#[test]
fn history_resume_and_pins_are_unique_and_respect_private_mode() {
    let b = Browser::new(showroom(), false);
    let mut p = Member::new("Maison", false);
    for id in 24..27 {
        p.record(&b.catalog.items[id], 6100, 100000, id as u64);
    }
    p.dock.toggle("demo-film-2");
    let bar = Bar::build(&b, &p, "demo");
    let all: Vec<_> = bar
        .tiles
        .iter()
        .chain(&bar.extra)
        .filter_map(Tile::art)
        .collect();
    assert_eq!(all, [26, 25, 24]);
    let resumed: Vec<_> = bar
        .tiles
        .iter()
        .chain(&bar.extra)
        .filter(|x| x.resumable)
        .filter_map(Tile::art)
        .collect();
    assert_eq!(resumed, [25]);
    p.settings.private = true;
    let bar = Bar::build(&b, &p, "demo");
    assert_eq!(bar.tiles.len(), 7);
    p.settings.private = false;
    p.settings.dock_recent = 0;
    p.settings.dock_resume = false;
    assert_eq!(Bar::build(&b, &p, "demo").tiles.len(), 7);
}
#[test]
fn hidden_or_ungranted_items_never_enter_a_tile_or_the_shelf() {
    let mut b = Browser::new(showroom(), false);
    let mut p = Member::new("Enfant", true);
    let keys = vec![
        "demo-film-1".to_string(),
        "demo-tv-1".to_string(),
        "demo-film-0".to_string(),
    ];
    p.allowed.extend(keys[..2].iter().cloned());
    p.hidden.insert(keys[0].clone());
    p.dock.pins = keys.clone();
    p.folders.push(Folder {
        section: Section::Dock,
        name: "Films".into(),
        parent: None,
        ids: keys,
    });
    p.record(&b.catalog.items[24], 10000, 50000, 8);
    let bar = Bar::build(&b, &p, "demo");
    assert_eq!(bar.tiles.len(), 8);
    assert_eq!(bar.tiles[7].items, [1]);
    assert!(bar.tiles.iter().flat_map(|x| &x.items).all(|&i| i == 1));
    b.catalog.items[1].group = "Réservé aux adultes".into();
    assert!(Bar::build(&b, &p, "demo").tiles[0].items.is_empty());
    b.catalog.items[1].group = "Actualités".into();
    b.catalog.items[1].title = "##### Sport #####".into();
    assert!(Bar::build(&b, &p, "demo").tiles[0].items.is_empty());
}
#[test]
fn overflow_preserves_order_and_all_items_and_folders() {
    let b = Browser::new(showroom(), false);
    let mut p = Member::default();
    p.dock.pins = b.catalog.items.iter().map(|it| it.id.clone()).collect();
    p.folders.push(Folder {
        section: Section::Dock,
        name: "Vide".into(),
        parent: None,
        ids: vec![],
    });
    let bar = Bar::build(&b, &p, "demo");
    assert_eq!(bar.tiles.last().unwrap().key, Key::More);
    assert_eq!(bar.extra.last().unwrap().key, Key::Folder(0));
    assert_eq!(bar.index(Some(&Key::Folder(0))), bar.tiles.len() - 1);
    assert_eq!(bar.extra.len() + bar.tiles.len() - 1, 44);
    assert_eq!(bar.editable.len(), 43);
    assert!(bar
        .tiles
        .iter()
        .chain(&bar.extra)
        .filter_map(Tile::art)
        .eq(0..37));
    p.settings.dock_recent = 12;
    let large = Bar::build(&b, &p, "demo");
    assert!(large.tiles.len() > bar.tiles.len());
    assert!(size(&p, large.tiles.len()) >= 0.66);
}
#[test]
fn historical_loupe_fit_and_overflow_boundaries() {
    assert_eq!(slots(600., 60., 4., 20., 0.), 9);
    assert_eq!(slots(600., 60., 4., 20., 1.), 7);
    assert_eq!(slots(470., 60., 4., 20., 1.), 4);
    assert_eq!(slots(0., 60., 4., 20., 1.), 1);
    assert_eq!(slots(26., 60., 4., 20., 1.), 1);
    let room = |s| slots(1690., 142. * s, 16. * s, 74., 0.558);
    assert_eq!(fit(9, room), 1.);
    let s = fit(12, room);
    assert!(s < 1. && s > 0.66 && room(s) >= 12 && room(s + 0.04) < 12);
    assert_eq!(fit(40, room), 0.66);
}

#[test]
fn favorite_lists_reorder_by_kind_pin_and_keep_deck_and_child_permissions() {
    use crate::house::{Deck, Selection};
    let mut b = Browser::new(showroom(), false);
    let mut p = Member::new("Junior", true);
    p.allowed.insert(b.catalog.items[1].id.clone());
    for (name, section) in [
        ("A", Section::Favorites(Kind::Live)),
        ("Film", Section::Favorites(Kind::Movie)),
        ("C", Section::Favorites(Kind::Live)),
        ("Collection", Section::Collection),
        ("Dossier", Section::Dock),
    ] {
        p.folders.push(Folder {
            name: name.into(),
            section,
            parent: None,
            ids: b.catalog.items[..3]
                .iter()
                .map(|it| it.id.clone())
                .collect(),
        });
    }
    let deck = Selection {
        deck: Deck::Folder(2),
        ..Default::default()
    };
    deck.apply(&mut b, &p, "demo");
    assert_eq!(b.matches, [1]);
    assert!(!p.dock.has_folder(2, p.folders[2].section));
    assert!(p.dock.has_folder(3, p.folders[3].section));
    p.pin_list(2);
    p.pin_list(3);
    p.dock.focus = Some(Key::Folder(2));
    assert!(p.move_list(2, -1));
    assert!(!p.move_list(2, -1) && !p.move_list(0, 1) && !p.move_list(4, -1));
    let mut restored: Member = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
    assert_eq!(
        restored.lists().iter().map(|e| e.0).collect::<Vec<_>>(),
        [2, 0, 1, 3]
    );
    deck.apply(&mut b, &restored, "demo");
    assert_eq!(b.matches, [1]);
    assert_eq!(restored.folders[2].name, "C");
    let bar = Bar::build(&b, &restored, "demo");
    assert_eq!(
        bar.tiles[bar.index(restored.dock.focus.as_ref())].label,
        "C"
    );
    assert_eq!(bar.folders[2], [1]);
    assert!(bar.tiles.iter().all(|tile| tile.key != Key::Folder(3)));
    restored.folders.remove(1);
    restored.dock.forget_folder(1);
    assert_eq!(restored.dock.focus, Some(Key::Folder(1)));
    assert_eq!(restored.lists()[0].1.name, "C");
    assert_eq!(Bar::build(&b, &restored, "demo").folders[1], [1]);
    restored.pin_list(1);
    assert!(!restored.dock.has_folder(1, restored.folders[1].section));
    assert_eq!(restored.dock.focus, Some(Key::Room(4)));
}

#[test]
fn shelf_uses_provider_dates_then_daily_rotation_without_escaping_filter() {
    let mut items = crate::browse::showroom().items;
    let ids = (24..36).collect::<Vec<_>>();
    // The showroom has dated posters. Exercise the missing-date fallback explicitly.
    for &i in &ids {
        items[i].added_on = None;
    }
    assert_eq!(super::home_picks(&items, &[], 1), Vec::<usize>::new());
    assert_eq!(super::home_picks(&items, &ids, 0), ids);
    assert_eq!(super::home_picks(&items, &ids, 1)[0], 31);
    assert_eq!(super::home_picks(&items, &ids, 13)[0], 31);
    for &i in &ids[0..7] {
        items[i].added_on = Some(i as u16);
    }
    assert_eq!(
        super::home_picks(&items, &ids, 1),
        [30, 29, 28, 27, 26, 25, 24]
    );
    items[30].logo.clear();
    assert_eq!(super::home_picks(&items, &ids[1..], 1)[0], 32);
    assert_eq!(super::home_picks(&items, &ids, 1), [29, 28, 27, 26, 25, 24]);
}

#[test]
fn fan_arrows_follow_each_edge_and_clamp_across_pages() {
    use FanDirection::*;
    let mut m = Member::new("Maison", false);
    for (side, top, direction, next, prev) in [
        (1, false, Right, 22, 21),
        (2, true, Left, 21, 22),
        (0, false, Up, 19, 20),
        (0, true, Down, 20, 19),
    ] {
        m.settings.dock_side = side;
        m.settings.dock_top = top;
        assert_eq!(FanDirection::from_dock(&m.settings, true), direction);
        assert_eq!(FanDirection::from_dock(&m.settings, false), Up);
        for count in [0, 1, PAGE, PAGE + 1, 23] {
            let last = count.saturating_sub(1);
            for i in 0..=last {
                assert_eq!(direction.step(i, count, next), (i + 1).min(last));
                assert_eq!(direction.step(i, count, prev), i.saturating_sub(1));
                assert_eq!(direction.step(i, count, 93), (i + PAGE).min(last));
                assert_eq!(direction.step(i, count, 92), i.saturating_sub(PAGE));
                for key in [4, 23, 66] {
                    assert_eq!(direction.step(i, count, key), i);
                }
                if direction.horizontal() {
                    assert_eq!(direction.step(i, count, 19), i);
                    assert_eq!(direction.step(i, count, 20), i);
                }
            }
        }
    }
}
