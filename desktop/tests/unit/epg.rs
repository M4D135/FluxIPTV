use super::*;

fn programme(start: i64, end: i64) -> Programme {
    Programme {
        start,
        end,
        title: "Météo".into(),
        description: "Émission à Lyon".into(),
        category: "Société".into(),
    }
}

#[test]
fn guide_keeps_local_clock_across_year_and_half_hour_time_zone() {
    // System-independent calendar arithmetic.
    use chrono::TimeZone;
    let zone = chrono::FixedOffset::east_opt(19800).unwrap();
    let t = zone
        .with_ymd_and_hms(2026, 12, 31, 23, 30, 0)
        .unwrap()
        .timestamp();
    let tomorrow = grid::calendar_day(&zone, t, 1).unwrap();
    assert_eq!(
        zone.timestamp_opt(tomorrow, 0)
            .unwrap()
            .format("%F %R")
            .to_string(),
        "2027-01-01 23:30"
    );
    assert_eq!(grid::calendar_day(&zone, tomorrow, -1), Some(t));
}
#[test]
fn guide_visible_window_clips_and_searches_text_without_accents() {
    let p = programme(900, 2800);
    assert_eq!(grid::segment(&p, 1000), Some((0., 0.25)));
    assert_eq!(grid::segment(&p, 2800), None);
    assert_eq!(grid::segment(&programme(8200, 9000), 1000), None);
    for term in ["meteo", "emission", "societe"] {
        assert!(grid::matches(&p, term));
    }
    assert!(!grid::matches(&p, "cinema"));
}
#[test]
fn responses_during_playback_survive_a_transient_failure_and_cannot_cross_sources() {
    let mut epg = Schedules::default();
    let ctx = Context::default();
    let channel = Item {
        id: "source:live:1".into(),
        guide_id: "tv".into(),
        ..Default::default()
    };
    let publish = |epg: &mut Schedules, result| {
        let (send, recv) = channel_for_test();
        epg.active.insert(channel.id.clone(), recv);
        send.send(result).unwrap();
        epg.poll(&ctx, 1000);
    };
    publish(
        &mut epg,
        Ok(vec![programme(900, 1200), programme(1200, 2400)]),
    );
    assert_eq!(epg.current(None, &channel, 1200).unwrap().start, 1200);
    assert_eq!(epg.cache[&channel.id].retry, 1300);
    publish(&mut epg, Err("panne".into()));
    assert_eq!(epg.cache[&channel.id].retry, 1120);
    assert_eq!(epg.rows(None, &channel).len(), 2);
    publish(&mut epg, Ok(vec![]));
    assert_eq!(epg.rows(None, &channel).len(), 2);
    assert_eq!(epg.cache[&channel.id].retry, 2800);
    let mut full = Guide::default();
    full.schedules
        .insert("tv".into(), vec![programme(100, 3000)]);
    assert_eq!(epg.current(Some(&full), &channel, 1200).unwrap().start, 100);
    let (send, recv) = channel_for_test();
    epg.active.insert(channel.id.clone(), recv);
    drop(epg);
    assert!(send.send(Ok(vec![])).is_err());
    fn channel_for_test() -> (
        std::sync::mpsc::Sender<Result<Vec<Programme>, String>>,
        Request,
    ) {
        std::sync::mpsc::channel()
    }
}
#[test]
fn local_xml_requires_manual_choice_and_rejects_an_empty_document() {
    let file = std::env::temp_dir().join(format!("dock-epg-test-{}.xml", std::process::id()));
    std::fs::File::create_new(&file).unwrap();
    let name = file.to_str().unwrap();
    std::fs::write(&file, b"<tv/>").unwrap();
    assert!(read_xml(name, true, false).is_err());
    std::fs::write(&file,br#"<tv><programme channel="fr" start="202612311200 +0100" stop="202612311300 +0100"><title>Info</title></programme></tv>"#).unwrap();
    assert!(read_xml(name, false, false).is_err());
    assert_eq!(
        read_xml(name, true, false).unwrap().schedules["fr"][0].title,
        "Info"
    );
    std::fs::remove_file(file).unwrap();
}

#[test]
fn the_whole_guide_waits_once_per_burst_of_refusals() {
    let mut s = Schedules::default();
    let c = Context::default();
    let mut now = 1000;
    for delay in [20, 40, 80, 160, 120] {
        for id in ["a", "b", "c"] {
            let (tx, rx) = std::sync::mpsc::channel();
            tx.send(Err("HTTP 429".into())).unwrap();
            s.active.insert(id.into(), rx);
        }
        s.poll(&c, now);
        assert_eq!(s.rest_until, now + delay);
        now += delay;
    }
    assert!(s.cache["a"].failed);
    let (tx, rx) = std::sync::mpsc::channel();
    tx.send(Ok(vec![programme(now, now + 1800)])).unwrap();
    s.active.insert("a".into(), rx);
    s.poll(&c, now);
    assert_eq!(s.refusals, 0);
    assert!(!s.cache["a"].failed);
}

#[test]
fn guide_switch_shares_live_group_without_filling_the_back_stack() {
    let mut dock = Dock {
        source: Some(Source::Playlist("demo".into())),
        ..Default::default()
    };
    dock.go(1);
    dock.group = "France".into();
    for _ in 0..3 {
        dock.go(7);
        assert_eq!(dock.desk.space, 7);
        assert_eq!(dock.group, "France");
        assert_eq!(dock.tab, 1);
        dock.go(1);
        assert_eq!(dock.group, "France");
    }
    dock.desk.home.hide_bar = true;
    dock.back();
    assert_eq!(dock.desk.space, 0);
}

#[test]
fn permission_change_rejects_pending_and_cached_variant_data_only() {
    let catalog = Catalog {
        items: ["TF1", "France 4", "Autre"]
            .iter()
            .enumerate()
            .map(|(i, name)| Item {
                title: name.to_string(),
                group: "FR | France".into(),
                id: format!("source:live:{i}"),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    let mut s = Schedules::default();
    let (tx, rx) = std::sync::mpsc::channel();
    s.active.insert(catalog.items[0].id.clone(), rx);
    for it in &catalog.items[1..] {
        s.cache.insert(
            it.id.clone(),
            Schedule {
                used: 1,
                retry: 900,
                rows: vec![programme(100, 300)],
                failed: false,
            },
        );
    }
    s.permissions_changed(&catalog);
    assert!(tx.send(Ok(vec![])).is_err());
    assert!(s.rows(None, &catalog.items[1]).is_empty());
    assert_eq!(s.rows(None, &catalog.items[2]).len(), 1);
}
