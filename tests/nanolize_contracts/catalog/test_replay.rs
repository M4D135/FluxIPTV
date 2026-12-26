use dock_iptv_sdk::catalog::{load_with, parse_m3u, replay_url, Item, Programme, Source};

pub fn tests() -> Vec<(&'static str, fn())> {
    vec![
        ("archive_window", archive_window),
        ("template_times", template_times),
        ("channel_overrides", channel_overrides),
        ("invalid_templates", invalid_templates),
        ("template_size", template_size),
        ("playlist_xc", playlist_xc),
        ("provider_zone_and_scope", provider_zone_and_scope),
    ]
}

fn show(start: i64, end: i64) -> Programme {
    Programme {
        start,
        end,
        ..Programme::default()
    }
}

fn playlist() -> Source {
    Source::parse("https://tv.invalid/list").unwrap()
}

fn channel(attributes: &str) -> Item {
    let input = format!("#EXTINF:-1 {attributes},Channel\nhttps://tv.invalid/live/2?sig=a%2Bb#top");
    parse_m3u(&input, "")
        .unwrap()
        .items
        .into_iter()
        .next()
        .unwrap()
}

fn archive_window() {
    let source = playlist();
    let item=channel("catchup=append catchup-days=1 catchup-source='&s={start}&e={end}&d={duration}&n={duration:60}'");
    let url = |start, end, now| replay_url(&source, &item, &show(start, end), now);
    assert_eq!(
        url(0, 1, 1).as_deref(),
        Some("https://tv.invalid/live/2?sig=a%2Bb&s=0&e=1&d=1&n=1")
    );
    assert_eq!(
        url(0, 86400, 86400).as_deref(),
        Some("https://tv.invalid/live/2?sig=a%2Bb&s=0&e=86400&d=86400&n=1440")
    );
    assert_eq!(url(0, 86400, 86401), None);
    assert_eq!(url(0, 86401, 1), None);
    assert_eq!(url(2, 2, 3), None);
    assert_eq!(url(3, 2, 4), None);
    assert_eq!(url(3, 4, 2), None);
    assert_eq!(url(3, 4, 3), None);
    assert_eq!(url(i64::MIN, i64::MAX, i64::MIN + 1), None);
    assert_eq!(url(253402300800, 253402300801, 253402300801), None);
}

fn template_times() {
    let item=channel("catchup-days=1 catchup-correction=-0.5 catchup-source='https://cdn.invalid/{Y}/{m}/{d}/{H}-{M}-{S}?s=${utc}&e={utcend}&at={lutc}&t={now}&ts={timestamp}&n={duration:60}'");
    let source = playlist();
    let programme = show(61, 181);
    assert_eq!(
        replay_url(&source, &item, &programme, 121).as_deref(),
        Some("https://cdn.invalid/1969/12/31/23-31-01?s=-1739&e=-1679&at=121&t=121&ts=121&n=1")
    );
    assert_eq!(
        replay_url(&source, &item, &programme, 122).as_deref(),
        Some("https://cdn.invalid/1969/12/31/23-31-01?s=-1739&e=-1678&at=122&t=122&ts=122&n=2")
    );
    assert_eq!(
        replay_url(&source, &item, &programme, 500).as_deref(),
        Some("https://cdn.invalid/1969/12/31/23-31-01?s=-1739&e=-1619&at=500&t=500&ts=500&n=2")
    );
}

fn channel_overrides() {
    let list = parse_m3u(
        "#EXTM3U catchup=APPEND catchup-days=2 catchup-source='?s={utc}' catchup-correction=24\n\
        #EXTINF:-1,Header\n1\n\
        #EXTINF:-1 catchup-days=1 catchup-correction=-24,Override\n2\n\
        #EXTINF:-1 timeshift=1 catchup-correction=0,Shift\n3\n\
        #EXTINF:-1 catchup-days=0,Disabled\n4\n\
        #EXTINF:-1 type=vod,VOD\n5\n\
        #EXTINF:-1 catchup-correction=24.001,Outside\n6\n\
        #EXTINF:-1 catchup-correction=NaN,Invalid\n7\n\
        #EXTINF:-1 catchup=unknown,Unknown\n8",
        "https://tv.invalid/list",
    )
    .unwrap();
    let source = playlist();
    let p = show(0, 61);
    let at = |index: usize, now| replay_url(&source, &list.items[index], &p, now);
    assert_eq!(
        at(0, 172800).as_deref(),
        Some("https://tv.invalid/1?s=86400")
    );
    assert_eq!(
        at(1, 86400).as_deref(),
        Some("https://tv.invalid/2?s=-86400")
    );
    assert_eq!(at(1, 86401), None);
    assert_eq!(
        at(2, 100).as_deref(),
        Some("https://tv.invalid/3?utc=0&lutc=100")
    );
    assert_eq!(list.items.len(), 8);
    for row in &list.items[3..] {
        assert!(row.catchup.is_none());
        assert_eq!(replay_url(&source, row, &p, 10), None);
    }
}

