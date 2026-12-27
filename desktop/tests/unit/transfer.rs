use super::*;
use personal::{Home, ParentLock, Person, Shelf};
fn library(name: &str) -> (Source, Catalog) {
    let source = Source::Xtream {
        server: "https://movie.invalid".into(),
        username: name.into(),
        password: String::new(),
    };
    let c = Catalog {
        items: vec![
            Item {
                id: format!("{}:movie:12", source.id()),
                kind: Kind::Movie,
                group: "Cinéma".into(),
                title: "Film (2005)".into(),
                description: "Comédie avec Louise".into(),
                ..Default::default()
            },
            Item {
                id: format!("{}:series:2", source.id()),
                kind: Kind::Series,
                title: "Étoiles".into(),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    (source, c)
}
#[test]
fn separate_sources_remap_favorites_episodes_children_and_rules() {
    let (a, ca) = library("source-a");
    let (b, cb) = library("source-b");
    let mut profiles = Profiles::default();
    let mut lib = profiles.library().clone();
    let left = &ca.items[0].id;
    let right = &cb.items[0].id;
    lib.favorite(left);
    lib.favorite(right);
    lib.record(right, 120000, 5_400_000, 1750000200);
    profiles.update(&lib);
    let mut p = Person {
        available_minutes: 45,
        home_sections: Some(vec!["smart".into(), "live".into()]),
        ..Default::default()
    };
    p.groups_by_source
        .insert(a.id(), BTreeSet::from(["Cinéma".into()]));
    p.shelves.push(Shelf {
        title: "Le soir".into(),
        kind: "movie".into(),
        scope: b.id(),
        languages: vec!["fr".into()],
        min_minutes: 60,
        max_minutes: 110,
        person: "Louise".into(),
        genre: "comédie".into(),
        order: "recent".into(),
        watched: "progress".into(),
        ..Default::default()
    });
    let series = &cb.items[1].id;
    let ep = format!("{series}:episode:7");
    p.followed.insert(series.clone(), vec![ep.clone()]);
    p.new_episodes.insert(ep);
    let mut h = Home::default();
    h.people.insert(profiles.current().into(), p);
    profiles.select("Junior").unwrap();
    h.people.insert(
        "Junior".into(),
        Person {
            child: true,
            allowed: BTreeSet::from([right.clone()]),
            ..Default::default()
        },
    );
    let mut d = Directory::for_export(&profiles, &h);
    d.add(&wire::alias(&a), &a, &ca).unwrap();
    d.add(&wire::alias(&b), &b, &cb).unwrap();
    let bytes = personal::encode(&profiles, &h, &d).unwrap();
    let dump = std::str::from_utf8(&bytes).unwrap();
    for x in ["movie.invalid", "source-a", "source-b", "password"] {
        assert!(!dump.contains(x))
    }
    if let Some(path) = std::env::var_os("DOCK_MULTI_EXPORT") {
        std::fs::write(path, &bytes).unwrap();
    }
    let data = wire::preview(&bytes).unwrap();
    let mut aliases = BTreeSet::new();
    personal::aliases(&data, &mut aliases);
    assert_eq!(aliases.len(), 2);
    let (b2, c2) = library("remapped");
    let mut index = Directory::for_import(&data);
    index.add(&wire::alias(&b), &b2, &c2).unwrap();
    assert!(index.add(&wire::alias(&a), &b2, &c2).is_err());
    index.add(&wire::alias(&a), &a, &ca).unwrap();
    let mut home = Home::default();
    let mut users = Profiles::default();
    assert!(personal::restore_selected(&data, &index, &mut home, &mut users).is_err());
    assert!(home.people.is_empty() && users.names().count() == 1);
    home.lock = Some(ParentLock::new("9012").unwrap());
    personal::restore_selected(&data, &index, &mut home, &mut users).unwrap();
    let child = &home.people["Junior"];
    assert!(child.permits(&c2.items[0]) && !child.permits(&ca.items[0]));
    let parent = home.people.get_mut("Principal (2)").unwrap();
    assert_eq!(parent.available_minutes, 45);
    assert_eq!(parent.sections(), ["smart", "live"]);
    parent.active_source = a.id();
    assert!(!parent.permits(&ca.items[0]));
    parent.active_source = b2.id();
    assert!(parent.permits(&c2.items[0]));
    let restored = users.get("Principal (2)").unwrap();
    assert_eq!(restored.favorites.len(), 2);
    assert_eq!(restored.resume(&c2.items[0].id), 120000);
    assert!(!restored.favorites.contains(right));
    let s = &parent.shelves[0];
    assert!(s.available(&b2.id()) && !s.available(&a.id()));
    assert_eq!(s.languages, ["fr"]);
    assert_eq!(s.order, "recent");
    assert!(s.accepts(&c2.items[0], restored));
    assert!(!s.accepts(&ca.items[0], restored));
    let mapped = &c2.items[1].id;
    assert!(parent.fresh.contains(mapped));
    assert!(parent.new_episodes.contains(&format!("{mapped}:episode:7")));
    parent.acknowledge(mapped);
    assert!(parent.fresh.is_empty() && parent.new_episodes.is_empty());
}
#[test]
fn skips_unmapped_sources_and_ambiguous_titles() {
    let (source, mut c) = library("test");
    let data = serde_json::json!([wire::item_reference("remote", &c.items[0]).unwrap()]);
    c.items.push(c.items[0].clone());
    let mut d = Directory::for_import(&data);
    d.add("remote", &source, &c).unwrap();
    let mut p = Profiles::default();
    let mut l = p.library().clone();
    l.favorite(&c.items[0].id);
    p.update(&l);
    let h = Home::default();
    let mut out = Directory::for_export(&p, &h);
    out.add("remote", &source, &c).unwrap();
    let b = personal::encode(&p, &h, &out).unwrap();
    assert!(!String::from_utf8(b).unwrap().contains("remote:movie-12"));
    let (other, unique) = library("unique");
    assert!(d.add("REMOTE", &other, &unique).is_err());
}
#[test]
fn export_never_replaces_an_existing_backup() {
    let path = std::env::temp_dir().join(format!("dock-{}-{}.json", std::process::id(), now()));
    write_new(path.clone(), b"first").unwrap();
    assert!(write_new(path.clone(), b"second").is_err());
    assert_eq!(std::fs::read(&path).unwrap(), b"first");
    std::fs::remove_file(path).unwrap();
}
