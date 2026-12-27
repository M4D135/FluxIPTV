use chrono::DateTime;
use dock_core::*;
use flate2::{write::GzEncoder, Compression};
use std::io::Write;

fn time(s: &str) -> i64 {
    DateTime::parse_from_rfc3339(s).unwrap().timestamp()
}
fn show(start: i64, duration: i64) -> Programme {
    Programme {
        start,
        end: start + duration,
        ..Default::default()
    }
}

#[test]
fn xmltv_gzip_languages_timezone_and_name_resolution() {
    let xml = r#"<?xml version="1.0"?>
    <!DOCTYPE tv SYSTEM "xmltv.dtd">
    <tv>
        <channel id="a"><display-name>Tv  École</display-name><display-name>Sports</display-name></channel>
        <channel id="b"><display-name>Sports</display-name></channel>
        <programme channel="a" start="20261221130000 CET" stop="20261221123000 +00:00">
            <title lang="en">Weather</title><title lang="fr-FR">Météo &#38; mer</title>
            <desc><![CDATA[Pluie < 2 mm]]></desc><category>Sport &amp; Loisirs</category>
        </programme>
        <programme channel="a" start="202612211130 +0000"><title>Journal</title></programme>
        <programme channel="a" start="202612211200 +0000"><title>Doublon</title></programme>
        <programme channel="a" start="202612211230 +0000"><title>Sans fin</title></programme>
        <programme channel="a" start="202612211340 +00:60"><title>Fuseau invalide</title></programme>
        <programme channel="a" start="202602301410" stop="202603011011"><title>Date invalide</title></programme>
    </tv>"#;
    let mut compressed = GzEncoder::new(Vec::new(), Compression::fast());
    compressed.write_all(xml.as_bytes()).unwrap();
    let guide = parse_xmltv(&compressed.finish().unwrap()).unwrap();
    let mut channel = Item {
        title: "Tv ecole".into(),
        ..Default::default()
    };
    let rows = guide.schedule(&channel);
    assert_eq!(rows.len(), 2);
    let at = time("2026-12-21T12:00:00Z");
    assert_eq!(rows[0].end, at);
    assert_eq!(rows[1].title, "Météo & mer");
    assert_eq!(rows[1].description, "Pluie < 2 mm");
    assert_eq!(rows[1].category, "Sport & Loisirs");
    assert_eq!(guide.current(&channel, at - 1), Some(&rows[0]));
    assert_eq!(guide.current(&channel, at), Some(&rows[1]));
    assert_eq!(guide.current(&channel, at + 1800), None);
    channel.title = "Sports".into();
    assert!(guide.schedule(&channel).is_empty());
    channel.guide_id = "a".into();
    assert_eq!(guide.schedule(&channel).len(), 2);
    channel.kind = Kind::Movie;
    assert!(guide.schedule(&channel).is_empty());
}

#[test]
fn rejects_broken_xml_and_custom_entities() {
    for xml in [
        "<tv>",
        "<tv></tv><tv/>",
        "<tv/>bad",
        "<html/>",
        "<tv><channel></tv>",
        r#"<!DOCTYPE tv [<!ENTITY x SYSTEM "file:///test">]><tv/>"#,
        &format!("<tv>{}{}</tv>", "<a>".repeat(65), "</a>".repeat(65)),
    ] {
        assert!(parse_xmltv(xml.as_bytes()).is_err());
    }
    assert!(parse_xmltv(&[0x1f, 0x8b, 0]).is_err());
}

