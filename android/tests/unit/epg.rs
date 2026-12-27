use super::*;
use crate::{
    browse::{programmes, Browser},
    dock::Bar,
    house::Member,
    scene::{Screen, UI},
};
use std::collections::BTreeMap;
fn ts(s: &str) -> i64 {
    chrono::DateTime::parse_from_rfc3339(s).unwrap().timestamp()
}
fn paris(t: i64) -> (String, String) {
    let v = chrono::DateTime::from_timestamp(t + 3600, 0).unwrap();
    (
        v.format("%d/%m/%Y").to_string(),
        v.format("%H:%M").to_string(),
    )
}
fn render(b: &Browser, g: &Cache, now: i64, screen: Screen, name: &str) -> String {
    let mut profile = Member::new("Maison", false);
    profile.settings.language = if name.ends_with("-EN") { 1 } else { 2 };
    let ui = UI {
        member: &profile,
        bar: &Bar::default(),
        browser: b,
        scope: "fixture",
        note: "",
        art: &BTreeMap::new(),
        group: "",
        folder: None,
        guide: Some((g, now)),
    };
    let html = ui.render(screen);
    if let Some(dir) = std::env::var_os("DOCK_ANDROID_SCREENS") {
        let path = std::path::Path::new(&dir).join(format!("{name}.html"));
        let root = std::path::Path::new("../web").canonicalize().unwrap();
        std::fs::write(
            path,
            html.replacen(
                "<head>",
                &format!("<head><base href='file://{}/'>", root.display()),
                1,
            ),
        )
        .unwrap();
    }
    assert!(!html.contains("media.invalid"));
    assert!(!html.contains("/timeshift/"));
    html
}

#[test]
fn xmltv_gzip_declared_guide_midnight_replay_expiration_and_live_grid() {
    use std::io::Write;
    let list = r#"#EXTM3U url-tvg="https://media.invalid/tv.xml.gz"
#EXTINF:-1 tvg-chno="107" tvg-id="FR1" catchup="append" catchup-days="1" catchup-source="?from={utc}&to={utcend}&request={now}",Horizon
https://media.invalid/live.ts"#;
    let catalog = dock_core::parse_m3u(list, "").unwrap();
    let source = Source::Playlist(list.into());
    let channel = &catalog.items[0];
    assert_eq!(channel.channel_number, Some(107));
    let now = ts("2026-12-27T00:15:00+01:00");
    let xml = r#"<tv>
        <channel id="FR1"><display-name>Horizon</display-name></channel>
        <programme channel="FR1" start="20261226230000 +0100" stop="20261227000000 +0100"><title>Les marchés du monde</title></programme>
        <programme channel="FR1" start="20261226230000 +0000" stop="20261227010000 +0100"><title lang="en">A journey</title><title lang="fr">Le goût du voyage</title><desc>De port en port, itinéraire sur le littoral.</desc></programme>
        <programme channel="FR1" start="20261227010000 +0100" stop="20261227020000 +0100"><title>Le temps des jardins</title></programme>
        <programme channel="FR1" start="20261229090000 +0100" stop="20261229100000 +0100"><title>Histoire du mardi</title></programme>
        </tv>"#;
    let mut gzip = flate2::write::GzEncoder::new(vec![], flate2::Compression::fast());
    gzip.write_all(xml.as_bytes()).unwrap();
    let bytes = gzip.finish().unwrap();
    let data = read(
        &source,
        channel,
        &[],
        Xml {
            manual: false,
            url: catalog.guide_url.as_deref(),
            english: false,
        },
        now,
        |_| panic!(),
        |url| {
            assert_eq!(url, "https://media.invalid/tv.xml.gz");
            Ok(bytes.clone())
        },
    )
    .unwrap();
    let mut g = Cache::default();
    g.remember(data, now);
    assert!(g.rows(channel, now + 3600, true).is_none());
    let (a, b) = g.next_pair(channel, now);
    assert_eq!(a.unwrap().title, "Le goût du voyage");
    assert_eq!(b.unwrap().title, "Le temps des jardins");
    let mut browser = programmes(g.rows(channel, now, true).unwrap(), &source, channel, now);
    assert_eq!(browser.selected, 1);
    let doc = render(
        &browser,
        &g,
        now,
        Screen::Guide(channel, now, paris),
        "EPG-XMLTV",
    );
    assert!(
        doc.contains("Regarder le direct")
            && doc.contains("Le goût du voyage")
            && doc.contains("00:00 – 01:00")
    );
    browser.jump_day(true, |s| (s + 3600) / 86400);
    assert_eq!(browser.selected, 3);
    assert!(browser.current().unwrap().url.is_empty());
    browser.on_air(now);
    browser.step(-1);
    let end = ts("2026-12-27T00:00:00+01:00");
    assert!(browser
        .current()
        .unwrap()
        .url
        .ends_with(&format!("?from={}&to={end}&request={now}", end - 3600)));
    browser.update_guide(&source, channel, now + 20);
    assert!(browser
        .current()
        .unwrap()
        .url
        .ends_with(&format!("request={}", now + 20)));
    let changed = now + 2700;
    assert!(browser.update_guide(&source, channel, changed));
    browser.on_air(changed);
    assert_eq!(browser.selected, 2);
    assert_eq!(browser.current().unwrap().url, channel.url);
    browser.step(-2);
    assert!(browser.update_guide(&source, channel, now + 86400));
    assert!(browser.current().unwrap().url.is_empty());
    let mut grid = Browser::new(catalog, false);
    grid.filter = 1;
    let doc = render(&grid, &g, now, Screen::Catalog, "EPG-Grille");
    assert!(doc.contains("Le goût du voyage") && doc.contains("channel-no'>107"));
}

