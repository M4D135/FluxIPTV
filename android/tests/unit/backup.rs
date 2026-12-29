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
#[test]
fn old_shelves_keep_multi_language_bounds_credit_and_binding_across_export() {
    let (src, c, h) = fixture();
    let alias = wire::alias(&src);
    let mut portable = wire::preview(export(&h, &src, &c, 1715840000).unwrap().as_bytes()).unwrap();
    let query = json!({"text":" ","watched":"any","person":"Élodie","genre":"Drame","minYear":1990,"maxYear":2020,"minMinutes":3,"maxMinutes":5});
    portable["profiles"][0]["smartShelves"] = json!([{"id":"r","name":"Ma soirée","sourceID":alias,"kind":"movie","query":query,"order":"recent","languageCodes":["fr","unclassified"]},{"id":"off","name":"Ancien","kind":"live","query":{},"order":"provider","enabled":false}]);
    let v = wire::preview(portable.to_string().as_bytes()).unwrap();
    let mut local = House::default();
    append(&mut local, &src, &c, &v, &alias).unwrap();
    let p = &local.others[0];
    assert_eq!(p.smart[0].bound, alias);
    assert!(p.smart[1].disabled);
    let s = Selection {
        criteria: p.smart[0].criteria.clone(),
        languages: p.smart[0].languages.clone(),
        ..Default::default()
    };
    let mut b = crate::browse::Browser::new(c.clone(), false);
    b.filter = 2;
    s.apply(&mut b, p, &alias);
    assert!(b.matches.is_empty());
    let mut info = dock_core::MovieInfo {
        director: "Élodie Louis".into(),
        genre: "Drame et aventure".into(),
        release_date: "1999-08-03".into(),
        ..Default::default()
    };
    b.details.remember(&c.items[0].id, &info);
    s.apply(&mut b, p, &alias);
    assert_eq!(b.matches, vec![0]);
    info.release_date = "2022".into();
    b.details.remember(&c.items[0].id, &info);
    s.apply(&mut b, p, &alias);
    assert!(b.matches.is_empty());
    let again = wire::preview(export(&local, &src, &c, 1715840001).unwrap().as_bytes()).unwrap();
    let shelves = &again["profiles"][1]["smartShelves"];
    assert_eq!(shelves[0]["languageCodes"], json!(["fr", "unclassified"]));
    assert_eq!(shelves[0]["sourceID"], alias);
    assert_eq!(shelves[0]["order"], "recent");
    assert_eq!(p.smart[0].sort, 4);
    assert_eq!(shelves[1]["enabled"], false);
    for k in [
        "person",
        "genre",
        "minYear",
        "maxYear",
        "minMinutes",
        "maxMinutes",
    ] {
        assert_eq!(shelves[0]["query"][k], query[k]);
    }
    let mut unbound = House::default();
    append(&mut unbound, &src, &c, &v, "").unwrap();
    assert_eq!(unbound.others[0].smart.len(), 1);
    assert!(unbound.others[0].smart[0].disabled);
}

#[test]
fn shared_searches_keep_live_countries_and_movie_languages_distinct() {
    let (source, catalog, mut house) = fixture();
    for kind in [Kind::Live, Kind::Movie] {
        let mut rule = Rule {
            name: "Sélection".into(),
            kind,
            ..Default::default()
        };
        if kind == Kind::Live {
            rule.countries = vec!["FR".into(), "CA".into()];
        } else {
            rule.languages = vec!["fr".into(), "es".into()];
        }
        house.current.smart.push(rule);
    }
    let raw = export(&house, &source, &catalog, 1000).unwrap();
    let data = wire::preview(raw.as_bytes()).unwrap();
    let mut target = House::default();
    append(&mut target, &source, &catalog, &data, &wire::alias(&source)).unwrap();
    let saved = &target.others[0].smart;
    assert_eq!(saved[1].countries, ["FR", "CA"]);
    assert!(saved[1].language.is_empty() && saved[1].languages.is_empty());
    assert_eq!(saved[2].languages, ["fr", "es"]);
    assert!(saved[2].countries.is_empty());
}

#[test]
fn document_has_a_strict_envelope_and_keeps_local_grants_private() {
    let (src, c, mut h) = fixture();
    h.current.settings.theme = 7;
    h.current.settings.dock_side = 2;
    h.current.dock.order = vec![3, 4, 0];
    h.current.locations.push(crate::storage::Location {
        tree: "content://discard/private".into(),
        title: "Local only".into(),
        origin: crate::storage::Origin::Network,
        class: crate::storage::Class::Movies,
        recursive: true,
    });
    let data = drive_file(&h, &src, &c, 1715840000).unwrap();
    for word in [
        "content://",
        "Local only",
        "fixture-user",
        "non-account",
        "example.invalid",
        "password",
        "pin",
    ] {
        assert!(!data.contains(word));
    }
    let preview = Preview::parse(data.as_bytes()).unwrap();
    assert_eq!(preview.summaries()[0].1, 1);
    let mut local = House::default();
    let alias = wire::alias(&src);
    assert_eq!(preview.add(&mut local, &src, &c, &alias).unwrap(), 1);
    assert_ne!(local.others[0].name, local.current.name);
    assert_ne!(local.current.settings.theme, 7);
    assert_eq!(local.others[0].settings.theme, 7);
    assert_eq!(local.others[0].dock.rooms(), h.current.dock.rooms());
    assert!(local.others[0].locations.is_empty());
    assert_eq!(local.others[0].library.favorites.len(), 1);
    let v: Value = serde_json::from_str(&data).unwrap();
    for (field, val) in [
        ("theme", json!(200)),
        ("rooms", json!([0, 1, 1, 2, 3, 4])),
        ("id", json!("mismatch")),
        ("secret", json!("unexpected")),
    ] {
        let mut bad = v.clone();
        bad["appearance"][0][field] = val;
        assert!(Preview::parse(bad.to_string().as_bytes()).is_err());
    }
    let mut bad = v.clone();
    bad["appearance"][0]["looks"][0]["url"] = json!("bad");
    assert!(Preview::parse(bad.to_string().as_bytes()).is_err());
    let mut bad = v;
    bad["library"]["profiles"][0]["password"] = json!("bad");
    assert!(Preview::parse(bad.to_string().as_bytes()).is_err());
    assert!(Preview::parse(&vec![0; wire::LIMIT + 1]).is_err());
    let raw = export(&h, &src, &c, 1715840000).unwrap();
    assert!(Preview::parse(raw.as_bytes()).is_ok());
    local.current.child = true;
    assert!(drive_file(&local, &src, &c, 1715840000).is_err());
    assert!(preview.add(&mut local, &src, &c, &alias).is_err());
    assert_eq!(local.others.len(), 1);
}
