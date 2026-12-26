use dock_iptv_sdk::catalog::{episodes, episodes_with, parse_m3u, Catalog, Kind, Source};
use std::fmt::Write;

pub fn tests() -> Vec<(&'static str, fn())> {
    vec![
        ("entry_fields_and_groups", entry_fields_and_groups),
        ("unusable_entries", unusable_entries),
        ("hls_manifests", hls_manifests),
        ("direct_series", direct_series),
        ("search_terms_and_filters", search_terms_and_filters),
        ("provider_positions", provider_positions),
    ]
}

fn entry_fields_and_groups() {
    let list = parse_m3u(
        "\u{feff}#extm3u X-TVG-URL='//guide.invalid/a.xml second.xml'\r\
         #EXTGRP:unused\u{2028}\
         #extinf:-1 TVG-NAME = '  Matin, Midi ' tvg-id=news tvg-logo=../icon.png \
           group-title='Films' type=TV tvg-description=\"Matin, soir\" description=ignored,Other\u{85}\
         #comment\n./movie/u/p/5.ts\r\n\
         #EXTINF:-1,duplicate\nhttps://EDGE.invalid:443/store/movie/u/p/5.ts\n\
         #EXTINF:-1 description=' Just a film ',Un, deux\n/movie/u/p/9\n\
         #EXTGRP: FR » Séries\n#EXTINF:-1 tvg-logo='file:///bad',Episode A\n//cdn.invalid/ep.ts\n\
         #EXTINF:-1 tvg-type='Films' group-title='Séries',\n/live/u/p/last.mkv\n\
         https://cdn.invalid/?id=4\n\
         https://cdn.invalid/last.ts?q=1", 
        "https://edge.invalid/store/list.m3u",
    ).unwrap();
    assert_eq!(
        list.guide_url.as_deref(),
        Some("https://guide.invalid/a.xml")
    );
    let rows = &list.items;
    assert_eq!(
        rows.iter()
            .map(|r| (r.title.as_str(), r.group.as_str(), r.kind))
            .collect::<Vec<_>>(),
        [
            ("Matin, Midi", "Films", Kind::Live),
            ("Un, deux", "Sans catégorie", Kind::Movie),
            ("Episode A", "FR » Séries", Kind::Series),
            ("last.mkv", "Séries", Kind::Movie),
            ("Flux IPTV", "Sans catégorie", Kind::Live),
            ("last.ts", "Sans catégorie", Kind::Live),
        ]
    );
    assert_eq!(rows[0].url, "https://edge.invalid/store/movie/u/p/5.ts");
    assert_eq!(rows[0].logo, "https://edge.invalid/icon.png");
    assert_eq!(rows[0].guide_id, "news");
    assert_eq!(rows[0].description, "Matin, soir");
    assert_eq!(rows[1].description, "Just a film");
    assert_eq!(rows[2].url, "https://cdn.invalid/ep.ts");
    assert_eq!(rows[2].logo, "");
}

fn unusable_entries() {
    let base = "https://tv.invalid/list";
    for body in [
        "",
        "#EXTM3U\n#EXTINF:-1,Unfinished",
        "bare.ts",
        "#EXTINF:-1,Bad\nhttp://a:b@host.invalid/1",
        "#EXTINF:-1,Bad\nfile:///channel.ts",
        "#EXTINF:-1,Error\n<html>login</html>",
        "#EXTINF:-1,Bad\na\tb",
    ] {
        assert_eq!(
            parse_m3u(body, base).err().as_deref(),
            Some("Aucun flux exploitable dans cette liste.")
        );
    }
    let list = parse_m3u(
        "#EXTGRP:Films\n#EXTINF:-1,Lost\nftp://bad.invalid/x\n\
        https://tv.invalid/ok.ts\n#EXTINF:-1,Old\n#EXTINF:-1,New\nnew.ts",
        base,
    )
    .unwrap();
    assert_eq!(list.items.len(), 2);
    assert_eq!(list.items[0].title, "ok.ts");
    assert_eq!(list.items[0].group, "Sans catégorie");
    assert_eq!(list.items[0].kind, Kind::Live);
    assert_eq!(list.items[1].title, "New");
    assert_eq!(list.items[1].url, "https://tv.invalid/new.ts");
}

