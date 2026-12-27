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
    let response=read(&src,channel,Xml{english:true,manual:true,url:Some("https://guide.invalid/guide")},now,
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