fn invalid_templates() {
    let source = playlist();
    let p = show(0, 2);
    for (mode, template) in [
        ("append", "?s={utc"),
        ("shift", "?s={utc}}"),
        ("append", "?s=}{utc}"),
        ("append", "?s={missing}"),
        ("append", "?s={duration:}"),
        ("append", "?s={duration:0}"),
        ("append", "?s={duration:01}"),
        ("append", "?s={duration:1000000}"),
        ("append", "https://cdn.invalid/{utc}"),
        ("default", "?s={utc}"),
        ("default", "https://u@cdn.invalid/{utc}"),
        ("default", "file:///tmp/{utc}"),
    ] {
        let item = channel(&format!(
            "catchup={mode} catchup-days=1 catchup-source='{template}'"
        ));
        assert_eq!(replay_url(&source, &item, &p, 2), None, "{template}");
    }
}

fn template_size() {
    let suffix = "{duration:999999}";
    let template = format!("?d={}&v={suffix}", "x".repeat(8192 - 6 - suffix.len()));
    let make = |text: &str| {
        channel(&format!(
            "catchup=append catchup-days=1 catchup-source='{text}'"
        ))
    };
    let item = make(&template);
    let url = replay_url(&playlist(), &item, &show(0, 86400), 86400).unwrap();
    assert_eq!(
        url,
        format!(
            "https://tv.invalid/live/2?sig=a%2Bb&d={}&v=1",
            "x".repeat(8192 - 6 - suffix.len())
        )
    );
    assert!(make(&(template + "a")).catchup.is_none());
}

fn playlist_xc() {
    let catalog = parse_m3u(
        "#EXTM3U catchup=xc catchup-days=1\n\
        #EXTINF:-1,News\nhttps://tv.invalid/proxy/live/u/p/42.ts?key=x#frag\n\
        #EXTINF:-1,Text\nhttps://tv.invalid/live/u/p/abc.ts\n\
        #EXTINF:-1,Vod\nhttps://tv.invalid/movie/u/p/42.ts",
        "",
    )
    .unwrap();
    let p = show(3600, 7200);
    let source = playlist();
    assert_eq!(
        replay_url(&source, &catalog.items[0], &p, 3661).as_deref(),
        Some("https://tv.invalid/proxy/timeshift/u/p/2/1970-01-01:01-00/42.ts")
    );
    assert_eq!(replay_url(&source, &catalog.items[1], &p, 3661), None);
    assert_eq!(replay_url(&source, &catalog.items[2], &p, 3661), None);
}

fn provider_zone_and_scope() {
    let source =
        Source::parse("https://tv.invalid/edge/get.php?username=u&password=a%2Fb").unwrap();
    let list = load_with(&source, |url| {
        let response = match url.split_once("&action=") {
            None => r#"{"user_info":{"auth":1},"server_info":{"timezone":"Europe/Paris"}}"#,
            Some((_, "get_live_streams")) => {
                r#"[
                {"stream_id":42,"name":"Channel","tv_archive":1,"tv_archive_duration":"1"},
                {"stream_id":43,"name":"External","tv_archive":1,"tv_archive_duration":1,
                 "direct_source":"https://other.invalid/live/u/p/43.ts"}
            ]"#
            }
            _ => "[]",
        };
        Ok((url.into(), response.as_bytes().to_vec()))
    })
    .unwrap();
    let item = &list.items[0];
    // Both 00:30 and 01:30 UTC map to 02:30 in Paris on 27 October 2024.
    for start in [1729989000, 1729992600] {
        assert_eq!(
            replay_url(&source, item, &show(start, start + 60), start + 60),
            None
        );
    }
    let p = show(1729994400, 1729994520);
    assert_eq!(
        replay_url(&source, item, &p, p.start + 60).as_deref(),
        Some("https://tv.invalid/edge/timeshift/u/a%2Fb/1/2024-10-27:03-00/42.ts")
    );
    assert_eq!(
        replay_url(&source, item, &p, p.end).as_deref(),
        Some("https://tv.invalid/edge/timeshift/u/a%2Fb/2/2024-10-27:03-00/42.ts")
    );
    let rotated = Source::parse("https://tv.invalid/edge/get.php?username=u&password=new").unwrap();
    assert_eq!(replay_url(&rotated, item, &p, p.end), None);
    assert_eq!(replay_url(&source, &list.items[1], &p, p.end), None);
}