fn hls_manifests() {
    let url = "https://tv.invalid/master.m3u8?x=3";
    for (tag, kind) in [
        ("#EXT-X-STREAM-INF:BANDWIDTH=32\nlow.m3u8", Kind::Live),
        ("#ext-x-media-sequence:2", Kind::Live),
        (
            "#EXT-X-TARGETDURATION:5\n#EXTINF:5,\nx.ts\n#EXT-X-ENDLIST",
            Kind::Movie,
        ),
        ("#EXT-X-ENDLIST", Kind::Movie),
    ] {
        let input = format!("#EXTM3U url-tvg='guide'\nhttps://tv.invalid/old.ts\n{tag}");
        let result = parse_m3u(&input, url).unwrap();
        assert_eq!(result.guide_url, None);
        assert_eq!(result.items.len(), 1);
        let stream = &result.items[0];
        assert_eq!(stream.url, url);
        assert_eq!(stream.kind, kind);
        assert_eq!(stream.group, "Direct");
        assert_eq!(stream.title, "Flux HLS");
        assert_eq!(
            parse_m3u(&input, "").err().as_deref(),
            Some("Cette liste HLS requiert une adresse HTTP ou HTTPS.")
        );
    }
}

fn direct_series() {
    let base = "https://tv.invalid/list.m3u";
    let source = Source::parse(base).unwrap();
    let list = parse_m3u(
        "#EXTINF:-1 group-title='TV Shows' tvg-logo='poster' description='Story',Show\none.mp4\n\
        #EXTINF:-1,Live\nlive.ts",
        base,
    )
    .unwrap();
    let show = &list.items[0];
    assert_eq!(show.kind, Kind::Series);
    for result in [
        episodes(&source, show),
        episodes_with(&source, show, |_| {
            panic!("direct media should play locally")
        }),
    ] {
        let entries = result.unwrap();
        assert_eq!(entries.len(), 1);
        let episode = &entries[0];
        assert_eq!(episode.kind, Kind::Episode);
        assert_eq!(episode.id, show.id);
        assert_eq!(episode.title, "Show");
        assert_eq!(episode.group, "TV Shows");
        assert_eq!(episode.description, "Story");
        assert_eq!(episode.logo, "https://tv.invalid/poster");
        assert_eq!(episode.url, "https://tv.invalid/one.mp4");
    }
    assert_eq!(
        episodes_with(&source, &list.items[1], |_| panic!())
            .err()
            .as_deref(),
        Some("Compte Xtream requis.")
    );
}

fn search_terms_and_filters() {
    assert_eq!(
        Catalog::default().search("", None, None),
        Vec::<usize>::new()
    );
    let list = parse_m3u(
        "#EXTINF:-1 group-title='Québec / Films',Zéro Été\n1\n\
         #EXTINF:-1 group-title='Québec / Films' type=live,ETE du Nord\n2\n\
         #EXTINF:-1 group-title='Music' description='Québec',E\u{301}te\u{301} du Nord\n3\n\
         #EXTINF:-1 group-title='Québec / Films',Nord EST\n4\n\
         #EXTINF:-1 group-title='Autre',Québec Été\n5",
        "https://tv.invalid/list",
    )
    .unwrap();
    assert_eq!(list.search("", None, None), [0, 1, 2, 3, 4]);
    assert_eq!(list.search("  ÉTÉ\tqueb ", None, None), [0, 1, 4]);
    assert_eq!(list.search("nord\u{2003}E\u{301}TE", None, None), [1, 2]);
    assert_eq!(list.search("nord quebec", None, None), [1, 3]);
    assert_eq!(list.search("eTe", Some(Kind::Movie), None), [0]);
    assert_eq!(
        list.search("nord", Some(Kind::Live), Some("Québec / Films")),
        [1]
    );
    assert_eq!(
        list.search("  ", Some(Kind::Movie), Some("Québec / Films")),
        [0, 3]
    );
    assert!(list.search("été", None, Some("quebec / films")).is_empty());
    assert!(list.search("nord été zéro", None, None).is_empty());
    assert_eq!(list.search("été", None, None), [0, 1, 2, 4]);
}

fn provider_positions() {
    let mut text = String::new();
    for index in 0..1025 {
        let name = match index {
            0 => "Spot Zen",
            512 => "Spot Mid",
            1024 => "Spot Alpha",
            _ => "Other",
        };
        writeln!(
            text,
            "#EXTINF:-1,{} {}\nhttps://tv.invalid/{}",
            name,
            index,
            1024 - index
        )
        .unwrap();
        if index % 256 == 0 {
            writeln!(text, "#EXTINF:-1,Duplicate\nhttps://tv.invalid/1024").unwrap();
        }
    }
    let list = parse_m3u(&text, "").unwrap();
    assert_eq!(list.items.len(), 1025);
    assert_eq!(list.search("spot", None, None), [0, 512, 1024]);
    assert!(list.search("duplicate", None, None).is_empty());
    assert_eq!(list.search("mid", None, None), [512]);
    assert_eq!(list.search("alpha 24", None, None), [1024]);
    assert_eq!(list.items[0].title, "Spot Zen 0");
    assert_eq!(list.items[1024].url, "https://tv.invalid/0");
}