#[test]
fn xtream_full_to_short_guide_and_timezone_correct_replay() {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let src = Source::parse("https://media.invalid/get.php?username=test&password=test").unwrap();
    let c = dock_core::load_with(&src, |url| {
        let body = if !url.contains("&action=") {
            r#"{"user_info":{"auth":1},"server_info":{"timezone":"Europe/Paris"}}"#
        } else if url.ends_with("action=get_live_streams") {
            r#"[{"stream_id":42,"name":"Horizon","tv_archive":1,"tv_archive_duration":2}]"#
        } else {
            "[]"
        };
        Ok((url.into(), body.as_bytes().into()))
    })
    .unwrap();
    let tv = &c.items[0];
    let begin = ts("2026-12-27T19:00:00+01:00");
    let now = begin + 2 * 3600 + 600;
    let titles = [
        "Les carnets du large",
        "Le journal",
        "Les marchés du monde",
        "Éclats de nature",
        "Le goût du voyage",
        "Le temps des jardins",
        "Le tour des îles",
        "Lumières d’hiver",
        "Le grand écran",
    ];
    let rows=titles.iter().enumerate().map(|(i,title)|{
        let at=begin+i as i64*3600;
        serde_json::json!({"title":STANDARD.encode(title),"description": STANDARD.encode("Le tour des régions et de leurs habitants."),"start_timestamp":at,"stop_timestamp":at+3600})
    }).collect::<Vec<_>>();
    let mut calls = 0;
    let data = read(
        &src,
        tv,
        &[],
        Xml {
            manual: false,
            url: None,
            english: false,
        },
        now,
        |url| {
            calls += 1;
            assert!(url.contains("&stream_id=42"));
            if calls == 1 {
                assert!(url.contains("action=get_simple_data_table"));
                return Ok((url.into(), br#"{"epg_listings":[]}"#.to_vec()));
            }
            assert!(url.contains("action=get_short_epg"));
            assert!(url.contains("&limit=24"));
            Ok((
                url.into(),
                serde_json::to_vec(&serde_json::json!({"epg_listings":rows})).unwrap(),
            ))
        },
        |_| panic!(),
    )
    .unwrap();
    assert_eq!(calls, 2);
    let mut requests = 0;
    let limited = read(
        &src,
        tv,
        &[],
        Xml {
            manual: false,
            url: Some("https://media.invalid/tv.xml"),
            english: false,
        },
        now,
        |_| {
            requests += 1;
            Err("Le serveur a répondu HTTP 429.".into())
        },
        |_| panic!("Do not retry the same server via XMLTV"),
    );
    assert!(limited.is_err_and(|e| throttled(&e)));
    assert_eq!(requests, 1);
    let mut g = Cache::default();
    g.remember(data, now);
    assert_eq!(g.current(tv, now).unwrap().title, titles[2]);
    assert!(g
        .current(
            &Item {
                id: "Other".into(),
                ..tv.clone()
            },
            now
        )
        .is_none());
    let mut b = programmes(g.rows(tv, now, true).unwrap(), &src, tv, now);
    assert_eq!(b.selected, 2);
    let live = render(&b, &g, now, Screen::Guide(tv, now, paris), "EPG-Xtream");
    assert!(live.contains(titles[2]) && live.contains("Regarder le direct"));
    b.step(-1);
    assert!(b
        .current()
        .unwrap()
        .url
        .ends_with("/60/2026-12-27:20-00/42.ts"));
    let replay = render(&b, &g, now, Screen::Guide(tv, now, paris), "EPG-Replay");
    assert!(replay.contains("Voir le replay") && replay.contains("Le journal"));
    assert!(g.rows(tv, now + 3600, true).is_none());
    assert_eq!(g.current(tv, now + 3600).unwrap().title, titles[3]);
    let english = render(&b, &g, now, Screen::Guide(tv, now, paris), "EPG-EN");
    assert!(
        english.contains("Watch replay")
            && english.contains("Le journal")
            && !english.contains("Voir le replay")
    );
    let later = now + 3600;
    let fallback=br#"<tv><channel id="station"><display-name>Horizon</display-name></channel><programme channel="station" start="20261227220000 +0100" stop="20261227230000 +0100"><title>Correction</title></programme></tv>"#;
    let mut count = 0;
    let data = read(
        &src,
        tv,
        &[],
        Xml {
            manual: false,
            url: Some("https://media.invalid/tv.xml"),
            english: false,
        },
        later,
        |_| {
            count += 1;
            Err("Pas de guide Xtream".into())
        },
        |_| Ok(fallback.to_vec()),
    )
    .unwrap();
    assert_eq!(count, 2);
    g.remember(data, later);
    assert_eq!(g.current(tv, later).unwrap().title, "Correction");
    assert_eq!(g.rows(tv, later, true).unwrap()[0].title, "Correction");
}

#[test]
fn explicit_xmltv_precedes_xtream_and_overlaps_do_not_label_the_past_as_next() {
    let source =
        Source::parse("https://media.invalid/get.php?username=test&password=test").unwrap();
    let tv = Item {
        id: "example".into(),
        guide_id: "FR".into(),
        ..Item::default()
    };
    let raw=br#"<tv><programme channel="FR" start="20260101090000 +0000" stop="20260101100000 +0000"><title>News</title></programme></tv>"#;
    let now = ts("2026-01-01T09:30:00Z");
    let data = read(
        &source,
        &tv,
        &[],
        Xml {
            manual: true,
            url: Some("https://media.invalid/override.xml"),
            english: false,
        },
        now,
        |_| panic!("manual guide must win"),
        |_| Ok(raw.into()),
    )
    .unwrap();
    let mut g = Cache::default();
    g.remember(data, now);
    assert_eq!(g.current(&tv, now).unwrap().title, "News");
    let rows = [(10, 30), (25, 32), (30, 45)].map(|(start, end)| Programme {
        start,
        end,
        ..Default::default()
    });
    assert_eq!(now_next(&rows, 20).1.unwrap().start, 30);
    assert_eq!(now_next(&rows, 30).0.unwrap().start, 30);
    assert!(now_next(&rows, 45).0.is_none());
}

#[test]
fn historical_multi_channel_guide_navigation_clips_rows_and_selects_replay() {
    use super::grid::{cells, Action, Focus, Grid};
    let now = ts("2026-12-27T21:15:00+01:00");
    let today = ts("2026-12-27T00:00:00+01:00");
    let days = std::array::from_fn(|i| today + i as i64 * 86400);
    let mut g = Cache::default();
    let mut items = vec![Item {
        kind: Kind::Movie,
        title: "hors grille".into(),
        ..Default::default()
    }];
    let channels = [
        ("Horizon", "Le grand voyage", "Les îles du vent"),
        (
            "Grand Angle",
            "Au cœur de la montagne",
            "Le monde en images",
        ),
        ("Cinéma", "Dernière séance", "Côté court"),
        ("Le Stade", "Le match du soir", "Après-match"),
        ("Sciences", "Entre les étoiles", "Les idées claires"),
        ("La Scène", "Lever de rideau", "En coulisses"),
        ("Planète", "Terres sauvages", "Carnet de voyage"),
        ("Le Journal", "Le point de la soirée", "Édition spéciale"),
        ("L’Atelier", "Dans les ateliers", "Couleurs de saison"),
        ("Océan", "La grande marée", "Les îles"),
    ];
    for (i, (name, title, after)) in channels.iter().enumerate() {
        let id = format!("channel-{i}");
        items.push(Item {
            id: id.clone(),
            title: name.to_string(),
            kind: Kind::Live,
            url: "https://media.invalid/example".into(),
            ..Default::default()
        });
        let start = now - 900;
        let boundary = start + 1800 + (i % 5) as i64 * 900;
        g.remember(
            Download {
                id,
                data: Data::Channel(vec![
                    Programme {
                        start: start - 3600,
                        end: start,
                        title: "Édition de 20 h".into(),
                        ..Default::default()
                    },
                    Programme {
                        start: start - 60,
                        end: boundary,
                        title: title.to_string(),
                        ..Default::default()
                    },
                    Programme {
                        start: boundary - 300,
                        end: start + 8000,
                        title: after.to_string(),
                        ..Default::default()
                    },
                ]),
            },
            now,
        );
    }
    let mut b = Browser::new(
        dock_core::Catalog {
            items,
            guide_url: None,
        },
        false,
    );
    b.selected = 1;
    let mut grid = Grid::new(&b, now, days).unwrap();
    assert_eq!(grid.pending(&b, &g, now), None);
    let cells =
        cells(g.rows(&b.catalog.items[1], now, true).unwrap(), grid.start).collect::<Vec<_>>();
    assert_eq!(cells.len(), 2);
    assert_eq!(
        (cells[0].left, cells[0].width, cells[1].left, cells[1].width),
        (0., 25., 25., 75.)
    );
    assert_eq!(grid.key(&b, &g, now, 22), Action::Draw);
    assert_eq!(grid.focus, Focus::Row(1));
    let html = render(
        &b,
        &g,
        now,
        Screen::Timeline(&grid, |stamp| {
            let date = chrono::DateTime::from_timestamp(stamp + 3600, 0).unwrap();
            let day = [
                "Dimanche", "Lundi", "Mardi", "Mercredi", "Jeudi", "Vendredi", "Samedi",
            ][chrono::Datelike::weekday(&date).num_days_from_sunday() as usize];
            (day.into(), paris(stamp).1)
        }),
        "EPG-Multichaines",
    );
    let tiles = check_native(&grid, &b, &g, now, "Natif-Grille");
    let active = tiles.iter().find(|t| t.focused).unwrap();
    assert!(active.label.contains("Le grand voyage"));
    assert!(!tiles
        .iter()
        .any(|t| t.label == "hors grille" || t.label == "Océan"));
    let point = |r: [f32; 4]| ((r[0] + r[2]) / 2., (r[1] + r[3]) / 2.);
    let (x, y) = point(active.rect);
    assert_eq!(grid.touch(&b, &g, now, x, y, (1600., false)), Some(23));
    assert_eq!(grid.focus, Focus::Row(1));
    assert_eq!(html.matches("class='guide-row'").count(), 9);
    assert!(
        html.contains("Le grand voyage")
            && html.contains("1 – 9 / 10")
            && !html.contains("hors grille")
            && !html.contains("Océan")
    );
    assert_eq!(grid.key(&b, &g, now, 23), Action::Watch(None));
    grid.key(&b, &g, now, 93);
    assert_eq!(grid.first(), 9);
    grid.key(&b, &g, now, 92);
    grid.key(&b, &g, now, 21);
    assert_eq!(grid.focus, Focus::Day(0));
    grid.key(&b, &g, now, 22);
    grid.key(&b, &g, now, 23);
    assert_eq!(grid.start, days[1]);
    grid.key(&b, &g, now, 19);
    grid.key(&b, &g, now, 23);
    grid.key(&b, &g, now, 21);
    grid.key(&b, &g, now, 23);
    assert_eq!(grid.start, now - 900 - 3600);
    for key in [20, 20, 22] {
        grid.key(&b, &g, now, key);
    }
    assert_eq!(
        grid.key(&b, &g, now, 23),
        Action::Watch(Some(now - 900 - 3600))
    );
    assert_eq!(grid.key(&b, &g, now, 165), Action::Details);
    assert_eq!(grid.key(&b, &g, now, 4), Action::Close);
    grid.key(&b, &g, now, 184);
    assert_eq!(
        grid.touch(&b, &g, now, 0.4, 0.336, (1600., false)),
        Some(23)
    );
    assert_eq!(grid.slot, 1);
    assert_eq!(grid.focus, Focus::Row(1));
    assert_eq!(
        grid.touch(&b, &g, now, 0.08, 0.09, (1600., false)),
        Some(23)
    );
    assert_eq!(grid.key(&b, &g, now, 23), Action::Close);
    for (width, centres) in [
        (960., [0.093, 0.173, 0.236, 0.303, 0.369, 0.435, 0.507]),
        (1280., [0.091, 0.169, 0.230, 0.295, 0.359, 0.424, 0.493]),
        (1600., [0.090, 0.166, 0.227, 0.290, 0.353, 0.416, 0.484]),
        (1920., [0.129, 0.204, 0.263, 0.325, 0.387, 0.449, 0.516]),
    ] {
        for (day, x) in centres.into_iter().enumerate() {
            assert_eq!(grid.touch(&b, &g, now, x, 0.155, (width, false)), Some(23));
            assert_eq!(grid.focus, Focus::Day(day));
            grid.key(&b, &g, now, 23);
            assert_eq!(grid.day(), day);
        }
    }
    let wheel = Instant::now();
    assert_eq!(grid.wheel(20, wheel), Some(93));
    assert_eq!(grid.wheel(20, wheel + Duration::from_millis(220)), None);
    assert_eq!(grid.wheel(19, wheel + Duration::from_millis(241)), Some(92));
    assert_eq!(grid.wheel(21, wheel + Duration::from_millis(242)), Some(21));
    grid.start = days[0];
    grid.focus = Focus::Header(2);
    grid.key(&b, &g, now, 21);
    assert_eq!(grid.focus, Focus::Header(0));
    assert_eq!(grid.touch(&b, &g, now, 0.87, 0.09, (1600., false)), None);
    assert_eq!(
        grid.touch(&b, &g, now, 0.10, 0.09, (1920., false)),
        Some(23)
    );
    assert_eq!(grid.key(&b, &g, now, 23), Action::Close);
    assert_eq!(b.selected, 1);
}

#[test]
fn partial_manual_xmltv_in_english_keeps_other_channels_and_non_replay_timezone() {
    // The automatic guide for the first station is a local portal clock,
    // while the manual bilingual XMLTV only covers the second station.
    let src = Source::parse("https://media.invalid/get.php?username=test&password=test").unwrap();
    let catalog = dock_core::load_with(&src, |url| {
        let body = if !url.contains("&action=") {
            r#"{"user_info":{"auth":1},"server_info":{"timezone":"Europe/Paris"}}"#
        } else if url.ends_with("action=get_live_streams") {
            r#"[{"stream_id":1,"name":"Paris TV","epg_channel_id":"Paris"},{"stream_id":2,"name":"City","epg_channel_id":"City"}]"#
        } else {
            "[]"
        };
        Ok((url.into(), body.as_bytes().into()))
    })
    .unwrap();
    let now = ts("2026-12-27T20:10:00+01:00");
    let channel = &catalog.items[0];
    assert!(channel.catchup.is_none());
    assert_eq!(channel.schedule_zone(), "Europe/Paris");
    let raw = br#"<tv><programme channel="City" start="20261227190000 +0000" stop="20261227211500 +0100"><title lang="fr">La ville</title><title lang="en">City lights</title><desc lang="en">News &amp; culture &lt;live&gt;</desc></programme></tv>"#;
    let (mut docs, mut calls) = (0, 0);
    let response=read(&src,channel,&[],Xml{english:true,manual:true,url:Some("https://guide.invalid/guide")},now,
        |url| {
            assert!(url.contains("stream_id=1"));
            calls+=1;
            Ok((url.into(),br#"{"epg_listings":[{"title":"Paris journal","start":"2026-12-27 20:00:00","end":"2026-12-27 21:00:00"}]}"#.to_vec()))
        },
        |_| { docs+=1; Ok(raw.to_vec()) }).unwrap();
    assert_eq!((calls, docs), (1, 1));
    let mut guide = Cache::default();
    guide.remember(response, now);
    assert!(guide.fresh_xml(now));
    assert_eq!(guide.current(channel, now).unwrap().start, now - 600);
    assert_eq!(
        guide.current(&catalog.items[1], now).unwrap().title,
        "City lights"
    );
    let mut browser = Browser::new(catalog, false);
    browser.filter = 1;
    let days = std::array::from_fn(|i| ts("2026-12-27T00:00:00+01:00") + 86400 * i as i64);
    let grid = grid::Grid::new(&browser, now, days).unwrap();
    assert_eq!(grid.pending(&browser, &guide, now), None);
    let html = render(
        &browser,
        &guide,
        now,
        Screen::Timeline(&grid, |stamp| {
            let date = chrono::DateTime::from_timestamp(stamp + 3600, 0).unwrap();
            (date.format("%A").to_string(), paris(stamp).1)
        }),
        "EPG-Fuseau-EN",
    );
    assert!(html.contains("City lights") && html.contains("Paris journal"));
    assert!(html.contains("News &amp; culture &lt;live&gt;") && !html.contains("<live>"));
    assert_eq!(html.matches("class='on-air ").count(), 2);
}

#[test]
fn guide_failure_retry_is_per_station_unless_the_provider_is_throttled() {
    let now = Instant::now();
    let sec = |n| now + Duration::from_secs(n);
    let mut retry = Retries::default();
    retry.failed(Some("a"), now);
    assert!(retry.blocked("a", sec(119)));
    assert!(!retry.blocked("b", sec(119)));
    assert!(!retry.blocked("a", sec(120)));
    retry.failed(Some("a"), sec(120));
    retry.failed(None, sec(130));
    retry.succeeded("other", sec(135));
    assert!(retry.blocked("other", sec(249)));
    assert!(!retry.blocked("other", sec(250)));
    assert!(retry.blocked("a", sec(359)));
    assert!(!retry.blocked("a", sec(360)));
    retry.succeeded("a", sec(360));
    assert!(retry.0.is_empty());
    for i in 0..200 {
        retry.failed(Some(&format!("ch{i}")), sec(500));
    }
    assert_eq!(retry.0.len(), 128);
}

fn live_archive_fixture() -> (Source, Browser, Cache, i64) {
    let list = r#"#EXTM3U
#EXTINF:-1 tvg-id="FR1",Direct
https://media.invalid/one.ts
#EXTINF:-1 tvg-id="FR2" catchup="append" catchup-days="1" catchup-source="?from={utc}&to={utcend}&request={now}",Archives
https://media.invalid/two.ts"#;
    let catalog = dock_core::parse_m3u(list, "").unwrap();
    let now = ts("2026-12-27T21:15:00+01:00");
    let mut cache = Cache::default();
    let rows = [
        (-3000, -1200, "Journal"),
        (-1200, 1800, "Émission"),
        (1800, 5400, "Film"),
    ]
    .map(|(a, z, name)| Programme {
        start: now + a,
        end: now + z,
        title: name.into(),
        ..Default::default()
    });
    cache.remember(
        Download {
            id: catalog.items[1].id.clone(),
            data: Data::Channel(rows.into()),
        },
        now,
    );
    (
        Source::Playlist(list.into()),
        Browser::new(catalog, false),
        cache,
        now,
    )
}

#[test]
fn live_sheet_waits_for_selected_row_and_keeps_catalogue_and_grid_cursors() {
    use grid::{Focus, Grid};
    let (source, browser, cache, now) = live_archive_fixture();
    let playing = browser.current().unwrap();
    let days = std::array::from_fn(|i| ts("2026-12-27T00:00:00+01:00") + 86400 * i as i64);
    let mut grid = Grid::new(&browser, now, days).unwrap();
    grid.slot = 1;
    grid.start = now - 3600;
    grid.focus = Focus::Row(1);
    grid.details(&browser, &cache, playing, now, false);
    let empty = Cache::default();
    assert_eq!(grid.pending(&browser, &empty, now), Some(1));
    let detail = grid.archive.as_mut().unwrap();
    assert!(!detail.from_player);
    assert!(!detail.refresh(&source, &empty, now, false).unwrap());
    assert!(detail.list.is_none());
    assert!(detail.refresh(&source, &cache, now, false).unwrap());
    assert_eq!(detail.list.as_ref().unwrap().selected, 0);
    detail.navigate(184, now, |t| t / 86400);
    assert_eq!(detail.list.as_ref().unwrap().selected, 1);
    detail.navigate(20, now, |t| t / 86400);
    assert_eq!(detail.list.as_ref().unwrap().selected, 2);
    assert_eq!(detail.touch(0.65, 0.19), Some(23));
    assert_eq!(detail.list.as_ref().unwrap().selected, 0);
    assert_eq!(detail.touch(0.02, 0.12), Some(4));
    assert_eq!(grid.pending(&browser, &cache, now), None);
    drop(grid.archive.take());
    assert_eq!(
        (grid.slot, grid.focus, browser.selected),
        (1, Focus::Row(1), 0)
    );
    assert!(browser.broadcasts.is_empty());
    assert_eq!(browser.current().unwrap().title, "Direct");
    grid.slot = 0;
    grid.details(&browser, &empty, playing, now, true);
    let detail = grid.archive.as_mut().unwrap();
    assert!(detail.from_player);
    assert!(detail.refresh(&source, &empty, now, true).is_err());
    assert_eq!(browser.selected, 0);
}

#[test]
fn live_sheet_confirmation_rechecks_source_access_replay_window_and_dynamic_url() {
    let (source, browser, cache, now) = live_archive_fixture();
    let playing = browser.current().unwrap();
    let channel = &browser.catalog.items[1];
    let mut profile = Member::new("Maison", false);
    let mut detail = archive::Archive::new(channel.clone(), playing, false, None);
    assert!(detail
        .confirm(&source, channel, playing, &profile, "demo", now)
        .is_err());
    detail.refresh(&source, &cache, now, false).unwrap();
    let current = detail
        .confirm(&source, channel, playing, &profile, "demo", now)
        .unwrap();
    assert_eq!(current.id, channel.id);
    assert_eq!(current.kind, Kind::Live);
    detail.navigate(20, now, |t| t / 86400);
    assert!(detail
        .confirm(&source, channel, playing, &profile, "demo", now)
        .is_err());
    detail.navigate(92, now, |t| t / 86400);
    let replay = detail
        .confirm(&source, channel, playing, &profile, "demo", now + 30)
        .unwrap();
    assert!(replay.url.ends_with(&format!("request={}", now + 30)));
    assert_eq!(replay.kind, Kind::Movie);
    profile.hidden.insert(channel.id.clone());
    assert!(detail
        .confirm(&source, channel, playing, &profile, "demo", now + 31)
        .is_err());
    profile.hidden.clear();
    assert!(detail
        .confirm(&source, playing, playing, &profile, "demo", now + 32)
        .is_err());
    assert!(detail
        .confirm(&source, channel, channel, &profile, "demo", now + 33)
        .is_err());
    assert!(detail
        .confirm(&source, channel, playing, &profile, "demo", now + 86400)
        .is_err());
    assert!(detail
        .list
        .as_ref()
        .unwrap()
        .current()
        .unwrap()
        .url
        .is_empty());
    assert_eq!(browser.selected, 0);
}

fn check_native(
    grid: &grid::Grid,
    b: &Browser,
    g: &Cache,
    now: i64,
    name: &str,
) -> Vec<native::Tile> {
    let mut member = Member::new("Maison", false);
    member.settings.language = 2;
    let ui = native::GuideView {
        grid,
        browser: b,
        cache: g,
        member: &member,
        now,
        note: "",
        label: |stamp, _| {
            let date = chrono::DateTime::from_timestamp(stamp + 3600, 0).unwrap();
            let day = [
                "Dimanche", "Lundi", "Mardi", "Mercredi", "Jeudi", "Vendredi", "Samedi",
            ][chrono::Datelike::weekday(&date).num_days_from_sunday() as usize];
            (format!("{day} {}", date.format("%d/%m")), paris(stamp).1)
        },
    };
    for width in [960, 1280, 1600, 1920, 3840] {
        let height = width * 9 / 16;
        let tiles = ui.layout(width as f32);
        assert!(tiles.len() <= 224);
        assert!(tiles.iter().filter(|t| t.focused).count() <= 1);
        for tile in &tiles {
            let [x, y, w, h] = tile.pixels(width, height);
            assert!(x >= 0 && y >= 0 && w > 0 && h > 0 && x + w <= width && y + h <= height);
            let [l, t, r, b] = tile.rect;
            assert!(l >= 0. && t >= 0. && l < r && t < b && r <= 1. && b <= 1.);
            assert!(!tile.label.contains("://") && !tile.label.contains("request="));
        }
    }
    let tiles = ui.layout(1600.);
    if let Some(dir) = std::env::var_os("DOCK_ANDROID_SCREENS") {
        let model=tiles.iter().map(|t|serde_json::json!({
            "rect":t.pixels(1600,900),"label":t.label,"color":t.foreground,"focus":t.focused,
            "background":t.bg,"center":t.center,"lines":t.lines,"size":t.size
        })).collect::<Vec<_>>();
        let path = std::path::Path::new(&dir).join(format!("{name}.json"));
        std::fs::write(path, serde_json::to_vec(&model).unwrap()).unwrap();
    }
    tiles
}

#[test]
fn webview_loss_keeps_live_guide_programme_cursor_and_expiry_checks() {
    let (source, browser, cache, now) = live_archive_fixture();
    let mut grid = grid::Grid::new(
        &browser,
        now,
        std::array::from_fn(|i| ts("2026-12-27T00:00:00+01:00") + 86400 * i as i64),
    )
    .unwrap();
    let playing = browser.current().unwrap();
    grid.slot = 1;
    grid.details(&browser, &cache, playing, now, false);
    let empty = check_native(&grid, &browser, &Cache::default(), now, "Natif-Chargement");
    assert!(empty.iter().any(|t| t.label == "Chargement…"));
    grid.archive
        .as_mut()
        .unwrap()
        .refresh(&source, &cache, now, false)
        .unwrap();
    let direct = check_native(&grid, &browser, &cache, now, "Natif-Direct");
    assert!(direct
        .iter()
        .any(|t| t.focused && t.label.contains("Émission")));
    assert_eq!(
        grid.touch(&browser, &cache, now, 0.5, 0.19, (1600., false)),
        Some(23)
    );
    let replay = check_native(&grid, &browser, &cache, now, "Natif-Replay");
    assert!(replay
        .iter()
        .any(|t| t.focused && t.label.contains("Journal")));
    assert!(replay.iter().any(|t| t.label.contains("Voir le replay")));
    assert_eq!(
        grid.touch(&browser, &cache, now, 0.2, 0.81, (1600., false)),
        Some(23)
    );
    let channel = grid.item(&browser, grid.slot).unwrap();
    let detail = grid.archive.as_mut().unwrap();
    let profile = Member::new("Maison", false);
    assert!(detail
        .confirm(&source, channel, playing, &profile, "demo", now + 15)
        .unwrap()
        .url
        .ends_with(&format!("request={}", now + 15)));
    assert!(detail
        .confirm(&source, channel, playing, &profile, "demo", now + 86400)
        .is_err());
    assert_eq!(browser.selected, 0);
}

#[test]
fn empty_xtream_grid_only_borrows_a_permitted_schedule_never_the_stream() {
    let source =
        Source::parse("https://media.invalid/get.php?username=test&password=test").unwrap();
    let catalog=dock_core::load_with(&source,|url|{
        let body=if !url.contains("&action="){
            r#"{"user_info":{"auth":1},"server_info":{"timezone":"Europe/Paris"}}"#
        }else if url.contains("action=get_live_categories"){
            r#"[{"category_id":"1","category_name":"FR | France"}]"#
        }else if url.contains("action=get_live_streams"){
            r#"[{"stream_id":42,"category_id":"1","name":"TF1 UHD","tv_archive":1,"tv_archive_duration":2},{"stream_id":43,"category_id":"1","name":"TF1 HD"},{"stream_id":44,"category_id":"1","name":"TF1 SD"},{"stream_id":45,"category_id":"1","name":"TF1 +1"}]"#
        }else{"[]"};
        Ok((url.into(),body.as_bytes().into()))
    }).unwrap();
    let ch = &catalog.items[0];
    let mut member = Member::new("Jeunesse", true);
    let permitted = |member: &Member| alternatives(&source, ch, &catalog.items, member, "demo");
    assert!(permitted(&member).is_empty());
    member.allowed.insert(ch.id.clone());
    member.allowed.insert(catalog.items[2].id.clone());
    member.allowed.insert(catalog.items[3].id.clone());
    let choices = permitted(&member);
    assert_eq!(choices.len(), 1);
    assert_eq!(choices[0].id, catalog.items[2].id);
    assert!(alternatives(
        &Source::Playlist("".into()),
        ch,
        &catalog.items,
        &member,
        "demo"
    )
    .is_empty());
    let now = ts("2026-12-27T21:15:00+01:00");
    let mut requests = vec![];
    let download=read(&source,ch,&choices,Xml{manual:false,english:false,url:None},now,
        |url|{
            if url.contains("stream_id=42"){
                requests.push(42);
                return Ok((url.into(),br#"{"epg_listings":[]}"#.to_vec()));
            }
            assert!(url.contains("stream_id=44"));
            requests.push(44);
            Ok((url.into(),br#"{"epg_listings":[{"title":"Journal du soir","start":"2026-12-27 20:00:00","end":"2026-12-27 21:00:00"},{"title":"Concert","start":"2026-12-27 21:00:00","end":"2026-12-27 22:00:00"}]}"#.to_vec()))
        },|_|panic!()).unwrap();
    assert_eq!(requests, [42, 42, 44]);
    assert_eq!(download.id, ch.id);
    let mut cache = Cache::default();
    cache.remember(download, now);
    assert!(cache.rows(&choices[0], now, false).is_none());
    let guide = programmes(cache.rows(ch, now, true).unwrap(), &source, ch, now);
    assert_eq!(guide.current().unwrap().url, ch.url);
    assert!(guide.catalog.items[0].url.ends_with("/42.ts"));
    let mut calls = 0;
    let limited = read(
        &source,
        ch,
        &choices,
        Xml {
            manual: false,
            english: false,
            url: None,
        },
        now,
        |_| {
            calls += 1;
            Err("HTTP 429".into())
        },
        |_| panic!(),
    );
    assert!(limited.is_err_and(|e| throttled(&e)));
    assert_eq!(calls, 1);
}

#[test]
fn two_minute_and_single_letter_programmes_remain_visible_and_selectable() {
    use grid::{Action, Focus, Grid};
    let now = ts("2026-12-27T21:15:00+01:00");
    let channel = Item {
        id: "short".into(),
        kind: Kind::Live,
        title: "TV Minute".into(),
        ..Default::default()
    };
    let browser = Browser::new(
        dock_core::Catalog {
            items: vec![channel],
            guide_url: None,
        },
        false,
    );
    let days = std::array::from_fn(|i| ts("2026-12-27T00:00:00+01:00") + 86400 * i as i64);
    let mut grid = Grid::new(&browser, now, days).unwrap();
    let mut guide = Cache::default();
    let row = |a: i64, b: i64, label: &str| {
        serde_json::json!({"title":label,
        "start_timestamp":grid.start+a,"stop_timestamp":grid.start+b})
    };
    let mock = serde_json::json!({"epg_listings":[
        row(0,840,"En scène"), row(840,960,"UQ=="), row(960,1020,"Météo express"),
        row(1020,1050,"<mini>"),row(1050,7200,"Le cinéma du dimanche")
    ]});
    let data = dock_core::parse_xtream_guide(&serde_json::to_vec(&mock).unwrap()).unwrap();
    assert_eq!(data[1].title, "Q");
    assert_eq!(data[1].end - data[1].start, 120);
    guide.remember(
        Download {
            id: "short".into(),
            data: Data::Channel(data),
        },
        now,
    );
    assert_eq!(grid.key(&browser, &guide, now, 22), Action::Draw);
    assert_eq!(grid.key(&browser, &guide, now, 22), Action::Draw);
    assert_eq!(grid.focus, Focus::Row(2));
    let html = render(
        &browser,
        &guide,
        now,
        Screen::Timeline(&grid, paris),
        "EPG-Court",
    );
    assert!(html.contains("21:14 – 21:16 · Q"));
    assert!(html.contains("aria-label='21:14 · Q'"));
    assert!(!html.contains("<mini>"));
    let tiles = check_native(&grid, &browser, &guide, now, "Natif-Court");
    assert!(tiles
        .iter()
        .any(|tile| tile.label.contains("21:14 – 21:16  ·  Q")));
    let active = tiles.iter().find(|t| t.focused).unwrap();
    let [x, y, z, t] = active.rect;
    assert_eq!(
        grid.touch(
            &browser,
            &guide,
            now,
            (x + z) / 2.,
            (y + t) / 2.,
            (1600., false)
        ),
        Some(23)
    );
    assert_eq!(grid.focus, Focus::Row(2));
    assert_eq!(grid.key(&browser, &guide, now, 22), Action::Draw);
    assert_eq!(grid.focus, Focus::Row(3));
    let html = render(
        &browser,
        &guide,
        now,
        Screen::Timeline(&grid, paris),
        "EPG-Minute",
    );
    assert!(html.contains("21:16 – 21:17 · Météo express"));
    assert!(html.contains("&lt;mini&gt;"));
}

#[test]
fn guide_keeps_only_the_visible_channels_in_a_mixed_backdrop_and_avoids_disabled_keys() {
    use super::grid::{Action, Focus, Grid};
    let now = ts("2026-12-27T21:15:00+01:00");
    let start = now - 900;
    let days = std::array::from_fn(|i| start - 21 * 3600 + i as i64 * 86400);
    let mut list = Browser::new(crate::browse::showroom(), false);
    let channel = list
        .catalog
        .items
        .iter()
        .position(|it| it.kind == Kind::Live)
        .unwrap();
    let film = list
        .catalog
        .items
        .iter()
        .position(|it| it.kind == Kind::Movie)
        .unwrap();
    list.matches = vec![film, channel];
    list.selected = 1;
    let it = &list.catalog.items[channel];
    let mut guide = Cache::default();
    guide.remember(
        Download {
            id: it.id.clone(),
            data: Data::Channel(vec![Programme {
                start,
                end: start + 1200,
                title: "Matin".to_owned(),
                ..Default::default()
            }]),
        },
        now,
    );
    let mut grid = Grid::new(&list, now, days).unwrap();
    let member = Member::new("Maison", false);
    let ui = UI {
        member: &member,
        bar: &Bar::default(),
        browser: &list,
        scope: "fixture",
        note: "",
        art: &BTreeMap::new(),
        group: "",
        folder: None,
        guide: Some((&guide, now)),
    };
    let html = ui.render(Screen::Timeline(&grid, paris));
    let underlay = html.split("class='guide-dimmer'").next().unwrap();
    assert!(underlay.contains("class='guide-underlay'") && underlay.contains(&it.title));
    assert!(!underlay.contains(&list.catalog.items[film].title));
    assert_eq!(underlay.matches("class='media-item ").count(), 1);
    assert_eq!(grid.key(&list, &guide, now, 20), Action::Draw);
    assert_eq!(grid.focus, Focus::Row(0));
    grid.key(&list, &guide, now, 22);
    assert_eq!(grid.focus, Focus::Row(1));
    grid.key(&list, &guide, now, 22);
    assert_eq!(grid.focus, Focus::Row(0));
    assert_eq!(list.selected, 1);
    list.matches.swap(0, 1);
    assert!(grid.item(&list, 0).is_none());
}

#[test]
fn station_index_preserves_collisions_zone_and_profile_checks_without_stream_urls() {
    let source =
        Source::parse("https://media.invalid/get.php?username=test&password=test").unwrap();
    let mut items = Vec::new();
    for (i, (title, guide)) in [
        ("TF1 UHD", "ambiguous"),
        ("TF1 SD", "ambiguous"),
        ("France 4", "ambiguous"),
        ("TF1 FHD", "national"),
        ("TF1 +1", "national"),
        ("Autre chaîne", ""),
    ]
    .into_iter()
    .enumerate()
    {
        items.push(Item {
            id: format!("one:live:{i}"),
            kind: Kind::Live,
            title: title.into(),
            group: "FR | France".into(),
            guide_id: guide.into(),
            guide_timezone: "Europe/Paris".into(),
            url: "https://media.invalid/stream".into(),
            ..Default::default()
        });
    }
    let b = Browser::new(
        dock_core::Catalog {
            items,
            guide_url: None,
        },
        false,
    );
    assert_eq!(b.guide_stations.len(), 4);
    assert!(b
        .guide_stations
        .iter()
        .all(|it| it.url.is_empty() && it.schedule_zone() == "Europe/Paris"));
    let channel = &b.catalog.items[0];
    let mut member = Member::new("Maison", false);
    let select = |src: &[Item], m: &Member| {
        alternatives(&source, channel, src, m, "one")
            .into_iter()
            .map(|it| it.id)
            .collect::<Vec<_>>()
    };
    let choices = select(&b.guide_stations, &member);
    assert_eq!(choices, ["one:live:3"]);
    assert_eq!(choices, select(&b.catalog.items, &member));
    member.hidden.insert("one:live:3".into());
    assert!(select(&b.guide_stations, &member).is_empty());
    assert_eq!(
        select(&b.guide_stations, &member),
        select(&b.catalog.items, &member)
    );
    member.hidden.clear();
    member.child = true;
    member.allowed.insert(channel.id.clone());
    assert!(select(&b.guide_stations, &member).is_empty());
}

#[test]
fn fresh_xml_updates_a_cached_empty_or_expired_channel_but_keeps_current_station_data() {
    let now = ts("2026-01-01T09:30:00Z");
    let channel = Item {
        id: "one".into(),
        guide_id: "FR".into(),
        kind: Kind::Live,
        ..Default::default()
    };
    let raw=br#"<tv><programme channel="FR" start="20260101090000 +0000" stop="20260101100000 +0000"><title>Actualite</title></programme></tv>"#;
    let mut c = Cache::default();
    let store = |rows| Download {
        id: "one".to_owned(),
        data: Data::Channel(rows),
    };
    c.remember(store(Vec::new()), now);
    assert_eq!(c.rows(&channel, now, true).unwrap().len(), 0);
    c.remember(
        Download {
            id: "two".into(),
            data: Data::Xml(dock_core::parse_xmltv_language(raw, false).unwrap()),
        },
        now,
    );
    assert_eq!(c.current(&channel, now).unwrap().title, "Actualite");
    c.remember(
        store(vec![Programme {
            start: now - 10,
            end: now + 40,
            title: "Actualité locale".into(),
            ..Default::default()
        }]),
        now,
    );
    assert_eq!(c.current(&channel, now).unwrap().title, "Actualité locale");
    assert_eq!(c.current(&channel, now + 44).unwrap().title, "Actualite");
    assert!(c.rows(&channel, now + 3601, true).is_none());
}
