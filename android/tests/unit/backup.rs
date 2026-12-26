use super::*;
use dock_core::Item;
fn fixture() -> (Source, Catalog, House) {
    let source = Source::Xtream {
        server: "https://example.invalid".into(),
        username: "fixture-user".into(),
        password: "non-account".into(),
    };
    let id = source.id();
    let mut h = House::default();
    let items = [
        ("movie", Kind::Movie),
        ("series", Kind::Series),
        ("live", Kind::Live),
    ]
    .iter()
    .map(|(k, kind)| Item {
        id: format!("{id}:{k}:9"),
        title: "Titre".into(),
        kind: *kind,
        ..Default::default()
    })
    .collect::<Vec<_>>();
    let m = &mut h.current;
    m.library.favorite(&items[0].id);
    m.record(&items[0], 64000, 250000, 1715840000);
    m.follows.insert(
        items[1].id.clone(),
        Follow {
            name: "Série".into(),
            initialized: true,
            episodes: [format!("{id}:series:9:episode:99")].into_iter().collect(),
            ..Default::default()
        },
    );
    m.folders.push(Folder {
        section: Section::Dock,
        name: "Films".into(),
        ids: vec![items[0].id.clone()],
        parent: None,
    });
    m.folders.push(Folder {
        section: Section::Dock,
        name: "Test".into(),
        ids: vec![],
        parent: Some(0),
    });
    m.titles.insert(items[0].id.clone(), "Mon titre".into());
    m.groups.insert((wire::alias(&source), "Sports".into()));
    m.smart.push(Rule {
        name: "Films en français".into(),
        kind: Kind::Movie,
        language: "fr".into(),
        ..Default::default()
    });
    m.settings.audio = "fr".into();
    m.settings.spoilers = true;
    (
        source,
        Catalog {
            items,
            guide_url: None,
        },
        h,
    )
}
#[test]
fn personal_library_v1_requires_named_binding_and_omits_access() {
    let (src, c, h) = fixture();
    let t = export(&h, &src, &c, 1715840000).unwrap();
    for s in [
        "example.invalid",
        "fixture-user",
        "non-account",
        "password",
        "pin",
        "https://",
    ] {
        assert!(!t.contains(s));
    }
    let v = wire::preview(t.as_bytes()).unwrap();
    let alias = wire::alias(&src);
    assert_eq!(aliases(&v), [alias.clone()].into_iter().collect());
    let mut target = House::default();
    assert!(append(&mut target, &src, &c, &v, "unrecognized").is_err());
    append(&mut target, &src, &c, &v, "").unwrap();
    assert!(target.others[0].library.favorites.is_empty());
    append(&mut target, &src, &c, &v, &alias).unwrap();
    let p = &target.others[1];
    assert_eq!(p.resume(&c.items[0].id), 64000);
    assert_eq!(p.folders[1].parent, Some(0));
    assert_eq!(p.library.favorites, h.current.library.favorites);
    assert_eq!(p.follows[&c.items[1].id].episodes.len(), 1);
    assert_eq!(p.titles, h.current.titles);
    assert_eq!(p.groups, h.current.groups);
    assert_eq!(p.settings.audio, "fr");
    assert!(p.settings.spoilers);
    assert_eq!(p.smart[0].language, "fr");
}
#[test]
fn legacy_m3u_uses_unambiguous_web_checksums() {
    let src = Source::Playlist("https://example.invalid/fixture".into());
    let item = Item {
        id: "01234567890123456789012345678901".into(),
        title: "test".into(),
        url: "https://example.invalid/media".into(),
        kind: Kind::Live,
        ..Default::default()
    };
    let mut c = Catalog {
        items: vec![item.clone()],
        guide_url: None,
    };
    let mut h = House::default();
    h.current.library.favorite(&item.id);
    let alias = wire::alias(&src);
    let t = export(&h, &src, &c, 1715840000).unwrap();
    assert!(t.contains(":m3u-"));
    assert!(!t.contains("example.invalid"));
    let v = wire::preview(t.as_bytes()).unwrap();
    let mut target = House::default();
    append(&mut target, &src, &c, &v, &alias).unwrap();
    assert!(target.others[0].library.favorites.contains(&item.id));
    c.items.push(Item {
        id: "opaque".into(),
        ..item
    });
    append(&mut target, &src, &c, &v, &alias).unwrap();
    assert!(target.others[1].library.favorites.is_empty());
}
#[test]
fn importing_a_child_requires_a_local_code_and_never_switches_profiles() {
    let (src, c, mut h) = fixture();
    h.set_pin("09389");
    h.add("Junior", true).unwrap();
    let t = export(&h, &src, &c, 1715840000).unwrap();
    assert!(!t.contains("09389"));
    let v = wire::preview(t.as_bytes()).unwrap();
    let mut target = House::default();
    assert!(append(&mut target, &src, &c, &v, "").is_err());
    assert!(target.others.is_empty());
    target.set_pin("4668");
    assert_eq!(append(&mut target, &src, &c, &v, "").unwrap(), 2);
    assert!(!target.current.child);
    assert!(target.others[1].child);
}
#[test]
fn web_shortcuts_preserve_order_and_folder_parents_after_explicit_pairing() {
    let (src, c, mut h) = fixture();
    for i in [2, 0, 1] {
        h.current.dock.toggle(&c.items[i].id);
    }
    let bytes = export(&h, &src, &c, 1715840000).unwrap();
    let v = wire::preview(bytes.as_bytes()).unwrap();
    let section = &v["profiles"][0]["portableState"]["dockSections"][0];
    assert_eq!(section["id"], "shortcuts");
    assert_eq!(section["symbol"], "star");
    let mut target = House::default();
    append(&mut target, &src, &c, &v, "").unwrap();
    assert!(target.others[0].dock.pins.is_empty());
    append(&mut target, &src, &c, &v, &wire::alias(&src)).unwrap();
    let p = &target.others[1];
    assert_eq!(p.dock.pins, h.current.dock.pins);
    assert_eq!(p.folders.len(), 2);
    assert_eq!(p.folders[1].parent, Some(0));
}