#[test]
fn playlist_catchup_interpolates_bounded_duration() {
    let source = Source::Playlist("https://tv.invalid".into());
    let list=parse_m3u(r#"#EXTM3U catchup-days="3"
        #EXTINF:-1 catchup="append" catchup-source="?t=${start}&duration={duration:60}&end={utcend}" catchup-correction="0.5",News
        https://tv.invalid/live/1?origin=app#frag
        #EXTINF:-1 timeshift="2",Sports
        https://tv.invalid/live/2
        #EXTINF:-1 catchup="default" catchup-source="https://tv.invalid/vod/{Y}/{m}/{d}?start={utc}&seconds={duration}",Replay
        https://tv.invalid/live/3
    "#,"").unwrap();
    let now = 1000301;
    let p = show(1000000, 600);
    let mut item = list.items[0].clone();
    assert_eq!(
        replay_url(&source, &item, &p, now).as_deref(),
        Some("https://tv.invalid/live/1?origin=app&t=1001800&duration=6&end=1002101")
    );
    assert_eq!(
        replay_url(&source, &list.items[1], &p, now).as_deref(),
        Some("https://tv.invalid/live/2?utc=1000000&lutc=1000301")
    );
    assert_eq!(
        replay_url(&source, &list.items[2], &p, now).as_deref(),
        Some("https://tv.invalid/vod/1970/01/12?start=1000000&seconds=301")
    );
    assert!(replay_url(&source, &item, &p, now + 4 * 86400).is_none());
    assert!(replay_url(&source, &item, &p, p.start).is_none());
    assert!(replay_url(&source, &item, &show(now - 50, 90000), now).is_none());
    for bad in [
        "?t={other}",
        "?t={duration:0}",
        "?t={start}}",
        "file:///bad?x={utc}",
    ] {
        item.catchup.as_mut().unwrap().template = bad.into();
        assert!(replay_url(&source, &item, &p, now).is_none());
    }
}

#[test]
fn xtream_replay_respects_account_scope_server_time_and_dst() {
    let source =
        Source::parse("https://tv.invalid/prefix/get.php?username=u&password=p%2Fw").unwrap();
    let catalog = load_with(&source, |url| {
        let body = if !url.contains("&action=") {
            r#"{"user_info":{"auth":1},"server_info":{"timezone":"Europe/Paris"}}"#
        } else if url.ends_with("action=get_live_streams") {
            r#"[{"stream_id":42,"name":"News","tv_archive":1,"tv_archive_duration":2}]"#
        } else {
            "[]"
        };
        Ok((url.into(), body.as_bytes().into()))
    })
    .unwrap();
    let p = show(time("2026-03-29T01:15:00Z"), 1800);
    let channel = &catalog.items[0];
    assert_eq!(
        replay_url(&source, channel, &p, p.end).as_deref(),
        Some("https://tv.invalid/prefix/timeshift/u/p%2Fw/30/2026-03-29:03-15/42.ts")
    );
    let other =
        Source::parse("https://tv.invalid/prefix/get.php?username=u&password=changed").unwrap();
    assert!(replay_url(&other, channel, &p, p.end).is_none());
    let ambiguous = show(time("2026-10-25T00:15:00Z"), 1800);
    assert!(replay_url(&source, channel, &ambiguous, ambiguous.end).is_none());
}

#[test]
fn guide_field_limits_are_utf8_safe_and_omit_later_fragments() {
    let title = "e".repeat(1023);
    let summary = "d".repeat(8190);
    let xml = format!(
        r#"<tv><programme channel="n" start="202612010900" stop="202612011000">
        <title>{title}é<![CDATA[X]]></title><desc><![CDATA[{summary}🎬]]>X</desc><category>Info</category>
        </programme></tv>"#
    );
    let guide = parse_xmltv(xml.as_bytes()).unwrap();
    let programme = &guide.schedules["n"][0];
    assert_eq!(programme.title, title);
    assert_eq!(programme.description, summary);
    assert_eq!(programme.category, "Info");
}

#[test]
fn xtream_per_channel_fallback_and_mixed_text() {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let encoded = STANDARD.encode("Météo à Lyon");
    let body = format!(
        r#"{{"epg_listings":[
        {{"title":"{encoded}","start_timestamp":"9999999999999","start":"2026-12-01 09:00:00","end":"2026-12-01T10:15:00+01:00"}},
        {{"title":"Duplicate","start_timestamp":"100","stop_timestamp":110}},
        {{"title":"Film","description":"Résumé","start_timestamp":100,"stop_timestamp":"130"}},
        {{"title":"Future","start_timestamp":500,"stop_timestamp":300}}
    ]}}"#
    );
    let source = Source::parse("https://tv.invalid/player_api.php?username=u&password=p").unwrap();
    let channel = Item {
        id: format!("{}:live:35", source.id()),
        ..Default::default()
    };
    for fallback in [false, true] {
        let mut calls = 0;
        let list = channel_programmes_with(&source, &channel, |url| {
            calls += 1;
            assert!(url.contains("&stream_id=35"));
            if calls == 1 {
                assert!(url.contains("action=get_simple_data_table"));
                if fallback {
                    return Ok((url.into(), br#"{"epg_listings":[]}"#.to_vec()));
                }
            } else {
                assert!(url.contains("action=get_short_epg"));
            }
            Ok((url.into(), body.as_bytes().into()))
        })
        .unwrap();
        assert_eq!(calls, if fallback { 2 } else { 1 });
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].title, "Film");
        assert_eq!(list[0].description, "Résumé");
        assert_eq!(list[1].title, "Météo à Lyon");
        assert_eq!(list[1].end - list[1].start, 900);
    }
    assert!(parse_xtream_guide(br#"{"error":"unavailable"}"#).is_err());
}

#[test]
fn xmltv_obeys_interface_language_and_preserves_a_missing_translation() {
    let xml=br#"<tv><programme channel="n" start="202612010900" stop="202612011000"><title lang="fr">Journal</title><title lang="en-GB">News</title><desc lang="fr">Info</desc></programme></tv>"#;
    let en = parse_xmltv_language(xml, true).unwrap();
    assert_eq!(en.schedules["n"][0].title, "News");
    assert_eq!(en.schedules["n"][0].description, "Info");
    assert_eq!(parse_xmltv(xml).unwrap().schedules["n"][0].title, "Journal");
}

#[test]
fn xtream_accepts_indexed_and_flat_listings_and_provider_local_dates() {
    let src = Source::parse("https://tv.invalid/player_api.php?username=u&password=p").unwrap();
    let item = Item {
        id: format!("{}:live:9", src.id()),
        catchup: Some(Catchup {
            timezone: "Europe/Paris".into(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let raw = r#"{"epg_listings":{"3":{"title":"Les Alpes","start":"2026-07-01 11:10:00","end":"2026-07-01 11:50:00","desc":"Documentaire"},"1":{"title":"Le journal","start_timestamp":100.5,"end_timestamp":"125.1"},"2":{"title":"Plus long","start_timestamp":100,"end_timestamp":"180"}}}"#;
    let list = channel_programmes_with(&src, &item, |url| Ok((url.into(), raw.as_bytes().into())))
        .unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].title, "Plus long");
    assert_eq!(list[1].start, time("2026-07-01T09:10:00Z"));
    assert_eq!(list[1].description, "Documentaire");
    assert_eq!(
        parse_xtream_guide(br#"[{"title":"Test","start_timestamp":120,"end_timestamp":180}]"#)
            .unwrap()
            .len(),
        1
    );
    assert!(parse_xtream_guide(br#"{"epg_listings":null}"#)
        .unwrap()
        .is_empty());
    assert!(parse_xtream_guide(br#"{"epg_listings":[],"error":true}"#).is_err());
}

#[test]
fn a_rate_limited_guide_stops_without_a_second_request() {
    let source = Source::parse("https://tv.invalid/player_api.php?username=u&password=p").unwrap();
    let item = Item {
        id: format!("{}:live:35", source.id()),
        ..Default::default()
    };
    let mut calls = 0;
    let err = channel_programmes_with(&source, &item, |url| {
        calls += 1;
        assert!(url.contains("action=get_simple_data_table"));
        Err("HTTP 429".into())
    })
    .unwrap_err();
    assert_eq!(calls, 1);
    assert_eq!(err, "HTTP 429");
}

#[test]
fn portal_can_be_empty_but_an_export_must_identify_its_rows() {
    let source = Source::parse("https://tv.invalid/player_api.php?username=u&password=p").unwrap();
    let item = Item {
        id: format!("{}:live:9", source.id()),
        ..Default::default()
    };
    for empty in ["{}", r#"{"epg_listings":{}}"#] {
        assert!(parse_xtream_guide(empty.as_bytes()).is_err());
        let rows = channel_programmes_with(&source, &item, |url| {
            Ok((url.into(), empty.as_bytes().into()))
        })
        .unwrap();
        assert!(rows.is_empty());
    }
    let previous=br#"{"epg_listings":[{"title":"Q2Fm\r\nw6k=","start":"1969-12-31 23:59:00","end":"1970-01-01 00:00:00"}]}"#;
    let rows = parse_xtream_guide(previous).unwrap();
    assert_eq!(
        (&*rows[0].title, rows[0].start, rows[0].end),
        ("Café", -60, 0)
    );
}

#[test]
fn xtream_local_programmes_follow_dst_even_when_replay_is_disabled() {
    let source = Source::parse("https://tv.invalid/get.php?username=u&password=p").unwrap();
    let catalog = load_with(&source, |url| {
        let body = if !url.contains("&action=") {
            r#"{"user_info":{"auth":1},"server_info":{"timezone":"Europe/Paris"}}"#
        } else if url.ends_with("action=get_live_streams") {
            r#"[{"stream_id":42,"name":"News","tv_archive":0}]"#
        } else {
            "[]"
        };
        Ok((url.into(), body.as_bytes().into()))
    })
    .unwrap();
    let cached = serde_json::to_vec(&catalog).unwrap();
    let catalog: Catalog = serde_json::from_slice(&cached).unwrap();
    let channel = &catalog.items[0];
    assert!(channel.catchup.is_none());
    let rows = channel_programmes_with(&source, channel, |url| {
        let data = br#"{"epg_listings":[
          {"title":"Edition speciale","start":"2026-03-29 01:45:00","end":"2026-03-29 03:15:00"},
          {"title":"Le journal","start":"2026-03-29T03:15:00+02:00","end":"2026-03-29 04:00:00"}
        ]}"#;
        Ok((url.into(), data.to_vec()))
    })
    .unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].start, time("2026-03-29T00:45:00Z"));
    assert_eq!(rows[0].end, time("2026-03-29T01:15:00Z"));
    assert_eq!(rows[0].end, rows[1].start);
    assert_eq!(rows[1].end, time("2026-03-29T02:00:00Z"));
    assert!(replay_url(&source, channel, &rows[0], rows[0].end).is_none());
}

#[test]
fn app_short_guide_keeps_24_entries_and_honours_explicit_offsets() {
    let source = Source::parse("https://tv.invalid/get.php?username=u&password=p").unwrap();
    let channel = Item {
        id: format!("{}:live:42", source.id()),
        guide_timezone: "GMT+05:30".into(),
        ..Default::default()
    };
    let mut calls = 0;
    let rows = channel_guide_with(&source, &channel, |url| {
        calls += 1;
        let body = if calls == 1 {
            assert!(url.contains("action=get_simple_data_table"));
            r#"{"epg_listings":[]}"#
        } else {
            assert!(url.ends_with("action=get_short_epg&stream_id=42&limit=24"));
            r#"{"epg_listings":[
                {"title":"Edition 1","start":"2026-03-29 06:15:00","end":"2026-03-29 01:15:00 UTC"},
                {"title":"Edition 2","start":"2026-03-29t03:15:00.002+02:00","end":"2026-03-29T04:00:00 +0200"},
                {"title":"Edition 3","start":"2026-03-29 02:00:00Z","end":"2026-03-29 02:15:00 GMT"},
                {"title":"Invalid","start":"2026-03-29 02:15:00 +00:60","end":"2026-03-29 02:45:00 GMT"}
            ]}"#
        };
        Ok((url.into(), body.as_bytes().into()))
    }).unwrap();
    assert_eq!(calls, 2);
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].start, time("2026-03-29T00:45:00Z"));
    assert_eq!(rows[0].end, rows[1].start);
    assert_eq!(rows[1].end, rows[2].start);
    assert_eq!(rows[2].end, time("2026-03-29T02:15:00Z"));
}

#[test]
fn xmltv_accepts_prefixed_gmt_but_rejects_malformed_offsets() {
    let xml=br#"<tv>
        <programme channel="n" start="202612010900 GMT+01:00" stop="202612011000 UTC+0100"><title>Journal</title></programme>
        <programme channel="n" start="202612011000 GMT+25:00" stop="202612011200 GMT"><title>Invalid</title></programme>
    </tv>"#;
    let rows = &parse_xmltv(xml).unwrap().schedules["n"];
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].start, time("2026-12-01T08:00:00Z"));
    assert_eq!(rows[0].end, time("2026-12-01T09:00:00Z"));
}
