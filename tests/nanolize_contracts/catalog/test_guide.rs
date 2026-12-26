use dock_iptv_sdk::catalog::{
    channel_programmes_with, load_with, parse_m3u, parse_xmltv, parse_xtream_guide, Programme,
    Source,
};

pub fn tests() -> Vec<(&'static str, fn())> {
    vec![
        ("schedule_and_current", schedule_and_current),
        ("channel_matching", channel_matching),
        ("xml_errors_and_depth", xml_errors_and_depth),
        ("gzip_members", gzip_members),
        ("guide_field_boundaries", guide_field_boundaries),
        ("portal_listing", portal_listing),
        ("channel_fallback", channel_fallback),
    ]
}

fn programme(start: i64, end: i64, title: &str) -> Programme {
    Programme {
        start,
        end,
        title: title.into(),
        ..Programme::default()
    }
}

fn schedule_and_current() {
    let list = parse_m3u("#EXTINF:-1 tvg-id='a&b',News\nhttps://tv.invalid/n", "").unwrap();
    let channel = &list.items[0];
    let xml = r#"<tv>
        <programme channel="a&amp;b" start="197001010015"><title>Missing stop</title></programme>
        <programme channel="a&amp;b" start="197001010030"><title>Unbounded</title></programme>
        <programme channel="a&amp;b" start="197001010100 CET" stop="197001010600 +05:30">
            <title lang="de">Deutsch</title><title>Neutral</title><title lang="en-US">Morning</title>
            <title lang="FR_ca"> A &amp; B &#x21; </title><title lang="fr">Second</title>
            <desc lang="en">Early <![CDATA[<3]]></desc><desc>Default</desc>
            <category> Sport </category><category lang="it">Calcio</category>
        </programme>
        <programme channel="a&amp;b" start="196912311915 EST" stop="197001010020 Z"><title>Break</title></programme>
        <programme channel="a&amp;b" start="196912312355"><title>Before</title></programme>
        <programme channel="a&amp;b" start="197001010005" stop="197001010005"><title>Empty</title></programme>
    </tv>"#;
    let guide = parse_xmltv(xml.as_bytes()).unwrap();
    let expected = [
        programme(-300, 0, "Before"),
        Programme {
            description: "Early <3".into(),
            category: "Sport".into(),
            ..programme(0, 1800, "A & B !")
        },
        programme(900, 1200, "Break"),
    ];
    assert_eq!(guide.schedule(channel), expected);
    for (time, index) in [
        (-301, None),
        (-300, Some(0)),
        (-1, Some(0)),
        (0, Some(1)),
        (899, Some(1)),
        (900, Some(2)),
        (1199, Some(2)),
        (1200, Some(1)),
        (1799, Some(1)),
        (1800, None),
    ] {
        assert_eq!(
            guide.current(channel, time),
            index.map(|i| &expected[i]),
            "time {time}"
        );
    }
}

fn channel_matching() {
    let list = parse_m3u(
        "#EXTINF:-1,Tele   SUD\n1\n#EXTINF:-1,Shared\n2\n#EXTINF:-1 tvg-id=b,Shared\n3\n\
        #EXTINF:-1 tvg-id=missing,Télé Sud\n4\n#EXTINF:-1 type=film tvg-id=a,Télé Sud\n5",
        "https://tv.invalid/list",
    )
    .unwrap();
    let guide = parse_xmltv(
        r#"<tv>
        <channel id="a"><display-name> Télé Sud </display-name><display-name>TELE SUD</display-name>
            <display-name>Shared</display-name></channel>
        <channel id="b"><display-name>shared</display-name></channel>
        <programme channel="a" start="1970" stop="19700102"><title>A</title></programme>
        <programme channel="b" start="1970" stop="197002"><title>B</title></programme>
    </tv>"#
            .as_bytes(),
    )
    .unwrap();
    assert_eq!(guide.schedule(&list.items[0]), [programme(0, 86400, "A")]);
    assert_eq!(guide.schedule(&list.items[2]), [programme(0, 2678400, "B")]);
    for i in [1, 3, 4] {
        assert!(guide.schedule(&list.items[i]).is_empty());
        assert_eq!(guide.current(&list.items[i], 100), None);
    }
}

fn xml_errors_and_depth() {
    for xml in [
        "",
        "<html/>",
        "<tv></tv><tv/>",
        "<tv/>x",
        "<tv><channel></tv>",
        "<tv>",
        "<!DOCTYPE tv [<!ENTITY x 'test'>]><tv/>",
        "<tv><channel id='n'><display-name>&x;</display-name></channel></tv>",
    ] {
        assert_eq!(
            parse_xmltv(xml.as_bytes()).err().as_deref(),
            Some("Guide XMLTV invalide.")
        );
    }
    let nested = |n| format!("<tv>{}{}</tv>", "<x>".repeat(n), "</x>".repeat(n));
    assert!(parse_xmltv(b"<tv/>").unwrap().schedules.is_empty());
    assert!(parse_xmltv(nested(63).as_bytes())
        .unwrap()
        .schedules
        .is_empty());
    assert_eq!(
        parse_xmltv(nested(64).as_bytes()).err().as_deref(),
        Some("Guide XMLTV trop volumineux.")
    );
}

