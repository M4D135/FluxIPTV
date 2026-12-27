use super::*;
fn movies(n: usize) -> Catalog {
    Catalog {
        items: (0..n)
            .map(|i| Item {
                id: i.to_string(),
                title: format!("Film {i}"),
                kind: Kind::Movie,
                logo: "poster".into(),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    }
}
#[test]
fn discovery_reaches_the_end_and_rotates_as_in_home_picks() {
    let c = movies(12);
    let reference_day = chrono::NaiveDate::from_ymd_opt(2026, 12, 26)
        .unwrap()
        .and_hms_opt(0, 0, 0)
        .unwrap()
        .and_utc()
        .timestamp() as u64
        / 86400;
    let ids = (0..12).collect::<Vec<_>>();
    assert_eq!(
        daily(&c, &ids, reference_day),
        [11, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]
    );
    assert_eq!(daily(&c, &ids, reference_day + 1)[0], 6);
    let full = movies(9600);
    assert_eq!(daily(&full, &(0..9600).collect::<Vec<_>>(), 0)[15], 1500);
}
#[test]
fn no_adult_separator_or_duplicate_in_daily_picks() {
    let mut c = movies(10);
    c.items[1].group = "Érotique".into();
    c.items[2].group = "TV +18".into();
    c.items[3].title = c.items[0].title.clone();
    c.items[4].logo.clear();
    assert_eq!(
        daily(&c, &(0..10).collect::<Vec<_>>(), 0),
        [0, 5, 6, 7, 8, 9]
    );
    assert!(separator(" ## PROGRAMME"));
    assert!(!separator("A1"));
    assert!(!adult("18 heures"));
}
#[test]
fn home_respects_budget_order_and_independent_child_grants() {
    let mut d = Dock {
        catalog: movies(5),
        ..Default::default()
    };
    d.desk.person.home_sections = Some(vec!["favorites".into(), "continue".into()]);
    d.lib.favorite("3");
    d.lib.record("1", 65 * 60000, 90 * 60000, 3);
    d.lib.record("3", 60 * 60000, 60 * 60000, 1);
    d.desk.index(&d.catalog);
    d.desk.library(&d.lib);
    d.home_selections();
    assert_eq!(d.desk.featured[2], [3, 1]);
    assert_eq!(
        d.desk.featured_groups[2],
        [(0, "Favoris".into()), (1, "À reprendre".into())]
    );
    d.desk.person.available_minutes = 25;
    d.home_selections();
    assert_eq!(d.desk.featured[2], [1]);
    d.desk.person.child = true;
    d.desk.person.allowed.insert("3".into());
    d.desk.index(&d.catalog);
    d.home_selections();
    assert!(d.desk.featured[2].is_empty());
}

#[test]
fn shelf_wrap_requires_fresh_key_and_down_returns_to_dock() {
    assert_eq!(step(7, 8, 2, 1, 0, false), Some(7));
    assert_eq!(step(7, 8, 2, 1, 0, true), Some(4));
    assert_eq!(step(0, 8, 2, -1, 0, true), Some(3));
    assert_eq!(step(3, 8, 2, 0, 1, true), Some(7));
    assert_eq!(step(7, 8, 2, 0, -1, true), Some(3));
    assert_eq!(step(7, 8, 2, 0, 1, true), None);
    assert_eq!(step(12, 16, 1, 1, 0, true), Some(13));
    assert_eq!(step(5, 16, 1, 0, 1, true), None);
}