fn gzip_members() {
    // Two gzip members split the XML between the programme start tag and its title.
    let bytes = [
        31, 139, 8, 0, 0, 0, 0, 0, 0, 3, 179, 41, 41, 179, 179, 41, 40, 202, 79, 47, 74, 204, 205,
        77, 85, 72, 206, 72, 204, 203, 75, 205, 177, 85, 202, 83, 82, 40, 46, 73, 44, 42, 177, 85,
        50, 180, 52, 55, 0, 113, 242, 11, 32, 108, 3, 67, 16, 84, 178, 3, 0, 130, 168, 225, 179,
        58, 0, 0, 0, 31, 139, 8, 0, 0, 0, 0, 0, 0, 3, 179, 41, 201, 44, 201, 73, 181, 115, 73, 205,
        205, 183, 209, 135, 176, 109, 244, 11, 138, 242, 211, 139, 18, 115, 115, 65, 236, 146, 50,
        59, 0, 210, 114, 130, 225, 36, 0, 0, 0,
    ];
    let guide = parse_xmltv(&bytes).unwrap();
    assert_eq!(guide.schedules["n"], [programme(0, 3600, "Demo")]);
    assert_eq!(
        parse_xmltv(&bytes[..bytes.len() - 1]).err().as_deref(),
        Some("Lecture interrompue.")
    );
}

fn guide_field_boundaries() {
    let key = "a".repeat(512);
    let title = "é".repeat(512);
    let desc = "d".repeat(8191);
    let xml = format!(
        r#"<tv>
        <programme channel="{key}" start="1970" stop="1971"><title>{title}x</title>
        <desc>{desc}é<![CDATA[x]]></desc><category>{title}&amp;</category></programme>
        <programme channel="{key}b" start="1970" stop="1971"><title>Ignored</title></programme>
    </tv>"#
    );
    let guide = parse_xmltv(xml.as_bytes()).unwrap();
    assert_eq!(guide.schedules.len(), 1);
    assert_eq!(
        guide.schedules[&key],
        [Programme {
            start: 0,
            end: 31536000,
            title: title.clone(),
            description: desc,
            category: title
        }]
    );
}

fn portal_listing() {
    let data = r#"{"epg_listings":[
        {"title":"Second","start_timestamp":0,"start":"1970-01-01T01:01:00+01:00","end":"invalid","stop":"1970-01-01 00:02:00"},
        {"title":"No detail","start_timestamp":"1","stop_timestamp":50},
        {"title":"TWF0aW4=","description":" Texte ","category":"U3BvcnQ=","start_timestamp":1,"stop_timestamp":"60"},
        {"title":"Other","description":"Later","start_timestamp":1,"stop_timestamp":70},
        {"title":"Bad","start_timestamp":4,"stop_timestamp":4},
        {"title":"   ","start_timestamp":5,"stop_timestamp":9},
        {"title":"AQID","start_timestamp":253402300798,"stop_timestamp":253402300799},
        {"title":"Too late","start_timestamp":253402300799,"stop_timestamp":253402300800}
    ]}"#;
    assert_eq!(
        parse_xtream_guide(data.as_bytes()).unwrap(),
        [
            Programme {
                description: "Texte".into(),
                category: "Sport".into(),
                ..programme(1, 60, "Matin")
            },
            programme(60, 120, "Second"),
            programme(253402300798, 253402300799, "AQID"),
        ]
    );
    assert_eq!(
        parse_xtream_guide(br#"{"epg_listings":[]}"#).unwrap(),
        Vec::<Programme>::new()
    );
    for bad in [
        "{}",
        r#"{"epg_listings":[{"title":"No time"}]}"#,
        r#"{"epg_listings":{}}"#,
    ] {
        assert_eq!(
            parse_xtream_guide(bad.as_bytes()).err().as_deref(),
            Some("Réponse Xtream invalide.")
        );
    }
}

fn channel_fallback() {
    let source = Source::parse("https://tv.invalid/get.php?username=u&password=p").unwrap();
    let list = load_with(&source, |url| {
        let body = match url.split_once("&action=") {
            None => r#"{"user_info":{"auth":1}}"#,
            Some((_, "get_live_streams")) => r#"[{"stream_id":"a+b","name":"News"}]"#,
            _ => "[]",
        };
        Ok((url.into(), body.as_bytes().to_vec()))
    })
    .unwrap();
    let full="https://tv.invalid/player_api.php?username=u&password=p&action=get_simple_data_table&stream_id=a%2Bb";
    let short="https://tv.invalid/player_api.php?username=u&password=p&action=get_short_epg&stream_id=a%2Bb&limit=12";
    let query = |primary: &str, fallback: Result<&str, &str>| {
        channel_programmes_with(&source, &list.items[0], |url| {
            let text = if url == full {
                primary
            } else {
                assert_eq!(url, short);
                fallback?
            };
            Ok((url.into(), text.as_bytes().to_vec()))
        })
    };
    let empty = r#"{"epg_listings":[]}"#;
    let valid = r#"{"epg_listings":[{"title":"News!","start_timestamp":10,"stop_timestamp":40}]}"#;
    let missing = Err("Le serveur a répondu HTTP 404.");
    assert_eq!(
        query(valid, Err("unexpected fallback")).unwrap(),
        [programme(10, 40, "News!")]
    );
    assert_eq!(
        query("bad", Ok(valid)).unwrap(),
        [programme(10, 40, "News!")]
    );
    assert!(query(empty, missing).unwrap().is_empty());
    assert_eq!(
        query("bad", missing).err().as_deref(),
        Some("Le serveur a répondu HTTP 404.")
    );
    assert_eq!(
        query(empty, Err("HTTP 500")).err().as_deref(),
        Some("HTTP 500")
    );
    let other = Source::parse("https://other.invalid/get.php?username=u&password=p").unwrap();
    assert_eq!(
        channel_programmes_with(&other, &list.items[0], |_| panic!())
            .err()
            .as_deref(),
        Some("Chaîne invalide pour cette source.")
    );
}
